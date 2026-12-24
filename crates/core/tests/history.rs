mod common;

use std::error::Error;
use std::path::PathBuf;

use hwstat_core::constants::{
    BACKGROUND_INTERVAL, DETAILED_RETENTION, GAP_INTERVALS, LIVE_INTERVAL, MINUTE_RETENTION,
};
use hwstat_core::history::{HistoryCoverage, HistoryDetails, HistoryRange};
use hwstat_core::process::ProcessUsage;
use hwstat_core::recording::{EndReason, Recording};
use hwstat_core::storage::{Database, TimeRange};
use tempfile::TempDir;

use crate::common::database::list_process_names;
use crate::common::{create_database_dir, create_load_sample, create_process_usage};

// TYPES:

type TestResult<T = ()> = Result<T, Box<dyn Error>>;

// CONSTANTS:

const NOW_MS: i64 = 1_800_000_000_000;
const MINUTE_MS: i64 = 60_000;
const HOUR_MS: i64 = 60 * MINUTE_MS;
const DAY_MS: i64 = 24 * HOUR_MS;
const FIRST_MINUTE_MS: i64 = NOW_MS - 10 * MINUTE_MS;
const SECOND_MINUTE_MS: i64 = FIRST_MINUTE_MS + MINUTE_MS;
const BACKGROUND_MS: i64 = BACKGROUND_INTERVAL.as_millis() as i64;
const LIVE_MS: i64 = LIVE_INTERVAL.as_millis() as i64;
const DETAILED_RETENTION_MS: i64 = DETAILED_RETENTION.as_millis() as i64;
const MINUTE_RETENTION_MS: i64 = MINUTE_RETENTION.as_millis() as i64;
const WHOLE_RANGE: TimeRange = TimeRange {
    from_ms: 0,
    to_ms: i64::MAX,
};

// STRUCTS:

struct HistoryDatabase {
    _directory: TempDir,
    path: PathBuf,
    database: Database,
}

impl HistoryDatabase {
    fn create() -> TestResult<Self> {
        let (directory, path) = create_database_dir()?;
        let database = Database::open_writer(&path)?;
        Ok(Self {
            _directory: directory,
            path,
            database,
        })
    }

    fn insert_load(&self, taken_at_ms: i64, load_percent: f32) -> TestResult {
        let sample = create_load_sample(taken_at_ms, load_percent);
        self.database.insert_sample(&sample)?;
        Ok(())
    }

    fn insert_minute_processes(&self, minute_ms: i64, names: &[&str]) -> TestResult {
        let processes = create_process_usages(names);
        self.database
            .insert_minute_processes(minute_ms, &processes)?;
        Ok(())
    }

    fn record_process(&self, started_at_ms: i64, names: &[&str]) -> TestResult<Recording> {
        let started = self.database.insert_recording(None, started_at_ms)?;
        let processes = create_process_usages(names);
        let sample = create_load_sample(started_at_ms + LIVE_MS, 10.0);
        self.database.insert_snapshot(&sample, &processes)?;
        let finished =
            self.database
                .finish_recording(started.id, sample.taken_at_ms, EndReason::Stopped)?;
        Ok(finished)
    }

    fn read_history(&self, from_ms: i64, to_ms: i64) -> TestResult<HistoryDetails> {
        let range = HistoryRange { from_ms, to_ms };
        Ok(self.database.history_details(range, NOW_MS)?)
    }

    fn read_recent_history(&self) -> TestResult<HistoryDetails> {
        self.read_history(FIRST_MINUTE_MS, NOW_MS)
    }

    fn list_sample_times(&self) -> TestResult<Vec<i64>> {
        let samples = self.database.list_samples(WHOLE_RANGE)?;
        Ok(samples.iter().map(|sample| sample.taken_at_ms).collect())
    }
}

// FUNCTIONS:

fn create_process_usages(names: &[&str]) -> Vec<ProcessUsage> {
    names
        .iter()
        .map(|name| create_process_usage(name, 10.0))
        .collect()
}

