use super::*;

// CONSTANTS:

const TAKEN_AT_MS: i64 = 1_800_000_000_000;

// FUNCTIONS:

#[test]
fn rounds_percent_frequency_and_temperature_to_integers() {
    assert_eq!(format_percent(42.6_f32), "43 %");
    assert_eq!(format_percent(80_u8), "80 %");
    assert_eq!(format_frequency(3228), "3228 МГц");
    assert_eq!(format_temperature(61.4), "61 °C");
}

#[test]
fn shows_power_with_one_decimal_and_comma() {
    assert_eq!(format_power(3.16), "3,2 Вт");
    assert_eq!(format_power(0.0), "0,0 Вт");
}

#[test]
fn picks_byte_unit_by_size() {
    let cases = [
        (0, "0,0 КБ"),
        (KILOBYTE + KILOBYTE / 2, "1,5 КБ"),
        (MEGABYTE - KILOBYTE, "1023,0 КБ"),
        (MEGABYTE, "1,0 МБ"),
        (GIGABYTE, "1,0 ГБ"),
        (2048 * GIGABYTE, "2048,0 ГБ"),
    ];

    for (bytes, expected) in cases {
        assert_eq!(format_bytes(bytes), expected);
    }
    assert_eq!(format_speed(MEGABYTE), "1,0 МБ/с");
}

#[test]
fn hides_missing_values_and_empty_groups() {
    let mut metrics = Metrics::default();
    metrics.cpu.load_percent = Some(42.0);
    metrics.battery.is_plugged = Some(true);

    let report = format_metrics(&metrics);

    assert_eq!(
        report,
        "Процессор\n  Загрузка          42 %\n\nБатарея\n  Питание от сети   да"
    );
}

#[test]
fn says_that_there_are_no_samples_yet() {
    let empty = Sample {
        taken_at_ms: TAKEN_AT_MS,
        metrics: Metrics::default(),
    };

    assert_eq!(format_report(None), NO_SAMPLES_MESSAGE);
    assert_eq!(format_report(Some(&empty)), "");
}
