use chrono::Utc;
use hwstat_core::recording::Recording;
use hwstat_core::report::ProcessLeaders;

use super::*;

// CONSTANTS:

const STARTED_AT_MS: i64 = 1_800_000_000_000;
const DURATION_MS: i64 = 7_800_000;
const MISSED_MS: i64 = 300_000;

// FUNCTIONS:

#[test]
fn shows_only_the_heading_without_metrics_and_processes() {
    let report = create_report();

    let printed = format_recording_report(&report, &Utc);

    assert_eq!(
        printed,
        "Запись № 5: Рендер видео\nНачало: 15 января 2027, 08:00\nДлительность: 2 ч 10 мин"
    );
}

#[test]
fn names_an_unnamed_recording_by_its_start_time() {
    let mut report = create_report();
    report.recording.name = None;

    let printed = format_recording_report(&report, &Utc);

    assert!(printed.starts_with("Запись № 5: 15 января 2027, 08:00\n"));
}

#[test]
fn explains_why_the_recording_ended() {
    let cases = [
        (EndReason::TimeLimit, "остановлена автоматически"),
        (EndReason::AppQuit, "завершена при выходе из приложения"),
        (
            EndReason::Interrupted,
            "прервана: приложение закрылось неожиданно",
        ),
    ];

    for (end_reason, explanation) in cases {
        let mut report = create_report();
        report.recording.end_reason = Some(end_reason);

        let printed = format_recording_report(&report, &Utc);

        assert!(printed.ends_with(&format!("\nЗавершение: {explanation}")));
    }
}

#[test]
fn shows_the_time_without_samples() {
    let mut report = create_report();
    report.missed_ms = MISSED_MS;

    let printed = format_recording_report(&report, &Utc);

    assert!(printed.ends_with("\nБез замеров: 5 мин"));
}

#[test]
fn shows_only_changing_metrics_with_data() {
    let mut report = create_report();
    let mut metrics = Metrics::default();
    metrics.memory.used_bytes = Some(1_073_741_824);
    metrics.memory.total_bytes = Some(17_179_869_184);
    metrics.battery.is_charging = Some(true);
    metrics.battery.is_plugged = Some(true);
    report.summary = Some(MetricsSummary {
        minimum: metrics.clone(),
        average: metrics.clone(),
        maximum: metrics,
    });

    let printed = format_recording_report(&report, &Utc);

    let table: Vec<&str> = printed.lines().skip(4).collect();
    assert_eq!(table.len(), 3);
    assert!(table[0].starts_with("Показатель"));
    assert!(table[0].ends_with("минимум      среднее     максимум"));
    assert_eq!(table[1], "Память");
    assert!(table[2].starts_with("  Занято"));
    assert!(table[2].ends_with("1,0 ГБ       1,0 ГБ       1,0 ГБ"));
}

#[test]
fn shows_process_leaders_with_load_of_one_core() {
    let mut report = create_report();
    let leader = ProcessSummary {
        name: "Final Cut Pro".to_owned(),
        average_load_percent: 212.4,
        peak_load_percent: 640.0,
        peak_memory_bytes: 3_221_225_472,
    };
    report.processes = ProcessLeaders {
        by_load: vec![leader.clone()],
        by_memory: vec![leader],
    };

    let printed = format_recording_report(&report, &Utc);

    assert!(printed.contains("Процессы по загрузке, % одного ядра\n"));
    assert!(printed.contains("212 %        640 %"));
    assert!(printed.contains("Процессы по памяти\n"));
    assert!(printed.ends_with("3,0 ГБ"));
}

#[test]
fn keeps_columns_aligned_with_a_long_process_name() {
    let mut report = create_report();
    let names = ["Google Chrome Helper (Aperitif Renderer)", "yes"];
    report.processes.by_memory = names
        .map(|name| ProcessSummary {
            name: name.to_owned(),
            average_load_percent: 0.0,
            peak_load_percent: 0.0,
            peak_memory_bytes: 3_221_225_472,
        })
        .to_vec();

    let printed = format_recording_report(&report, &Utc);

    let widths: Vec<usize> = printed
        .lines()
        .skip(5)
        .map(|line| line.chars().count())
        .collect();
    assert_eq!(widths.len(), 3);
    assert!(widths.iter().all(|width| *width == widths[0]));
}

fn create_report() -> RecordingReport {
    RecordingReport {
        recording: Recording {
            id: 5,
            name: Some("Рендер видео".to_owned()),
            started_at_ms: STARTED_AT_MS,
            ended_at_ms: Some(STARTED_AT_MS + DURATION_MS),
            end_reason: Some(EndReason::Stopped),
        },
        duration_ms: DURATION_MS,
        missed_ms: 0,
        summary: None,
        processes: ProcessLeaders {
            by_load: Vec::new(),
            by_memory: Vec::new(),
        },
    }
}
