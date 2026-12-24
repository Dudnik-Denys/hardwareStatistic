mod common;

use std::error::Error;
use std::path::PathBuf;

use hwstat_core::constants::{CHART_POINTS_MAX, GAP_INTERVALS, LIVE_INTERVAL, PROCESS_LEADERS};
use hwstat_core::process::ProcessUsage;
use hwstat_core::recording::{EndReason, Recording};
use hwstat_core::report::RecordingDetails;
use hwstat_core::sample::{Metrics, Sample};
use hwstat_core::storage::{Database, TimeRange};
use rusqlite::Connection;
use tempfile::TempDir;

use crate::common::{create_database_dir, create_process_usage};

// TYPES:

type TestResult<T = ()> = Result<T, Box<dyn Error>>;

// CONSTANTS:

const START_MS: i64 = 1_800_000_000_000;
const LIVE_MS: i64 = LIVE_INTERVAL.as_millis() as i64;
const GAP_MS: i64 = LIVE_MS * GAP_INTERVALS as i64;
const WHOLE_RANGE: TimeRange = TimeRange {
    from_ms: 0,
    to_ms: i64::MAX,
};

// STRUCTS:

struct RecordedDatabase {
    _directory: TempDir,
    path: PathBuf,
    database: Database,
}

impl RecordedDatabase {
    fn create() -> TestResult<Self> {
        let (directory, path) = create_database_dir()?;
        let database = Database::open_writer(&path)?;
        Ok(Self {
            _directory: directory,
            path,
            database,
        })
    }

    fn insert_load(&self, offset_ms: i64, load_percent: f32) -> TestResult {
        let mut sample = create_empty_sample(offset_ms);
        sample.metrics.cpu.load_percent = Some(load_percent);
        self.database.insert_sample(&sample)?;
        Ok(())
    }

    fn insert_processes(&self, offset_ms: i64, processes: &[ProcessUsage]) -> TestResult {
        let sample = create_empty_sample(offset_ms);
        self.database.insert_snapshot(&sample, processes)?;
        Ok(())
    }

    fn record(&self, from_offset_ms: i64, to_offset_ms: i64) -> TestResult<Recording> {
        let started = self
            .database
            .insert_recording(None, START_MS + from_offset_ms)?;
        let finished = self.database.finish_recording(
            started.id,
            START_MS + to_offset_ms,
            EndReason::Stopped,
        )?;
        Ok(finished)
    }

    fn read_details(&self, recording_id: i64) -> TestResult<RecordingDetails> {
        let details = self.database.recording_details(recording_id, START_MS)?;
        Ok(details.ok_or("запись не найдена")?)
    }

    fn list_process_names(&self) -> TestResult<Vec<String>> {
        let connection = Connection::open(&self.path)?;
        let mut statement = connection.prepare("SELECT name FROM process ORDER BY name")?;
        let names = statement.query_map([], |row| row.get(0))?;
        Ok(names.collect::<rusqlite::Result<_>>()?)
    }
}

// FUNCTIONS:

fn create_empty_sample(offset_ms: i64) -> Sample {
    Sample {
        taken_at_ms: START_MS + offset_ms,
        metrics: Metrics::default(),
    }
}

fn list_chart_offsets(details: &RecordingDetails) -> Vec<i64> {
    let samples = details.chart.samples.iter();
    samples
        .map(|sample| sample.taken_at_ms - START_MS)
        .collect()
}

#[test]
fn summarizes_minimum_average_and_maximum() -> TestResult {
    let recorded = RecordedDatabase::create()?;
    for (offset_ms, load) in [(1_000, 10.0), (2_000, 20.0), (3_000, 60.0)] {
        recorded.insert_load(offset_ms, load)?;
    }
    let recording = recorded.record(0, 3_000)?;

    let report = recorded.read_details(recording.id)?.report;

    let summary = report.summary.ok_or("нет итогов")?;
    assert_eq!(summary.minimum.cpu.load_percent, Some(10.0));
    assert_eq!(summary.average.cpu.load_percent, Some(30.0));
    assert_eq!(summary.maximum.cpu.load_percent, Some(60.0));
    assert_eq!(summary.average.gpu.load_percent, None);
    assert_eq!(report.duration_ms, 3_000);
    assert_eq!(report.missed_ms, 0);
    Ok(())
}