fn list_history_names(details: &HistoryDetails) -> Vec<&str> {
    let summaries = details.processes.by_memory.iter();
    summaries.map(|summary| summary.name.as_str()).collect()
}

#[test]
fn summarizes_minimum_average_and_maximum_of_a_minute() -> TestResult {
    let history = HistoryDatabase::create()?;
    for (offset_ms, load) in [(0, 10.0), (20_000, 20.0), (MINUTE_MS - 1, 60.0)] {
        history.insert_load(FIRST_MINUTE_MS + offset_ms, load)?;
    }

    history.database.summarize_minutes(NOW_MS)?;

    let details = history.read_recent_history()?;
    let summary = details.summary.ok_or("нет итогов")?;
    assert_eq!(summary.minimum.cpu.load_percent, Some(10.0));
    assert_eq!(summary.average.cpu.load_percent, Some(30.0));
    assert_eq!(summary.maximum.cpu.load_percent, Some(60.0));
    assert_eq!(summary.average.gpu.load_percent, None);
    assert_eq!(details.coverage.measured_ms, MINUTE_MS);
    Ok(())
}

#[test]
fn leaves_the_current_minute_unsummarized() -> TestResult {
    let history = HistoryDatabase::create()?;
    history.insert_load(NOW_MS - MINUTE_MS, 10.0)?;
    history.insert_load(NOW_MS, 10.0)?;
    let later_ms = NOW_MS + MINUTE_MS;
    let range = HistoryRange {
        from_ms: FIRST_MINUTE_MS,
        to_ms: later_ms,
    };

    history.database.summarize_minutes(later_ms - 1)?;
    let early = history.database.history_details(range, later_ms)?;
    history.database.summarize_minutes(later_ms)?;
    let complete = history.database.history_details(range, later_ms)?;

    assert_eq!(early.coverage.measured_ms, MINUTE_MS);
    assert_eq!(complete.coverage.measured_ms, 2 * MINUTE_MS);
    Ok(())
}

#[test]
fn catches_up_minutes_left_over_after_a_restart() -> TestResult {
    let mut history = HistoryDatabase::create()?;
    history.insert_load(FIRST_MINUTE_MS, 10.0)?;
    history.database.summarize_minutes(SECOND_MINUTE_MS)?;
    history.insert_load(SECOND_MINUTE_MS, 10.0)?;
    history.insert_load(SECOND_MINUTE_MS + MINUTE_MS, 10.0)?;
    history.database = Database::open_writer(&history.path)?;

    history.database.summarize_minutes(NOW_MS)?;

    let details = history.read_recent_history()?;
    assert_eq!(details.coverage.measured_ms, 3 * MINUTE_MS);
    Ok(())
}

#[test]
fn has_no_minute_without_samples() -> TestResult {
    let history = HistoryDatabase::create()?;
    history.insert_load(FIRST_MINUTE_MS, 10.0)?;
    history.insert_load(FIRST_MINUTE_MS + 2 * MINUTE_MS, 10.0)?;

    history.database.summarize_minutes(NOW_MS)?;

    let details = history.read_recent_history()?;
    assert_eq!(details.coverage.measured_ms, 2 * MINUTE_MS);
    Ok(())
}

#[test]
fn changes_nothing_when_summarized_again() -> TestResult {
    let history = HistoryDatabase::create()?;
    history.insert_load(FIRST_MINUTE_MS, 10.0)?;
    history.database.summarize_minutes(NOW_MS)?;
    let summarized = history.read_recent_history()?;

    history.database.summarize_minutes(NOW_MS)?;

    assert_eq!(history.read_recent_history()?, summarized);
    Ok(())
}

#[test]
fn is_not_blocked_by_a_sample_from_the_future() -> TestResult {
    let history = HistoryDatabase::create()?;
    history.insert_load(NOW_MS + HOUR_MS, 10.0)?;
    history.insert_load(FIRST_MINUTE_MS, 10.0)?;
    history.database.summarize_minutes(SECOND_MINUTE_MS)?;
    history.insert_load(SECOND_MINUTE_MS, 10.0)?;

    history.database.summarize_minutes(NOW_MS)?;

    let details = history.read_recent_history()?;
    assert_eq!(details.coverage.measured_ms, 2 * MINUTE_MS);
    Ok(())
}

