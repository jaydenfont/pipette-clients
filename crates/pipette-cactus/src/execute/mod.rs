//! Cactus execute: dispatch on the benchmark type.

mod end_to_end_latency;

use std::num::NonZeroUsize;
use std::path::Path;

use anyhow::Context;

use pipette_ops::measurement::{self, MeasurementObserver};
use pipette_ops::readiness::ReadinessGate;
use pipette_plan_types::{BenchmarkDefinition, BenchmarkResultData};

use crate::engine::{self, Engine};
use crate::start_token::{self, WithStartToken};

/// The model's tokenizer, within its bundle.
const TOKENIZER_FILE: &str = "tokenizer.json";

/// Why a batched entry fails, for [`measurement::require_one_in_flight`].
const ONE_AT_A_TIME: &str = "Cactus runs one sequence at a time";

/// Measures `benchmark` on the Cactus model in `model_dir`.
///
/// The caller must have turned Cactus's cloud features off in the environment;
/// see the error for the variables.
pub fn run(
    model_dir: &Path,
    benchmark: &BenchmarkDefinition,
    reps: NonZeroUsize,
    readiness_gate: ReadinessGate<'_>,
    observer: &MeasurementObserver<'_>,
) -> anyhow::Result<BenchmarkResultData> {
    dispatch(benchmark, reps, readiness_gate, observer, || {
        crate::cloud::require_off(|name| std::env::var_os(name))?;
        let path = model_dir.join(TOKENIZER_FILE);
        let tokenizer = std::fs::read_to_string(&path)
            .with_context(|| format!("reading {}", path.display()))?;
        let start_token = start_token::from_tokenizer_json(&tokenizer)?;
        tracing::info!(?start_token, "start-of-text token");
        Ok(WithStartToken {
            engine: engine::load(model_dir)?,
            bos_id: start_token,
        })
    })
}

/// Refuses what Cactus cannot run before `load` is called.
fn dispatch<E: Engine>(
    benchmark: &BenchmarkDefinition,
    reps: NonZeroUsize,
    readiness_gate: ReadinessGate<'_>,
    observer: &MeasurementObserver<'_>,
    load: impl FnOnce() -> anyhow::Result<E>,
) -> anyhow::Result<BenchmarkResultData> {
    match benchmark {
        BenchmarkDefinition::EndToEndLatency(cell) => {
            measurement::require_one_in_flight(benchmark, ONE_AT_A_TIME)?;
            end_to_end_latency::run(cell, reps, readiness_gate, observer, &mut load()?)
        }
        BenchmarkDefinition::PrefillThroughput(_)
        | BenchmarkDefinition::DecodeThroughput(_)
        | BenchmarkDefinition::MaxMemoryUsage(_)
        | BenchmarkDefinition::Eval(_)
        | BenchmarkDefinition::VlmEval(_)
        | BenchmarkDefinition::AsrEval(_)
        | BenchmarkDefinition::VlThroughput(_)
        | BenchmarkDefinition::VlMaxMemory(_)
        | BenchmarkDefinition::VlSpecDecode(_)
        | BenchmarkDefinition::AsrThroughput(_)
        | BenchmarkDefinition::AsrMaxMemory(_)
        | BenchmarkDefinition::DecisionLatency(_)
        | BenchmarkDefinition::DecisionMaxMemory(_)
        | BenchmarkDefinition::Session(_) => anyhow::bail!(
            "{} is not supported for Cactus, only end_to_end_latency",
            benchmark.benchmark_type()
        ),
    }
}

#[cfg(test)]
mod tests {
    use std::num::NonZeroUsize;

    use pipette_ops::measurement::MeasurementObserver;
    use pipette_plan_types::{BenchmarkDefinition, EndToEndLatencyBenchmark};

    use super::dispatch;
    use crate::engine::Engine;

    /// Stands where an engine would; the refusals under test never reach it.
    struct NoEngine;

    impl Engine for NoEngine {
        fn tokenize(&self, _text: &str) -> anyhow::Result<Vec<u32>> {
            anyhow::bail!("not used")
        }

        fn benchmark_tokens(&mut self, _prompt: &[u32], _decode: usize) -> anyhow::Result<String> {
            anyhow::bail!("not used")
        }
    }

    /// The refusal for `benchmark`, and whether the model was loaded first.
    fn refusal(benchmark: &BenchmarkDefinition) -> (String, bool) {
        let mut loaded = false;
        let result = dispatch(
            benchmark,
            NonZeroUsize::MIN,
            &|| Ok(()),
            &MeasurementObserver::QUIET,
            || {
                loaded = true;
                Ok(NoEngine)
            },
        );
        let error = result.err().map(|err| err.to_string()).unwrap_or_default();
        (error, loaded)
    }

    #[test]
    fn dispatch_of_an_unsupported_type_refuses_before_loading() -> anyhow::Result<()> {
        let benchmark = serde_json::from_value(serde_json::json!({
            "benchmark_type": "max_memory_usage",
            "benchmark_id": "max_memory_usage_256",
            "parameter_prefill_tokens": 256,
        }))?;

        let (error, loaded) = refusal(&benchmark);

        assert!(error.contains("max_memory_usage"), "{error}");
        assert!(!loaded);
        Ok(())
    }

    #[test]
    fn dispatch_of_a_batched_cell_refuses_before_loading() -> anyhow::Result<()> {
        let cell: EndToEndLatencyBenchmark = serde_json::from_value(serde_json::json!({
            "benchmark_id": "end_to_end_latency_8_8_batch_2",
            "parameter_prefill_tokens": 8,
            "parameter_decode_tokens": 8,
            "parameter_batch_size": 2,
        }))?;

        let (error, loaded) = refusal(&BenchmarkDefinition::EndToEndLatency(cell));

        assert!(error.contains("in flight"), "{error}");
        assert!(!loaded);
        Ok(())
    }
}