#[test]
fn has_no_summary_without_samples() -> TestResult {
    let recorded = RecordedDatabase::create()?;
    let recording = recorded.record(0, 10_000)?;

    let details = recorded.read_details(recording.id)?;

    assert_eq!(details.report.summary, None);
    assert_eq!(details.report.missed_ms, 10_000);
    assert_eq!(details.report.processes.by_load, []);
    assert_eq!(details.report.processes.by_memory, []);
    assert_eq!(details.chart.samples, []);
    Ok(())
}

#[test]
fn takes_samples_after_the_start_up_to_the_end() -> TestResult {
    let recorded = RecordedDatabase::create()?;
    for offset_ms in [0, 1_000, 2_000, 2_001] {
        recorded.insert_load(offset_ms, 10.0)?;
    }
    let recording = recorded.record(0, 2_000)?;

    let details = recorded.read_details(recording.id)?;

    assert_eq!(list_chart_offsets(&details), [1_000, 2_000]);
    Ok(())
}

#[test]
fn counts_only_long_gaps_as_missed() -> TestResult {
    let recorded = RecordedDatabase::create()?;
    let first_ms = GAP_MS + 1;
    let second_ms = first_ms + GAP_MS;
    recorded.insert_load(first_ms, 10.0)?;
    recorded.insert_load(second_ms, 10.0)?;
    let recording = recorded.record(0, second_ms + GAP_MS + 2)?;

    let report = recorded.read_details(recording.id)?.report;

    assert_eq!(report.missed_ms, first_ms + GAP_MS + 2);
    Ok(())
}

#[test]
fn reports_an_active_recording_up_to_now() -> TestResult {
    let recorded = RecordedDatabase::create()?;
    recorded.insert_load(1_000, 10.0)?;
    let recording = recorded.database.insert_recording(None, START_MS)?;

    let report = recorded
        .database
        .recording_report(recording.id, START_MS + 2_000)?
        .ok_or("нет отчёта")?;

    assert_eq!(report.duration_ms, 2_000);
    assert!(report.summary.is_some());
    Ok(())
}

#[test]
fn has_no_report_for_an_unknown_recording() -> TestResult {
    let recorded = RecordedDatabase::create()?;

    assert_eq!(recorded.database.recording_report(1, START_MS)?, None);
    assert_eq!(recorded.database.recording_details(1, START_MS)?, None);
    Ok(())
}

#[test]
fn keeps_samples_as_they_are_up_to_the_chart_limit() -> TestResult {
    let recorded = RecordedDatabase::create()?;
    for index in 1..=CHART_POINTS_MAX {
        recorded.insert_load(index * LIVE_MS, 10.0)?;
    }
    let recording = recorded.record(0, CHART_POINTS_MAX * LIVE_MS)?;

    let chart = recorded.read_details(recording.id)?.chart;

    assert_eq!(chart.samples.len() as i64, CHART_POINTS_MAX);
    assert_eq!(chart.gap_ms, GAP_MS);
    Ok(())
}

#[test]
fn limits_chart_points_of_a_longer_recording() -> TestResult {
    let recorded = RecordedDatabase::create()?;
    let sample_count = CHART_POINTS_MAX + 1;
    for index in 1..=sample_count {
        recorded.insert_load(index * LIVE_MS, 10.0)?;
    }
    let recording = recorded.record(0, sample_count * LIVE_MS)?;

    let chart = recorded.read_details(recording.id)?.chart;

    assert!(chart.samples.len() as i64 <= CHART_POINTS_MAX);
    assert!(chart.gap_ms > GAP_MS);
    Ok(())
}