#[test]
fn summarizes_minutes_after_the_clock_goes_back() -> TestResult {
    let history = HistoryDatabase::create()?;
    history.insert_load(SECOND_MINUTE_MS, 10.0)?;
    history.database.summarize_minutes(NOW_MS)?;
    history.insert_load(FIRST_MINUTE_MS, 10.0)?;

    history.database.summarize_minutes(SECOND_MINUTE_MS)?;

    let details = history.read_recent_history()?;
    assert_eq!(details.coverage.measured_ms, 2 * MINUTE_MS);
    Ok(())
}

#[test]
fn deletes_samples_older_than_the_detailed_retention() -> TestResult {
    let history = HistoryDatabase::create()?;
    let oldest_kept_ms = NOW_MS - DETAILED_RETENTION_MS;
    history.insert_load(oldest_kept_ms - 1, 10.0)?;
    history.insert_load(oldest_kept_ms, 10.0)?;

    history.database.delete_expired(NOW_MS)?;

    assert_eq!(history.list_sample_times()?, [oldest_kept_ms]);
    Ok(())
}

#[test]
fn deletes_minutes_and_their_processes_older_than_a_year() -> TestResult {
    let history = HistoryDatabase::create()?;
    let oldest_kept_ms = NOW_MS - MINUTE_RETENTION_MS;
    let expired_ms = oldest_kept_ms - MINUTE_MS;
    history.insert_load(expired_ms, 10.0)?;
    history.insert_load(oldest_kept_ms, 40.0)?;
    history.database.summarize_minutes(NOW_MS)?;
    history.insert_minute_processes(expired_ms, &["expired"])?;
    history.insert_minute_processes(oldest_kept_ms, &["kept"])?;

    history.database.delete_expired(NOW_MS)?;

    let details = history.read_history(expired_ms, oldest_kept_ms + MINUTE_MS)?;
    let summary = details.summary.as_ref().ok_or("нет итогов")?;
    assert_eq!(summary.minimum.cpu.load_percent, Some(40.0));
    assert_eq!(summary.maximum.cpu.load_percent, Some(40.0));
    assert_eq!(details.coverage.measured_ms, MINUTE_MS);
    assert!(!details.coverage.has_earlier);
    assert_eq!(list_history_names(&details), ["kept"]);
    assert_eq!(list_process_names(&history.path)?, ["kept"]);
    Ok(())
}

#[test]
fn keeps_samples_of_an_old_recording_until_it_is_deleted() -> TestResult {
    let history = HistoryDatabase::create()?;
    let started_at_ms = NOW_MS - DETAILED_RETENTION_MS - HOUR_MS;
    for offset in 0..=3 {
        history.insert_load(started_at_ms + offset * LIVE_MS, 10.0)?;
    }
    let started = history.database.insert_recording(None, started_at_ms)?;
    let ended_at_ms = started_at_ms + 2 * LIVE_MS;
    history
        .database
        .finish_recording(started.id, ended_at_ms, EndReason::Stopped)?;

    history.database.delete_expired(NOW_MS)?;
    let kept = history.list_sample_times()?;
    history.database.delete_recording(started.id)?;
    history.database.delete_expired(NOW_MS)?;

    assert_eq!(kept, [started_at_ms + LIVE_MS, ended_at_ms]);
    assert_eq!(history.list_sample_times()?, Vec::<i64>::new());
    Ok(())
}

#[test]
fn deletes_old_samples_between_recordings() -> TestResult {
    let history = HistoryDatabase::create()?;
    let first_ms = NOW_MS - DETAILED_RETENTION_MS - DAY_MS;
    let second_ms = first_ms + HOUR_MS;
    history.record_process(first_ms, &["editor"])?;
    history.insert_load(first_ms + 2 * LIVE_MS, 10.0)?;
    history.insert_load(second_ms, 10.0)?;
    history.record_process(second_ms, &["editor"])?;
    history.insert_load(second_ms + 2 * LIVE_MS, 10.0)?;

    history.database.delete_expired(NOW_MS)?;

    assert_eq!(
        history.list_sample_times()?,
        [first_ms + LIVE_MS, second_ms + LIVE_MS]
    );
    Ok(())
}

