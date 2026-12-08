//! What a result was measured on: the Cactus build, the device and its cooling
//! and power settings.

use std::process::Command;

use serde::Serialize;

use pipette_plan_types::DeviceInfo;

/// Set by build.rs from the Cactus checkout it links; unset off Android.
const CACTUS_COMMIT: Option<&str> = option_env!("CACTUS_COMMIT");
/// Android's tool for reading a system setting.
const SETTINGS_PROGRAM: &str = "settings";
/// AYN's fan and performance settings. Other devices have neither.
const FAN_MODE_SETTING: &str = "fan_mode";
const PERFORMANCE_MODE_SETTING: &str = "performance_mode";

/// A field is absent, or `null`, where this device cannot report it.
#[derive(Debug, Serialize)]
pub struct Environment {
    pub cactus_commit: Option<&'static str>,
    /// Pipette's own device fields, under the names it submits them with.
    #[serde(flatten)]
    pub device: Option<DeviceInfo>,
    pub device_fan_mode: Option<String>,
    pub device_performance_mode: Option<String>,
}

impl Environment {
    pub fn detect() -> Self {
        // Missing details never cost the measurement.
        let device = pipette_device::detect_device_info(None, None)
            .inspect_err(|error| tracing::warn!(%error, "device details unavailable"))
            .ok();
        Self {
            cactus_commit: CACTUS_COMMIT,
            device,
            device_fan_mode: system_setting(FAN_MODE_SETTING),
            device_performance_mode: system_setting(PERFORMANCE_MODE_SETTING),
        }
    }
}

fn system_setting(name: &str) -> Option<String> {
    let output = Command::new(SETTINGS_PROGRAM)
        .args(["get", "system", name])
        .output()
        .ok()
        .filter(|output| output.status.success())?;
    setting_value(&String::from_utf8_lossy(&output.stdout))
}

/// `settings get` prints `null` for a setting that does not exist.
fn setting_value(printed: &str) -> Option<String> {
    let value = printed.trim();
    (!value.is_empty() && value != "null").then(|| value.to_owned())
}

#[cfg(test)]
mod tests {
    use super::setting_value;

    #[test]
    fn setting_value_of_a_setting_the_device_has_is_its_text() {
        assert_eq!(setting_value("5\n"), Some("5".to_owned()));
    }

    #[test]
    fn setting_value_of_a_setting_the_device_lacks_is_absent() {
        assert_eq!(setting_value("null\n"), None);
    }

    #[test]
    fn setting_value_of_no_output_is_absent() {
        assert_eq!(setting_value(""), None);
    }
}
