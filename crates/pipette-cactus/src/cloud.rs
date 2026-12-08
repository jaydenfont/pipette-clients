//! Cactus can send telemetry and hand work to a cloud model. A benchmark must
//! do neither.

use std::ffi::OsString;

/// What Cactus reads. Whoever starts the process sets both to [`OFF`].
const VARIABLES: [&str; 2] = ["CACTUS_NO_CLOUD_TELE", "CACTUS_DISABLE_CLOUD_HANDOFF"];
const OFF: &str = "1";

/// Refuses unless `value_of` shows both variables set. Setting them here would
/// not be safe: it needs a process with no other threads.
pub fn require_off(value_of: impl Fn(&str) -> Option<OsString>) -> anyhow::Result<()> {
    for name in VARIABLES {
        anyhow::ensure!(
            value_of(name).is_some_and(|value| value == OFF),
            "set {name}={OFF} before starting, so Cactus stays off the network"
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::require_off;

    #[test]
    fn cloud_check_with_both_variables_set_passes() {
        assert!(require_off(|_| Some("1".into())).is_ok());
    }

    #[test]
    fn cloud_check_with_one_variable_missing_names_it() {
        let result =
            require_off(|name| (name != "CACTUS_DISABLE_CLOUD_HANDOFF").then(|| "1".into()));

        let error = result.err().map(|err| err.to_string()).unwrap_or_default();
        assert!(error.contains("CACTUS_DISABLE_CLOUD_HANDOFF"), "{error}");
    }

    #[test]
    fn cloud_check_with_a_variable_set_to_zero_is_refused() {
        assert!(require_off(|_| Some("0".into())).is_err());
    }
}