#[test]
fn keeps_samples_of_a_recording_that_contains_another() -> TestResult {
    let history = HistoryDatabase::create()?;
    let outer_ms = NOW_MS - DETAILED_RETENTION_MS - DAY_MS;
    let outer = history.database.insert_recording(None, outer_ms)?;
    let last_ms = outer_ms + 5 * LIVE_MS;
    history.insert_load(last_ms, 10.0)?;
    history.insert_load(last_ms + LIVE_MS, 10.0)?;
    history
        .database
        .finish_recording(outer.id, last_ms, EndReason::Stopped)?;
    history.record_process(outer_ms + LIVE_MS, &["editor"])?;

    history.database.delete_expired(NOW_MS)?;

    assert_eq!(
        history.list_sample_times()?,
        [outer_ms + 2 * LIVE_MS, last_ms]
    );
    Ok(())
}

#[test]
fn keeps_samples_of_an_active_recording() -> TestResult {
    let history = HistoryDatabase::create()?;
    let started_at_ms = NOW_MS - DETAILED_RETENTION_MS - HOUR_MS;
    history.insert_load(started_at_ms, 10.0)?;
    history.insert_load(started_at_ms + LIVE_MS, 10.0)?;
    history.database.insert_recording(None, started_at_ms)?;

    history.database.delete_expired(NOW_MS)?;

    assert_eq!(history.list_sample_times()?, [started_at_ms + LIVE_MS]);
    Ok(())
}

#[test]
fn keeps_history_processes_when_a_recording_is_deleted() -> TestResult {
    let history = HistoryDatabase::create()?;
    let recording = history.record_process(FIRST_MINUTE_MS, &["editor", "shared"])?;
    history.insert_minute_processes(FIRST_MINUTE_MS, &["render", "shared"])?;

    history.database.delete_recording(recording.id)?;

    let details = history.read_recent_history()?;
    assert_eq!(list_history_names(&details), ["render", "shared"]);
    assert_eq!(details.processes.by_load[0].average_load_percent, 10.0);
    assert_eq!(list_process_names(&history.path)?, ["render", "shared"]);
    Ok(())
}

#[test]
fn keeps_a_name_while_a_recording_uses_it() -> TestResult {
    let history = HistoryDatabase::create()?;
    let recording = history.record_process(FIRST_MINUTE_MS, &["editor", "shared"])?;
    history.insert_minute_processes(FIRST_MINUTE_MS, &["render", "shared"])?;
    let after_retention_ms = NOW_MS + MINUTE_RETENTION_MS;

    history.database.delete_expired(after_retention_ms)?;
    let kept = list_process_names(&history.path)?;
    history.database.delete_recording(recording.id)?;

    assert_eq!(kept, ["editor", "shared"]);
    assert_eq!(list_process_names(&history.path)?, Vec::<String>::new());
    Ok(())
}

#[test]
fn remembers_the_latest_minute_of_a_name() -> TestResult {
    let history = HistoryDatabase::create()?;
    history.insert_minute_processes(SECOND_MINUTE_MS, &["render"])?;
    history.insert_minute_processes(FIRST_MINUTE_MS, &["render"])?;

    history
        .database
        .delete_expired(SECOND_MINUTE_MS + MINUTE_RETENTION_MS)?;

    assert_eq!(list_process_names(&history.path)?, ["render"]);
    Ok(())
}

