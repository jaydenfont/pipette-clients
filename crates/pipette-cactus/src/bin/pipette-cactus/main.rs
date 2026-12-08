//! Measures one end-to-end latency cell on Cactus and prints it as JSON.

mod cell;
mod environment;
mod gate;
mod report;

use std::io::Write;
use std::num::NonZeroUsize;
use std::path::PathBuf;

use clap::Parser;

use pipette_ops::measurement::MeasurementObserver;
use pipette_plan_types::BenchmarkDefinition;
use pipette_readiness::CeilingCelsius;

use crate::environment::Environment;
use crate::report::Report;

/// Cactus's telemetry and cloud handoff switches; the library requires both.
const CLOUD_OFF_VARIABLES: [&str; 2] = ["CACTUS_NO_CLOUD_TELE", "CACTUS_DISABLE_CLOUD_HANDOFF"];

#[derive(Debug, Parser)]
#[command(about = "End-to-end latency for a model running on Cactus")]
struct Args {
    /// Directory of the Cactus model bundle.
    #[arg(long)]
    model: PathBuf,
    /// Tokens in the prompt.
    #[arg(long)]
    prefill_tokens: u32,
    /// Tokens to generate.
    #[arg(long)]
    decode_tokens: u32,
    /// Measured repetitions, after one warm-up.
    #[arg(long, default_value = "5")]
    reps: NonZeroUsize,
    /// Start a repetition only while the hottest CPU zone is below this, in °C.
    /// Unset keeps Pipette's limit.
    #[arg(long)]
    hottest_below_c: Option<u32>,
}

fn main() -> anyhow::Result<()> {
    for name in CLOUD_OFF_VARIABLES {
        // SAFETY: the first thing `main` does, so no other thread exists.
        unsafe { std::env::set_var(name, "1") };
    }
    // Logs go to stderr, which leaves stdout to the result.
    tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .init();
    run(&Args::parse())
}

fn run(args: &Args) -> anyhow::Result<()> {
    let benchmark = cell::benchmark(args.prefill_tokens, args.decode_tokens)?;
    let ceiling = args
        .hottest_below_c
        .map(CeilingCelsius::try_from)
        .transpose()?;
    let ready = gate::readiness_gate(ceiling);
    // Read before measuring, so the settings are the ones the run started under.
    let environment = Environment::detect();
    // No attempt limit: Cactus runs in this process, so nothing could stop it.
    let result = pipette_cactus::run(
        &args.model,
        &BenchmarkDefinition::EndToEndLatency(benchmark.clone()),
        args.reps,
        &ready,
        &MeasurementObserver::QUIET,
    )?;

    let name = args
        .model
        .file_name()
        .unwrap_or(args.model.as_os_str())
        .to_string_lossy()
        .into_owned();
    let report = Report::new(
        &benchmark,
        name,
        args.reps.get(),
        args.hottest_below_c,
        environment,
        result,
    );
    writeln!(
        std::io::stdout(),
        "{}",
        serde_json::to_string_pretty(&report)?
    )?;
    Ok(())
}
