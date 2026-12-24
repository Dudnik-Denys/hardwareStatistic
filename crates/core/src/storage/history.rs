use crate::history::{self, DataSource, HistoryCoverage, HistoryDetails, HistoryRange};
use crate::report::{MetricsSummary, RecordingChart};

use super::report::{self, Aggregate};
use super::{Database, StorageError, TimeRange};

// STRUCTS:

impl Database {
    pub fn history_details(
        &self,
        range: HistoryRange,
        now_ms: i64,
    ) -> Result<HistoryDetails, StorageError> {
        let range = history::clamp_history_range(range, now_ms);
        let bounds = find_bounds(range);
        let processes = self.summarize_processes(DataSource::Minutes, bounds)?;
        Ok(HistoryDetails {
            coverage: self.measure_coverage(range, now_ms)?,
            summary: self.summarize_minute_metrics(bounds)?,
            processes: report::rank_processes(processes),
            chart: self.build_history_chart(range, now_ms)?,
            range,
        })
    }

    fn measure_coverage(
        &self,
        range: HistoryRange,
        now_ms: i64,
    ) -> Result<HistoryCoverage, StorageError> {
        let minute_count = self.count_minutes(find_bounds(range))?;
        Ok(HistoryCoverage {
            measured_ms: minute_count.saturating_mul(history::MINUTE_MS),
            has_earlier: self.has_minute_before(range.from_ms)?,
            has_later: range.to_ms < history::find_minute_start(now_ms),
        })
    }

    fn count_minutes(&self, range: TimeRange) -> Result<i64, StorageError> {
        let kind = Aggregate::Average.minute_kind();
        let minute_count = self.connection.query_row(
            "SELECT COUNT(*) FROM sample_minute
             WHERE kind = ?1 AND taken_at_ms BETWEEN ?2 AND ?3",
            [kind, range.from_ms, range.to_ms],
            |row| row.get(0),
        )?;
        Ok(minute_count)
    }

    fn has_minute_before(&self, before_ms: i64) -> Result<bool, StorageError> {
        let kind = Aggregate::Average.minute_kind();
        let has_minute = self.connection.query_row(
            "SELECT EXISTS(SELECT 1 FROM sample_minute WHERE kind = ?1 AND taken_at_ms < ?2)",
            [kind, before_ms],
            |row| row.get(0),
        )?;
        Ok(has_minute)
    }

    fn summarize_minute_metrics(
        &self,
        range: TimeRange,
    ) -> Result<Option<MetricsSummary>, StorageError> {
        let summary = self.connection.query_row(
            &build_minute_summary_query(),
            [range.from_ms, range.to_ms],
            report::decode_summary,
        )?;
        Ok(summary)
    }

    fn build_history_chart(
        &self,
        range: HistoryRange,
        now_ms: i64,
    ) -> Result<RecordingChart, StorageError> {
        let plan = history::plan_history_chart(range, now_ms);
        let samples = self.list_averaged_samples(plan.source, find_bounds(range), plan.step_ms)?;
        Ok(report::create_chart(plan.step_ms, samples))
    }
}

// FUNCTIONS:

fn find_bounds(range: HistoryRange) -> TimeRange {
    TimeRange {
        from_ms: range.from_ms,
        to_ms: range.to_ms.saturating_sub(1),
    }
}

fn build_minute_summary_query() -> String {
    let columns = report::build_aggregate_columns(|aggregate, name| {
        let kind = aggregate.minute_kind();
        format!("CASE WHEN kind = {kind} THEN {name} END")
    });
    let kinds = Aggregate::list_minute_kinds();
    format!(
        "SELECT COUNT(*), {columns} FROM sample_minute
         WHERE kind IN ({kinds}) AND taken_at_ms BETWEEN ?1 AND ?2"
    )
}