#[test]
fn averages_minutes_regardless_of_how_often_they_were_sampled() -> TestResult {
    let history = HistoryDatabase::create()?;
    for offset_ms in (0..MINUTE_MS).step_by(BACKGROUND_MS as usize) {
        history.insert_load(FIRST_MINUTE_MS + offset_ms, 10.0)?;
    }
    for offset_ms in (0..MINUTE_MS).step_by(LIVE_MS as usize) {
        history.insert_load(SECOND_MINUTE_MS + offset_ms, 40.0)?;
    }

    history.database.summarize_minutes(NOW_MS)?;

    let summary = history.read_recent_history()?.summary.ok_or("нет итогов")?;
    assert_eq!(summary.average.cpu.load_percent, Some(25.0));
    Ok(())
}

#[test]
fn draws_a_short_range_from_samples_and_a_long_one_from_minutes() -> TestResult {
    let history = HistoryDatabase::create()?;
    history.insert_load(FIRST_MINUTE_MS, 10.0)?;
    history.insert_load(FIRST_MINUTE_MS + BACKGROUND_MS, 30.0)?;
    history.database.summarize_minutes(NOW_MS)?;

    let short = history.read_recent_history()?.chart;
    let long = history.read_history(NOW_MS - DAY_MS, NOW_MS)?.chart;

    assert_eq!(short.samples.len(), 2);
    assert_eq!(short.gap_ms, BACKGROUND_MS * i64::from(GAP_INTERVALS));
    assert_eq!(long.samples.len(), 1);
    assert_eq!(long.samples[0].taken_at_ms, FIRST_MINUTE_MS);
    assert_eq!(long.samples[0].metrics.cpu.load_percent, Some(20.0));
    assert_eq!(long.gap_ms, 2 * MINUTE_MS * i64::from(GAP_INTERVALS));
    Ok(())
}

#[test]
fn draws_an_old_short_range_from_minutes() -> TestResult {
    let history = HistoryDatabase::create()?;
    let old_ms = NOW_MS - DETAILED_RETENTION_MS - HOUR_MS;
    history.insert_load(old_ms, 10.0)?;
    history.insert_load(old_ms + BACKGROUND_MS, 30.0)?;
    history.database.summarize_minutes(NOW_MS)?;

    let chart = history.read_history(old_ms, old_ms + HOUR_MS)?.chart;

    assert_eq!(chart.samples.len(), 1);
    assert_eq!(chart.samples[0].metrics.cpu.load_percent, Some(20.0));
    assert_eq!(chart.gap_ms, MINUTE_MS * i64::from(GAP_INTERVALS));
    Ok(())
}

#[test]
fn tells_how_much_is_measured_and_where_to_move() -> TestResult {
    let history = HistoryDatabase::create()?;
    history.insert_load(FIRST_MINUTE_MS, 10.0)?;
    history.insert_load(SECOND_MINUTE_MS, 10.0)?;
    history.database.summarize_minutes(NOW_MS)?;

    let earliest = history.read_history(FIRST_MINUTE_MS, NOW_MS - MINUTE_MS)?;
    let latest = history.read_history(SECOND_MINUTE_MS, NOW_MS)?;

    assert_eq!(
        earliest.coverage,
        HistoryCoverage {
            measured_ms: 2 * MINUTE_MS,
            has_earlier: false,
            has_later: true,
        }
    );
    assert_eq!(
        latest.coverage,
        HistoryCoverage {
            measured_ms: MINUTE_MS,
            has_earlier: true,
            has_later: false,
        }
    );
    Ok(())
}

#[test]
fn returns_an_empty_history_of_an_empty_database() -> TestResult {
    let history = HistoryDatabase::create()?;

    let details = history.read_history(NOW_MS - HOUR_MS, NOW_MS + HOUR_MS)?;

    let expected_range = HistoryRange {
        from_ms: NOW_MS - HOUR_MS,
        to_ms: NOW_MS,
    };
    assert_eq!(details.range, expected_range);
    assert_eq!(details.coverage.measured_ms, 0);
    assert!(!details.coverage.has_earlier);
    assert!(!details.coverage.has_later);
    assert_eq!(details.summary, None);
    assert_eq!(details.processes.by_load, []);
    assert_eq!(details.processes.by_memory, []);
    assert_eq!(details.chart.samples, []);
    Ok(())
}
