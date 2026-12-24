use std::cmp::Ordering;

use rusqlite::Row;

use crate::constants::{CHART_POINTS_MAX, GAP_INTERVALS, LIVE_INTERVAL, PROCESS_LEADERS};
use crate::history;
use crate::recording::Recording;
use crate::report::{
    MetricsSummary, ProcessLeaders, ProcessSummary, RecordingChart, RecordingDetails,
    RecordingReport,
};
use crate::sample::Sample;

use super::{Database, StorageError, TimeRange, row};

// TYPES:

#[derive(Clone, Copy)]
pub(super) enum Aggregate {
    Minimum,
    Average,
    Maximum,
}

impl Aggregate {
    pub(super) const ALL: [Self; 3] = [Self::Minimum, Self::Average, Self::Maximum];

    pub(super) fn minute_kind(self) -> i64 {
        match self {
            Self::Minimum => 0,
            Self::Average => 1,
            Self::Maximum => 2,
        }
    }

    pub(super) fn list_minute_kinds() -> String {
        Self::ALL
            .map(|aggregate| aggregate.minute_kind().to_string())
            .join(", ")
    }

    pub(super) fn format_column(self, column: &str) -> String {
        match self {
            Self::Minimum => format!("MIN({column})"),
            Self::Average => format_average(column),
            Self::Maximum => format!("MAX({column})"),
        }
    }
}

// CONSTANTS:

const SUM_MISSED_TIME: &str = "
    WITH points AS (
        SELECT taken_at_ms AS at_ms FROM sample WHERE taken_at_ms BETWEEN ?1 AND ?2
        UNION ALL SELECT ?3
        UNION ALL SELECT ?2
    ),
    gaps AS (SELECT at_ms - LAG(at_ms) OVER (ORDER BY at_ms) AS gap_ms FROM points)
    SELECT COALESCE(SUM(gap_ms), 0) FROM gaps WHERE gap_ms > ?4";

// STRUCTS:

impl Database {
    pub fn recording_details(
        &self,
        recording_id: i64,
        now_ms: i64,
    ) -> Result<Option<RecordingDetails>, StorageError> {
        let Some(report) = self.recording_report(recording_id, now_ms)? else {
            return Ok(None);
        };

        let chart = self.build_chart(report.recording.sample_range(now_ms))?;
        Ok(Some(RecordingDetails { report, chart }))
    }

    pub fn recording_report(
        &self,
        recording_id: i64,
        now_ms: i64,
    ) -> Result<Option<RecordingReport>, StorageError> {
        self.find_recording(recording_id)?
            .map(|recording| self.build_report(recording, now_ms))
            .transpose()
    }

    fn build_report(
        &self,
        recording: Recording,
        now_ms: i64,
    ) -> Result<RecordingReport, StorageError> {
        let range = recording.sample_range(now_ms);
        Ok(RecordingReport {
            duration_ms: range.to_ms.saturating_sub(recording.started_at_ms),
            missed_ms: self.sum_missed_time(range, recording.started_at_ms)?,
            summary: self.summarize_metrics(range)?,
            processes: rank_processes(
                self.summarize_processes(history::DataSource::Detailed, range)?,
            ),
            recording,
        })
    }

    fn sum_missed_time(&self, range: TimeRange, started_at_ms: i64) -> Result<i64, StorageError> {
        let longest_gap_ms = live_interval_ms() * i64::from(GAP_INTERVALS);
        let missed_ms = self.connection.query_row(
            SUM_MISSED_TIME,
            [range.from_ms, range.to_ms, started_at_ms, longest_gap_ms],
            |row| row.get(0),
        )?;
        Ok(missed_ms)
    }

    fn summarize_metrics(&self, range: TimeRange) -> Result<Option<MetricsSummary>, StorageError> {
        let summary = self.connection.query_row(
            &build_summary_query(),
            [range.from_ms, range.to_ms],
            decode_summary,
        )?;
        Ok(summary)
    }

