#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::constants::{
    BACKGROUND_INTERVAL, CHART_POINTS_MAX, DETAILED_RETENTION, HISTORY_SPAN_MAX, HISTORY_SPAN_MIN,
};
use crate::report::{MetricsSummary, ProcessLeaders, RecordingChart};

// TYPES:

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct HistoryRange {
    pub from_ms: i64,
    pub to_ms: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct HistoryDetails {
    pub range: HistoryRange,
    pub coverage: HistoryCoverage,
    pub summary: Option<MetricsSummary>,
    pub processes: ProcessLeaders,
    pub chart: RecordingChart,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct HistoryCoverage {
    pub measured_ms: i64,
    pub has_earlier: bool,
    pub has_later: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DataSource {
    Detailed,
    Minutes,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ChartPlan {
    pub(crate) source: DataSource,
    pub(crate) step_ms: i64,
}

// CONSTANTS:

pub(crate) const MINUTE_MS: i64 = 60_000;

const SHORTEST_STEP_MS: i64 = BACKGROUND_INTERVAL.as_millis() as i64;
const DETAILED_RETENTION_MS: i64 = DETAILED_RETENTION.as_millis() as i64;
const SPAN_MIN_MS: i64 = HISTORY_SPAN_MIN.as_millis() as i64;
const SPAN_MAX_MS: i64 = HISTORY_SPAN_MAX.as_millis() as i64;

// FUNCTIONS:

pub(crate) fn find_minute_start(time_ms: i64) -> i64 {
    time_ms.div_euclid(MINUTE_MS).saturating_mul(MINUTE_MS)
}

pub(crate) fn clamp_history_range(requested: HistoryRange, now_ms: i64) -> HistoryRange {
    let to_ms = find_minute_start(requested.to_ms.min(now_ms));
    let earliest_from_ms = to_ms.saturating_sub(SPAN_MAX_MS);
    let latest_from_ms = to_ms.saturating_sub(SPAN_MIN_MS);
    let from_ms = find_minute_start(requested.from_ms).clamp(earliest_from_ms, latest_from_ms);
    HistoryRange { from_ms, to_ms }
}

pub(crate) fn plan_history_chart(range: HistoryRange, now_ms: i64) -> ChartPlan {
    let span_ms = range.to_ms.saturating_sub(range.from_ms);
    let step_ms = find_point_step_ms(span_ms).max(SHORTEST_STEP_MS);
    let detailed_from_ms = now_ms.saturating_sub(DETAILED_RETENTION_MS);

    if step_ms < MINUTE_MS && range.from_ms >= detailed_from_ms {
        return ChartPlan {
            source: DataSource::Detailed,
            step_ms,
        };
    }

    ChartPlan {
        source: DataSource::Minutes,
        step_ms: round_up_to_minutes(step_ms),
    }
}

pub(crate) fn find_point_step_ms(span_ms: i64) -> i64 {
    span_ms.saturating_add(CHART_POINTS_MAX - 1) / CHART_POINTS_MAX
}

fn round_up_to_minutes(duration_ms: i64) -> i64 {
    find_minute_start(duration_ms.saturating_add(MINUTE_MS - 1))
}
