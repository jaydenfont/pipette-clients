//! The benchmark definition the flags ask for.

use anyhow::Context;

use pipette_plan_types::{
    BatchSize, BenchmarkId, EndToEndLatencyBenchmark, NonNegativeCount, PositiveCount,
};

/// The cell for `prefill_tokens` and `decode_tokens` at batch size 1.
pub fn benchmark(
    prefill_tokens: u32,
    decode_tokens: u32,
) -> anyhow::Result<EndToEndLatencyBenchmark> {
    anyhow::ensure!(prefill_tokens > 0, "the prompt needs at least one token");
    let prefill = i32::try_from(prefill_tokens).context("prefill tokens out of range")?;
    Ok(EndToEndLatencyBenchmark {
        benchmark_id: BenchmarkId::try_new(format!(
            "end_to_end_latency_{prefill_tokens}_{decode_tokens}"
        ))?,
        parameter_prefill_tokens: NonNegativeCount::try_new(prefill)?,
        parameter_decode_tokens: PositiveCount::try_from(decode_tokens)?,
        parameter_batch_size: BatchSize::default(),
    })
}

#[cfg(test)]
mod tests {
    use super::benchmark;

    #[test]
    fn benchmark_for_a_shape_is_named_as_pipettes_cell() -> anyhow::Result<()> {
        let cell = benchmark(256, 256)?;

        assert_eq!(cell.benchmark_id.to_string(), "end_to_end_latency_256_256");
        assert_eq!(cell.parameter_prefill_tokens.into_inner(), 256);
        assert_eq!(cell.parameter_decode_tokens.into_inner(), 256);
        Ok(())
    }

    #[test]
    fn benchmark_with_an_empty_prompt_is_refused() {
        assert!(benchmark(0, 8).is_err());
    }

    #[test]
    fn benchmark_generating_nothing_is_refused() {
        assert!(benchmark(8, 0).is_err());
    }
}
