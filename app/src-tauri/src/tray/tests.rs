use hwstat_core::sample::Metrics;

use super::*;

// CONSTANTS:

const ACTIVE_RECORDING: Recording = Recording {
    id: 1,
    name: None,
    started_at_ms: 0,
    ended_at_ms: None,
    end_reason: None,
};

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

    assert_eq!(format_title(Some(&sample), None), "43% 51°");
}

#[test]
fn shows_dashes_without_values() {
    let empty = Sample {
        taken_at_ms: 0,
        metrics: Metrics::default(),
    };

    assert_eq!(format_title(None, None), "–% –°");
    assert_eq!(format_title(Some(&empty), None), "–% –°");
}

#[test]
fn marks_title_while_recording() {
    let title = format_title(None, Some(&ACTIVE_RECORDING));

    assert_eq!(title, "● –% –°");
}

#[test]
fn offers_to_stop_only_while_recording() {
    assert_eq!(choose_recording_title(None), "Начать запись");
    assert_eq!(
        choose_recording_title(Some(&ACTIVE_RECORDING)),
        "Остановить запись"
    );
}