    pub(super) fn summarize_processes(
        &self,
        source: history::DataSource,
        range: TimeRange,
    ) -> Result<Vec<ProcessSummary>, StorageError> {
        let mut statement = self
            .connection
            .prepare(&build_process_summary_query(source))?;
        let rows = statement.query_map([range.from_ms, range.to_ms], decode_process_summary)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    fn build_chart(&self, range: TimeRange) -> Result<RecordingChart, StorageError> {
        let span_ms = range.to_ms.saturating_sub(range.from_ms).saturating_add(1);
        if span_ms <= live_interval_ms() * CHART_POINTS_MAX {
            return Ok(create_chart(live_interval_ms(), self.list_samples(range)?));
        }

        let step_ms = history::find_point_step_ms(span_ms);
        Ok(create_chart(
            step_ms,
            self.list_averaged_samples(history::DataSource::Detailed, range, step_ms)?,
        ))
    }

    pub(super) fn list_averaged_samples(
        &self,
        source: history::DataSource,
        range: TimeRange,
        step_ms: i64,
    ) -> Result<Vec<Sample>, StorageError> {
        let mut statement = self.connection.prepare(&build_average_query(source))?;
        let rows = statement.query_map([range.from_ms, range.to_ms, step_ms], row::decode_row)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
}

// FUNCTIONS:

fn live_interval_ms() -> i64 {
    i64::try_from(LIVE_INTERVAL.as_millis()).unwrap_or(i64::MAX)
}

pub(super) fn create_chart(step_ms: i64, samples: Vec<Sample>) -> RecordingChart {
    RecordingChart {
        gap_ms: step_ms.saturating_mul(i64::from(GAP_INTERVALS)),
        samples,
    }
}

pub(super) fn build_aggregate_columns(select_value: impl Fn(Aggregate, &str) -> String) -> String {
    let names = row::list_metric_names();
    let columns: Vec<String> = Aggregate::ALL
        .into_iter()
        .flat_map(|aggregate| {
            names
                .iter()
                .map(|name| aggregate.format_column(&select_value(aggregate, name)))
                .collect::<Vec<_>>()
        })
        .collect();
    columns.join(", ")
}

fn build_summary_query() -> String {
    let columns = build_aggregate_columns(|_, name| name.to_owned());
    format!("SELECT COUNT(*), {columns} FROM sample WHERE taken_at_ms BETWEEN ?1 AND ?2")
}

fn build_average_query(source: history::DataSource) -> String {
    let names = row::list_column_names();
    let averages: Vec<String> = names.iter().map(|name| format_average(name)).collect();
    let columns = averages.join(", ");
    let rows = match source {
        history::DataSource::Detailed => "sample WHERE".to_owned(),
        history::DataSource::Minutes => {
            let kind = Aggregate::Average.minute_kind();
            format!("sample_minute WHERE kind = {kind} AND")
        }
    };
    format!(
        "SELECT {columns} FROM {rows} taken_at_ms BETWEEN ?1 AND ?2
         GROUP BY (taken_at_ms - ?1) / ?3 ORDER BY 1"
    )
}

fn build_process_summary_query(source: history::DataSource) -> String {
    let table = source.process_table();
    format!(
        "WITH recorded AS (SELECT * FROM {table} WHERE taken_at_ms BETWEEN ?1 AND ?2)
         SELECT
             process.name,
             SUM(cpu_load_centipercent) / 100.0
                 / (SELECT COUNT(DISTINCT taken_at_ms) FROM recorded),
             MAX(cpu_load_centipercent),
             MAX(memory_bytes)
         FROM recorded JOIN process ON process.id = recorded.process_id
         GROUP BY process.id"
    )
}

fn format_average(column: &str) -> String {
    format!("CAST(ROUND(AVG({column})) AS INTEGER)")
}

pub(super) fn decode_summary(row: &Row<'_>) -> rusqlite::Result<Option<MetricsSummary>> {
    let sample_count: i64 = row.get(0)?;
    if sample_count == 0 {
        return Ok(None);
    }

    let metric_count = row::list_metric_names().len();
    Ok(Some(MetricsSummary {
        minimum: row::decode_metrics(row, 1)?,
        average: row::decode_metrics(row, 1 + metric_count)?,
        maximum: row::decode_metrics(row, 1 + 2 * metric_count)?,
    }))
}

fn decode_process_summary(row: &Row<'_>) -> rusqlite::Result<ProcessSummary> {
    let average_load_percent: f64 = row.get(1)?;
    let peak_memory_bytes: i64 = row.get(3)?;
    Ok(ProcessSummary {
        name: row.get(0)?,
        average_load_percent: average_load_percent as f32,
        peak_load_percent: row::decode_load(row.get(2)?).unwrap_or_default(),
        peak_memory_bytes: u64::try_from(peak_memory_bytes).unwrap_or_default(),
    })
}

pub(super) fn rank_processes(summaries: Vec<ProcessSummary>) -> ProcessLeaders {
    let loaded = summaries
        .iter()
        .filter(|summary| summary.average_load_percent > 0.0)
        .cloned()
        .collect();
    ProcessLeaders {
        by_load: take_leaders(loaded, compare_by_load),
        by_memory: take_leaders(summaries, compare_by_memory),
    }
}

fn take_leaders(
    mut summaries: Vec<ProcessSummary>,
    compare: fn(&ProcessSummary, &ProcessSummary) -> Ordering,
) -> Vec<ProcessSummary> {
    summaries.sort_by(|left, right| compare(left, right).then_with(|| left.name.cmp(&right.name)));
    summaries.truncate(PROCESS_LEADERS);
    summaries
}

fn compare_by_load(left: &ProcessSummary, right: &ProcessSummary) -> Ordering {
    right
        .average_load_percent
        .total_cmp(&left.average_load_percent)
}

fn compare_by_memory(left: &ProcessSummary, right: &ProcessSummary) -> Ordering {
    right.peak_memory_bytes.cmp(&left.peak_memory_bytes)
}
