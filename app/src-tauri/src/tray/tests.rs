use hwstat_core::sample::Metrics;

use super::*;

// FUNCTIONS:

#[test]
fn shows_rounded_load_and_temperature() {
    let mut metrics = Metrics::default();
    metrics.cpu.load_percent = Some(42.6);
    metrics.cpu.temperature_celsius = Some(51.4);
    let sample = Sample {
        taken_at_ms: 0,
        metrics,
    };

    assert_eq!(format_title(Some(&sample)), "43% 51°");
}

#[test]
fn shows_dashes_without_values() {
    let empty = Sample {
        taken_at_ms: 0,
        metrics: Metrics::default(),
    };

    assert_eq!(format_title(None), "–% –°");
    assert_eq!(format_title(Some(&empty)), "–% –°");
}
