//! Pipette's readiness wait, as a run must pass it before each repetition.

use pipette_readiness::{
    AndroidReadinessConfiguration, CeilingCelsius, ReadinessConfiguration, ThermalGate,
};

/// The wait `pipette benchmarks run` uses for a cell that sets no readiness
/// flags: the platform's deadline and criteria, with the environment overrides.
///
/// `hottest_below_c` raises or lowers the limit on the hottest CPU zone, as
/// `[readiness.android] hottest_below_c` does in Pipette's client configuration.
/// `None` keeps Pipette's own limit.
pub fn readiness_gate(hottest_below_c: Option<CeilingCelsius>) -> impl Fn() -> anyhow::Result<()> {
    // Resolved once, so every repetition waits on the same policy.
    let resolved = pipette_readiness::resolve_readiness(None, ThermalGate::Unset)
        .with_configuration(configuration(hottest_below_c));
    move || Ok(pipette_readiness::wait_until_ready(&resolved)?)
}

fn configuration(hottest_below_c: Option<CeilingCelsius>) -> Option<ReadinessConfiguration> {
    hottest_below_c.map(|ceiling| {
        ReadinessConfiguration::Android(AndroidReadinessConfiguration {
            hottest_below_c: Some(ceiling),
            skin_below_c: None,
            cpu_busy_below_pct: None,
            held_touch: None,
        })
    })
}

#[cfg(test)]
mod tests {
    use pipette_readiness::{
        AndroidReadinessConfiguration, CeilingCelsius, ReadinessConfiguration,
    };

    use super::configuration;

    #[test]
    fn configuration_without_a_ceiling_leaves_pipettes_defaults() {
        assert_eq!(configuration(None), None);
    }

    #[test]
    fn configuration_with_a_ceiling_sets_only_the_hottest_zone_limit() -> anyhow::Result<()> {
        let ceiling = CeilingCelsius::try_from(38)?;

        let configured = configuration(Some(ceiling));

        assert_eq!(
            configured,
            Some(ReadinessConfiguration::Android(
                AndroidReadinessConfiguration {
                    hottest_below_c: Some(ceiling),
                    skin_below_c: None,
                    cpu_busy_below_pct: None,
                    held_touch: None,
                }
            ))
        );
        Ok(())
    }
}
