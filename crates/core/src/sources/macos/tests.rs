use super::*;

// CONSTANTS:

const SLOW_TIER_MHZ: u32 = 2064;
const FAST_TIER_MHZ: u32 = 3228;
const ABOVE_MAX_CELSIUS: f32 = 130.1;

// FUNCTIONS:

fn create_tier(freq_mhz: u32) -> macmon::CpuTierMetrics {
    macmon::CpuTierMetrics {
        freq_mhz,
        ..Default::default()
    }
}

#[test]
fn rejects_zero_cpu_power_but_keeps_zero_gpu_power() {
    let raw = macmon::Metrics::default();

    let metrics = convert_metrics(&raw);

    assert_eq!(metrics.cpu.power_watts, None);
    assert_eq!(metrics.power.chip_watts, None);
    assert_eq!(metrics.power.system_watts, None);
    assert_eq!(metrics.gpu.power_watts, Some(0.0));
    assert_eq!(metrics.power.neural_engine_watts, Some(0.0));
}

#[test]
fn rejects_negative_and_infinite_power() {
    for watts in [-1.0, f32::NAN, f32::INFINITY] {
        assert_eq!(filter_positive_power(watts), None);
        assert_eq!(filter_non_negative_power(watts), None);
    }
}

#[test]
fn keeps_temperature_only_inside_the_valid_range() {
    let cases = [
        (0.0, None),
        (MAX_VALID_CELSIUS, Some(MAX_VALID_CELSIUS)),
        (ABOVE_MAX_CELSIUS, None),
        (f32::NAN, None),
    ];

    for (celsius, expected) in cases {
        let raw = macmon::Metrics {
            temp: macmon::TempMetrics {
                cpu_temp_avg: Some(celsius),
                gpu_temp_avg: Some(celsius),
            },
            ..Default::default()
        };

        let metrics = convert_metrics(&raw);

        assert_eq!(metrics.cpu.temperature_celsius, expected);
        assert_eq!(metrics.gpu.temperature_celsius, expected);
    }
}

#[test]
fn converts_active_ratios_to_percent_with_tolerance() {
    let cases = [
        (0.0, Some(0.0)),
        (1.0, Some(MAX_PERCENT)),
        (1.004, Some(MAX_PERCENT)),
        (1.2, None),
        (-0.1, None),
        (f32::NAN, None),
    ];

    for (ratio, expected) in cases {
        assert_eq!(convert_ratio(ratio), expected);
    }
}

#[test]
fn takes_cpu_frequency_from_the_fastest_tier() {
    let raw = macmon::Metrics {
        cpu_tiers: vec![create_tier(SLOW_TIER_MHZ), create_tier(FAST_TIER_MHZ)],
        ..Default::default()
    };

    assert_eq!(convert_cpu(&raw).frequency_mhz, Some(FAST_TIER_MHZ));
}

#[test]
fn has_no_cpu_frequency_without_tiers_or_with_zero_value() {
    let without_tiers = macmon::Metrics::default();
    let zero_frequency = macmon::Metrics {
        cpu_tiers: vec![create_tier(0)],
        ..Default::default()
    };

    assert_eq!(convert_cpu(&without_tiers).frequency_mhz, None);
    assert_eq!(convert_cpu(&zero_frequency).frequency_mhz, None);
}

#[test]
fn has_no_battery_values_without_battery() {
    let metrics = convert_metrics(&macmon::Metrics::default());

    assert_eq!(metrics.battery, BatteryMetrics::default());
}

#[test]
fn has_no_memory_usage_without_total() {
    let memory = convert_memory(&macmon::MemMetrics::default());

    assert_eq!(memory.used_bytes, None);
    assert_eq!(memory.total_bytes, None);
    assert_eq!(memory.swap_used_bytes, Some(0));
}
