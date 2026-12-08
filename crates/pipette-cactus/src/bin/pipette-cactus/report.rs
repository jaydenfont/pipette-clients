//! What a run prints: the result beside the settings that produced it.

use serde::Serialize;

use pipette_plan_types::{BenchmarkResultData, EndToEndLatencyBenchmark};

use crate::environment::Environment;

#[derive(Debug, Serialize)]
pub struct Report {
    benchmark_id: String,
    model: String,
    parameter_prefill_tokens: i32,
    parameter_decode_tokens: i32,
    reps: usize,
    /// `null` when the run kept Pipette's own limit.
    readiness_hottest_below_c: Option<u32>,
    #[serde(flatten)]
    environment: Environment,
    /// `total_time_ms` and `total_time_ms_stddev`, as Pipette submits them.
    #[serde(flatten)]
    result: BenchmarkResultData,
}

impl Report {
    pub fn new(
        benchmark: &EndToEndLatencyBenchmark,
        model: String,
        reps: usize,
        readiness_hottest_below_c: Option<u32>,
        environment: Environment,
        result: BenchmarkResultData,
    ) -> Self {
        Self {
            benchmark_id: benchmark.benchmark_id.to_string(),
            model,
            parameter_prefill_tokens: benchmark.parameter_prefill_tokens.into_inner(),
            parameter_decode_tokens: benchmark.parameter_decode_tokens.into_inner(),
            reps,
            readiness_hottest_below_c,
            environment,
            result,
        }
    }
}

#[cfg(test)]
mod tests {
    use pipette_plan_types::BenchmarkResultData;

    use super::Report;
    use crate::cell::benchmark;
    use crate::environment::Environment;

    #[test]
    fn report_carries_the_result_beside_the_settings_it_was_taken_under() -> anyhow::Result<()> {
        let result = BenchmarkResultData::EndToEndLatency {
            total_time_ms: 12.5,
            total_time_ms_stddev: Some(0.5),
        };

        let json = serde_json::to_value(Report::new(
            &benchmark(8, 8)?,
            "lfm2".to_owned(),
            5,
            Some(38),
            Environment {
                cactus_commit: Some("abc123"),
                device: None,
                device_fan_mode: Some("5".to_owned()),
                device_performance_mode: None,
            },
            result,
        ))?;

        assert_eq!(
            json,
            serde_json::json!({
                "benchmark_id": "end_to_end_latency_8_8",
                "model": "lfm2",
                "parameter_prefill_tokens": 8,
                "parameter_decode_tokens": 8,
                "reps": 5,
                "readiness_hottest_below_c": 38,
                "cactus_commit": "abc123",
                "device_fan_mode": "5",
                "device_performance_mode": null,
                "total_time_ms": 12.5,
                "total_time_ms_stddev": 0.5,
            })
        );
        Ok(())
    }
}
