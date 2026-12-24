#[cfg(test)]
mod tests;

use chrono::TimeZone;
use hwstat_core::recording::EndReason;
use hwstat_core::report::{MetricsSummary, ProcessSummary, RecordingReport};
use hwstat_core::sample::Metrics;

use super::time::{format_duration, format_moment};
use super::{
    Group, format_bytes, format_percent, format_titled_block, list_groups, name_recording,
};

// TYPES:

type ProcessRow<'a> = (&'a str, Vec<String>);

// CONSTANTS:

const METRICS_TITLE: &str = "Показатель";
const METRICS_COLUMNS: [&str; 3] = ["минимум", "среднее", "максимум"];
const PROCESS_TITLE: &str = "  Процесс";
const LOAD_LEADERS_TITLE: &str = "Процессы по загрузке, % одного ядра";
const LOAD_COLUMNS: [&str; 2] = ["средняя", "пик"];
const MEMORY_LEADERS_TITLE: &str = "Процессы по памяти";
const MEMORY_COLUMNS: [&str; 1] = ["пик"];
const LABEL_INDENT: usize = 2;
const LABEL_WIDTH: usize = 32;
const VALUE_WIDTH: usize = 13;

// FUNCTIONS:

pub fn format_recording_report(report: &RecordingReport, time_zone: &impl TimeZone) -> String {
    let sections = [
        Some(format_heading(report, time_zone)),
        report.summary.as_ref().and_then(format_summary),
        format_load_leaders(&report.processes.by_load),
        format_memory_leaders(&report.processes.by_memory),
    ];
    let printed: Vec<String> = sections.into_iter().flatten().collect();
    printed.join("\n\n")
}

fn format_heading(report: &RecordingReport, time_zone: &impl TimeZone) -> String {
    let recording = &report.recording;
    let name = name_recording(recording, time_zone);
    let started = format_moment(recording.started_at_ms, time_zone);
    let reason = recording.end_reason.and_then(describe_end_reason);
    let missed = (report.missed_ms > 0).then(|| format_duration(report.missed_ms));
    let lines = [
        Some(format!("Запись № {}: {name}", recording.id)),
        Some(format!("Начало: {started}")),
        Some(format!(
            "Длительность: {}",
            format_duration(report.duration_ms)
        )),
        reason.map(|reason| format!("Завершение: {reason}")),
        missed.map(|missed| format!("Без замеров: {missed}")),
    ];
    let printed: Vec<String> = lines.into_iter().flatten().collect();
    printed.join("\n")
}

fn describe_end_reason(reason: EndReason) -> Option<&'static str> {
    match reason {
        EndReason::Stopped => None,
        EndReason::TimeLimit => Some("остановлена автоматически"),
        EndReason::AppQuit => Some("завершена при выходе из приложения"),
        EndReason::Interrupted => Some("прервана: приложение закрылось неожиданно"),
    }
}

fn format_summary(summary: &MetricsSummary) -> Option<String> {
    let minimums = list_summarized_groups(&summary.minimum);
    let averages = list_summarized_groups(&summary.average);
    let maximums = list_summarized_groups(&summary.maximum);
    let groups = minimums
        .into_iter()
        .zip(averages)
        .zip(maximums)
        .filter_map(|((minimum, average), maximum)| {
            format_summary_group([minimum, average, maximum])
        })
        .collect();
    let header = format_columns(METRICS_TITLE, &METRICS_COLUMNS);
    format_titled_block(&header, groups)
}

fn list_summarized_groups(metrics: &Metrics) -> [Group; 6] {
    let mut summarized = metrics.clone();
    summarized.memory.total_bytes = None;
    summarized.battery.is_charging = None;
    summarized.battery.is_plugged = None;
    list_groups(&summarized)
}

fn format_summary_group(groups: [Group; 3]) -> Option<String> {
    let [(title, minimums), (_, averages), (_, maximums)] = groups;
    let lines = minimums
        .into_iter()
        .zip(averages)
        .zip(maximums)
        .filter_map(|(((name, minimum), (_, average)), (_, maximum))| {
            let values = [&*minimum?, &*average?, &*maximum?];
            Some(format_columns(&format!("  {name}"), &values))
        })
        .collect();
    format_titled_block(title, lines)
}

fn format_load_leaders(leaders: &[ProcessSummary]) -> Option<String> {
    let rows = leaders.iter().map(|leader| {
        let average = format_percent(leader.average_load_percent);
        let peak = format_percent(leader.peak_load_percent);
        (leader.name.as_str(), vec![average, peak])
    });
    format_process_table(LOAD_LEADERS_TITLE, &LOAD_COLUMNS, rows.collect())
}

fn format_memory_leaders(leaders: &[ProcessSummary]) -> Option<String> {
    let rows = leaders.iter().map(|leader| {
        let peak = format_bytes(leader.peak_memory_bytes);
        (leader.name.as_str(), vec![peak])
    });
    format_process_table(MEMORY_LEADERS_TITLE, &MEMORY_COLUMNS, rows.collect())
}

fn format_process_table(
    title: &str,
    columns: &[&str],
    rows: Vec<ProcessRow<'_>>,
) -> Option<String> {
    let label_width = measure_label_width(&rows);
    let header = format_wide_columns(PROCESS_TITLE, columns, label_width);
    let lines = rows.iter().map(|(name, values)| {
        let values: Vec<&str> = values.iter().map(String::as_str).collect();
        format_wide_columns(&format!("  {name}"), &values, label_width)
    });
    format_titled_block(&format!("{title}\n{header}"), lines.collect())
}

fn measure_label_width(rows: &[ProcessRow<'_>]) -> usize {
    let longest = rows.iter().map(|(name, _)| name.chars().count()).max();
    LABEL_WIDTH.max(longest.unwrap_or_default() + LABEL_INDENT)
}

fn format_columns(label: &str, values: &[&str]) -> String {
    format_wide_columns(label, values, LABEL_WIDTH)
}

fn format_wide_columns(label: &str, values: &[&str], label_width: usize) -> String {
    let columns: String = values
        .iter()
        .map(|value| format!("{value:>VALUE_WIDTH$}"))
        .collect();
    format!("{label:<label_width$}{columns}")
}
