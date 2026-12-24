use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::recording::Recording;
use crate::sample::{Metrics, Sample};

// TYPES:

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct RecordingDetails {
    pub report: RecordingReport,
    pub chart: RecordingChart,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct RecordingReport {
    pub recording: Recording,
    pub duration_ms: i64,
    pub missed_ms: i64,
    pub summary: Option<MetricsSummary>,
    pub processes: ProcessLeaders,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct MetricsSummary {
    pub minimum: Metrics,
    pub average: Metrics,
    pub maximum: Metrics,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ProcessLeaders {
    pub by_load: Vec<ProcessSummary>,
    pub by_memory: Vec<ProcessSummary>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ProcessSummary {
    pub name: String,
    pub average_load_percent: f32,
    pub peak_load_percent: f32,
    pub peak_memory_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct RecordingChart {
    pub gap_ms: i64,
    pub samples: Vec<Sample>,
}
