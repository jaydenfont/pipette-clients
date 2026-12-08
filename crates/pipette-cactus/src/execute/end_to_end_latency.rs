//! One end-to-end latency cell, run by Pipette's own prompt builder and rep loop.

use std::num::NonZeroUsize;
use std::time::Instant;

use anyhow::Context;

use pipette_ops::measurement::{
    self, EndToEndMeasurementPerPromptReading, EndToEndMeasurementReading, MeasurementObserver,
    MeasurementWarmup,
};
use pipette_ops::prompt_seed;
use pipette_ops::readiness::ReadinessGate;
use pipette_plan_types::{BenchmarkResultData, EndToEndLatencyBenchmark};

use crate::engine::Engine;
use crate::reply::Reply;

/// Builds the prompt, then runs one warm-up and `reps` gated repetitions.
pub(super) fn run<E: Engine>(
    benchmark: &EndToEndLatencyBenchmark,
    reps: NonZeroUsize,
    readiness_gate: ReadinessGate<'_>,
    observer: &MeasurementObserver<'_>,
    engine: &mut E,
) -> anyhow::Result<BenchmarkResultData> {
    let prefill_tokens = benchmark
        .parameter_prefill_tokens
        .into_inner()
        .unsigned_abs();
    let decode_tokens = usize::try_from(benchmark.parameter_decode_tokens.into_inner())
        .context("decode tokens out of range")?;

    readiness_gate()?;
    let prompt =
        prompt_seed::build_prompt_text(prefill_tokens, |text| Ok(engine.tokenize(text)?.len()))?;
    tracing::info!(prefill_tokens, bytes = prompt.len(), "prompt built");

    measurement::end_to_end(
        benchmark,
        reps,
        readiness_gate,
        *observer,
        MeasurementWarmup::Once,
        engine,
        |engine| Ok(attempt(*engine, &prompt, decode_tokens)?),
    )
}

/// One repetition. The window holds tokenizing the text and the generation, as
/// Pipette's in-process llama.cpp path times it.
fn attempt<E: Engine>(
    engine: &mut E,
    prompt: &str,
    decode_tokens: usize,
) -> anyhow::Result<EndToEndMeasurementReading> {
    let started = Instant::now();
    let ids = engine.tokenize(prompt)?;
    let json = engine.benchmark_tokens(&ids, decode_tokens)?;
    let elapsed_ms = started.elapsed().as_secs_f64() * 1000.0;

    let reply = Reply::parse(&json)?;
    tracing::info!(
        elapsed_ms,
        engine_total_ms = reply.engine_total_ms,
        "attempt finished"
    );
    let reading = EndToEndMeasurementPerPromptReading::from_request(
        reply.prompt_tokens,
        reply.completion_tokens,
        elapsed_ms,
    )?;
    Ok(EndToEndMeasurementReading::PerPrompt(vec![reading]))
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use pipette_plan_types::BenchmarkResultData;

    use super::*;

    const PREFILL: usize = 8;
    const DECODE: u32 = 4;
    const REPS: usize = 3;

    /// A stand-in engine: one token per word, and a reply claiming it ran.
    #[derive(Default)]
    struct FakeEngine {
        /// Prompt length and requested tokens of each generation.
        generations: Vec<(usize, usize)>,
        /// Generate this many fewer tokens than asked.
        short_by: usize,
    }

    impl Engine for FakeEngine {
        fn tokenize(&self, text: &str) -> anyhow::Result<Vec<u32>> {
            Ok(text.split_whitespace().map(|_| 7).collect())
        }

        fn benchmark_tokens(&mut self, prompt: &[u32], decode: usize) -> anyhow::Result<String> {
            self.generations.push((prompt.len(), decode));
            Ok(serde_json::json!({
                "success": true,
                "prompt_tokens": prompt.len(),
                "completion_tokens": decode - self.short_by,
                "total_time_ms": 1.0,
            })
            .to_string())
        }
    }

    fn cell() -> anyhow::Result<EndToEndLatencyBenchmark> {
        Ok(serde_json::from_value(serde_json::json!({
            "benchmark_id": "end_to_end_latency_8_4",
            "parameter_prefill_tokens": PREFILL,
            "parameter_decode_tokens": DECODE,
        }))?)
    }

    fn measure(
        engine: &mut FakeEngine,
        gate: &dyn Fn() -> anyhow::Result<()>,
    ) -> anyhow::Result<BenchmarkResultData> {
        run(
            &cell()?,
            NonZeroUsize::new(REPS).context("reps")?,
            gate,
            &MeasurementObserver::QUIET,
            engine,
        )
    }

    #[test]
    fn cell_run_generates_a_warm_up_and_each_rep_at_the_requested_shape() -> anyhow::Result<()> {
        let mut engine = FakeEngine::default();
        let waits = Cell::new(0);

        let result = measure(&mut engine, &|| {
            waits.set(waits.get() + 1);
            Ok(())
        })?;

        assert_eq!(
            engine.generations,
            vec![(PREFILL, DECODE as usize); REPS + 1]
        );
        // Once before building the prompt, then once per rep.
        assert_eq!(waits.get(), REPS + 1);
        assert!(matches!(
            result,
            BenchmarkResultData::EndToEndLatency {
                total_time_ms_stddev: Some(_),
                ..
            }
        ));
        Ok(())
    }

    #[test]
    fn cell_run_with_too_few_generated_tokens_fails() {
        let mut engine = FakeEngine {
            short_by: 1,
            ..FakeEngine::default()
        };

        let result = measure(&mut engine, &|| Ok(()));

        let error = result
            .err()
            .map(|err| format!("{err:#}"))
            .unwrap_or_default();
        assert!(error.contains("decode"), "{error}");
    }
}