#[test]
fn averages_chart_points_and_skips_empty_stretches() -> TestResult {
    let recorded = RecordedDatabase::create()?;
    let step_ms = 2 * LIVE_MS;
    recorded.insert_load(1_000, 10.0)?;
    recorded.insert_load(2_000, 30.0)?;
    recorded.insert_load(2_000_000, 50.0)?;
    let recording = recorded.record(0, CHART_POINTS_MAX * step_ms)?;

    let details = recorded.read_details(recording.id)?;

    assert_eq!(list_chart_offsets(&details), [1_500, 2_000_000]);
    let first = &details.chart.samples[0];
    assert_eq!(first.metrics.cpu.load_percent, Some(20.0));
    assert_eq!(details.chart.gap_ms, step_ms * i64::from(GAP_INTERVALS));
    Ok(())
}

#[test]
fn counts_a_process_missing_from_a_snapshot_as_idle() -> TestResult {
    let recorded = RecordedDatabase::create()?;
    let editor = create_process_usage("editor", 10.0);
    let render = create_process_usage("render", 80.0);
    recorded.insert_processes(1_000, &[editor.clone(), render.clone()])?;
    recorded.insert_processes(2_000, &[editor.clone(), render])?;
    recorded.insert_processes(3_000, std::slice::from_ref(&editor))?;
    recorded.insert_processes(4_000, &[editor])?;
    let recording = recorded.record(0, 4_000)?;

    let leaders = recorded.read_details(recording.id)?.report.processes;

    assert_eq!(leaders.by_load[0].name, "render");
    assert_eq!(leaders.by_load[0].average_load_percent, 40.0);
    assert_eq!(leaders.by_load[0].peak_load_percent, 80.0);
    assert_eq!(leaders.by_load[1].average_load_percent, 10.0);
    Ok(())
}

#[test]
fn keeps_only_the_leading_processes() -> TestResult {
    let recorded = RecordedDatabase::create()?;
    let processes: Vec<ProcessUsage> = (0..=PROCESS_LEADERS)
        .map(|index| create_process_usage(&format!("process-{index:02}"), 10.0))
        .collect();
    recorded.insert_processes(1_000, &processes)?;
    let recording = recorded.record(0, 1_000)?;

    let leaders = recorded.read_details(recording.id)?.report.processes;

    assert_eq!(leaders.by_load.len(), PROCESS_LEADERS);
    assert_eq!(leaders.by_memory.len(), PROCESS_LEADERS);
    assert_eq!(leaders.by_load[0].name, "process-00");
    Ok(())
}

#[test]
fn ranks_an_idle_process_only_by_memory() -> TestResult {
    let recorded = RecordedDatabase::create()?;
    let processes = [
        create_process_usage("busy", 10.0),
        create_process_usage("idle", 0.0),
    ];
    recorded.insert_processes(1_000, &processes)?;
    let recording = recorded.record(0, 1_000)?;

    let leaders = recorded.read_details(recording.id)?.report.processes;

    assert_eq!(leaders.by_load.len(), 1);
    assert_eq!(leaders.by_load[0].name, "busy");
    assert_eq!(leaders.by_memory.len(), processes.len());
    Ok(())
}

#[test]
fn deletes_processes_of_one_recording_and_keeps_samples() -> TestResult {
    let recorded = RecordedDatabase::create()?;
    let shared = create_process_usage("shared", 10.0);
    let own = create_process_usage("own", 10.0);
    recorded.insert_processes(1_000, &[shared.clone(), own])?;
    let deleted = recorded.record(0, 1_000)?;
    recorded.insert_processes(3_000, &[shared])?;
    let kept = recorded.record(2_000, 3_000)?;

    recorded.database.delete_recording(deleted.id)?;

    assert_eq!(
        recorded.database.list_recordings()?,
        std::slice::from_ref(&kept)
    );
    assert_eq!(recorded.database.list_samples(WHOLE_RANGE)?.len(), 2);
    assert_eq!(recorded.list_process_names()?, ["shared"]);
    let leaders = recorded.read_details(kept.id)?.report.processes;
    assert_eq!(leaders.by_load[0].name, "shared");
    Ok(())
}
