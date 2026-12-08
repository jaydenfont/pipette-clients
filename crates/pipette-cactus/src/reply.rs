//! What `cactus_benchmark_tokens` returns, checked before it is believed.

use anyhow::Context;
use serde::Deserialize;

use pipette_plan_types::PositiveCount;

/// A successful generation. The counts are Cactus echoing the prompt length and
/// its own loop counter, so they do not independently verify the engine.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Reply {
    pub prompt_tokens: PositiveCount,
    pub completion_tokens: PositiveCount,
    /// Cactus's own clock, which starts after its per-call thread preparation.
    pub engine_total_ms: f64,
}

#[derive(Deserialize)]
struct Raw {
    success: bool,
    error: Option<String>,
    prompt_tokens: Option<u32>,
    completion_tokens: Option<u32>,
    total_time_ms: Option<f64>,
}

impl Reply {
    pub fn parse(json: &str) -> anyhow::Result<Self> {
        let raw: Raw = serde_json::from_str(json).context("the Cactus reply is not JSON")?;
        anyhow::ensure!(
            raw.success,
            "Cactus reported a failure: {}",
            raw.error.as_deref().unwrap_or("no message")
        );
        Ok(Self {
            prompt_tokens: count("prompt_tokens", raw.prompt_tokens)?,
            completion_tokens: count("completion_tokens", raw.completion_tokens)?,
            engine_total_ms: raw
                .total_time_ms
                .context("the Cactus reply has no total_time_ms")?,
        })
    }
}

fn count(field: &str, value: Option<u32>) -> anyhow::Result<PositiveCount> {
    let value = value.with_context(|| format!("the Cactus reply has no {field}"))?;
    PositiveCount::try_from(value).with_context(|| format!("invalid {field} in the Cactus reply"))
}

#[cfg(test)]
mod tests {
    use super::Reply;

    /// A reply recorded on the AYN Thor: 5 prompt tokens, 8 generated.
    const RECORDED: &str = r#"{"success":true,"time_to_first_token_ms":99.77,"total_time_ms":190.96,"prefill_tps":50.17,"decode_tps":76.76,"prompt_tokens":5,"completion_tokens":8,"completion_token_ids":[803,6799,30048,803,6799,30048,803,6799],"peak_ram_usage_mb":199.74,"ram_usage_mb":199.74}"#;

    fn error_of(json: &str) -> String {
        match Reply::parse(json) {
            Ok(reply) => format!("accepted: {reply:?}"),
            Err(err) => format!("{err:#}"),
        }
    }

    #[test]
    fn reply_from_a_successful_run_yields_its_counts_and_engine_time() -> anyhow::Result<()> {
        let reply = Reply::parse(RECORDED)?;

        assert_eq!(u32::try_from(reply.prompt_tokens.into_inner())?, 5);
        assert_eq!(u32::try_from(reply.completion_tokens.into_inner())?, 8);
        assert!((reply.engine_total_ms - 190.96).abs() < 1e-9);
        Ok(())
    }

    #[test]
    fn reply_reporting_failure_is_refused_with_cactus_message() {
        let error = error_of(r#"{"success":false,"error":"context overflow"}"#);

        assert!(error.contains("context overflow"), "{error}");
    }

    #[test]
    fn reply_without_a_completion_count_is_refused() {
        let error = error_of(r#"{"success":true,"prompt_tokens":5,"total_time_ms":1.0}"#);

        assert!(error.contains("completion_tokens"), "{error}");
    }

    #[test]
    fn reply_with_no_generated_tokens_is_refused() {
        let error = error_of(
            r#"{"success":true,"prompt_tokens":5,"completion_tokens":0,"total_time_ms":1.0}"#,
        );

        assert!(error.contains("completion_tokens"), "{error}");
    }

    #[test]
    fn reply_that_is_not_json_is_refused() {
        let error = error_of("segmentation fault");

        assert!(error.contains("not JSON"), "{error}");
    }
}
