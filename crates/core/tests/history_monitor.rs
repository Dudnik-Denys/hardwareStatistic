mod common;

use std::path::Path;

use hwstat_core::constants::{BACKGROUND_INTERVAL, DETAILED_RETENTION, LIVE_INTERVAL};
use hwstat_core::history::HistoryRange;
use hwstat_core::monitor::MonitorEvent;
use hwstat_core::storage::{Database, TimeRange};
use rusqlite::Connection;

use crate::common::fakes::create_process_reading;
use crate::common::rig::{RecordingRig, RigResult, START_MS};
use crate::common::{create_database_dir, create_load_sample};

// CONSTANTS:

const BACKGROUND_MS: i64 = BACKGROUND_INTERVAL.as_millis() as i64;
const LIVE_MS: i64 = LIVE_INTERVAL.as_millis() as i64;
const MINUTE_MS: i64 = 60_000;
const HOUR_MS: i64 = 60 * MINUTE_MS;
const BEFORE_NEXT_MINUTE_MS: i64 = MINUTE_MS - 3 * LIVE_MS;
const OLD_MS: i64 = START_MS - DETAILED_RETENTION.as_millis() as i64 - HOUR_MS;
const WHOLE_RANGE: TimeRange = TimeRange {
    from_ms: 0,
    to_ms: i64::MAX,
};

// FUNCTIONS:

fn list_minute_processes(path: &Path) -> RigResult<Vec<(i64, String, i64)>> {
    let connection = Connection::open(path)?;
    let mut statement = connection.prepare(
        "SELECT taken_at_ms - ?1, name, cpu_load_centipercent
         FROM process_minute JOIN process ON process.id = process_id
         ORDER BY taken_at_ms, name",
    )?;
    let rows = statement.query_map([START_MS], |row| {
        Ok((row.get(0)?, row.get(1)?, row.get(2)?))
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

fn has_old_sample(path: &Path) -> RigResult<bool> {
    let samples = Database::open_reader(path)?.list_samples(WHOLE_RANGE)?;
    Ok(samples.iter().any(|sample| sample.taken_at_ms == OLD_MS))
}

fn insert_old_sample(path: &Path) -> RigResult {
    Database::open_writer(path)?.insert_sample(&create_load_sample(OLD_MS, 10.0))?;
    Ok(())
}

#[test]
fn reads_processes_once_a_minute_in_background() -> RigResult {
    let (_directory, path) = create_database_dir()?;
    let rig = RecordingRig::start(&path)?;

    for _ in 1..MINUTE_MS / BACKGROUND_MS {
        rig.tick_after(BACKGROUND_MS)?;
    }
    let within_minute_count = rig.processes.read_count();
    rig.tick_after(BACKGROUND_MS)?;

    assert_eq!(within_minute_count, 1);
    assert_eq!(rig.processes.read_count(), 2);
    Ok(())
}

#[test]
fn shares_one_snapshot_between_the_recording_and_the_history() -> RigResult {
    let (_directory, path) = create_database_dir()?;
    let rig = RecordingRig::start(&path)?;
    rig.processes
        .replace_readings(vec![create_process_reading("render", 6_000)]);
    rig.clock.advance(BEFORE_NEXT_MINUTE_MS);
    let started = rig.client.start_recording(None)?;
    let count_before = rig.processes.read_count();

    rig.processes
        .replace_readings(vec![create_process_reading("render", 7_500)]);
    rig.tick_after(MINUTE_MS - BEFORE_NEXT_MINUTE_MS)?;

    assert_eq!(rig.processes.read_count(), count_before + 1);
    let report = Database::open_reader(&path)?
        .recording_report(started.id, rig.clock.current_ms())?
        .ok_or("нет отчёта")?;
    assert_eq!(report.processes.by_load[0].peak_load_percent, 50.0);
    assert_eq!(
        list_minute_processes(&path)?,
        [(0, "render".to_owned(), 1250)]
    );
    Ok(())
}

#[test]
fn stores_processes_from_the_second_snapshot_on() -> RigResult {
    let (_directory, path) = create_database_dir()?;
    let rig = RecordingRig::start(&path)?;
    rig.processes
        .replace_readings(vec![create_process_reading("render", 6_000)]);
    assert_eq!(list_minute_processes(&path)?, []);

    rig.tick_through(MINUTE_MS)?;

    assert_eq!(
        list_minute_processes(&path)?,
        [(0, "render".to_owned(), 1000)]
    );
    Ok(())
}

#[test]
fn takes_the_first_snapshot_after_sleep_as_the_baseline() -> RigResult {
    let (_directory, path) = create_database_dir()?;
    let rig = RecordingRig::start(&path)?;
    rig.tick_after(MINUTE_MS)?;
    rig.tick_after(BACKGROUND_MS)?;
    assert_eq!(list_minute_processes(&path)?, []);

    rig.processes
        .replace_readings(vec![create_process_reading("render", 5_700)]);
    rig.tick_through(MINUTE_MS)?;

    assert_eq!(
        list_minute_processes(&path)?,
        [(MINUTE_MS, "render".to_owned(), 1000)]
    );
    Ok(())
}

#[test]
fn keeps_the_sample_and_the_minute_when_processes_fail() -> RigResult {
    let (_directory, path) = create_database_dir()?;
    let rig = RecordingRig::start(&path)?;
    rig.processes.fail_reading();

    rig.tick_through(MINUTE_MS)?;

    let events = rig.take_events();
    let failure_count = events
        .iter()
        .filter(|event| matches!(event, MonitorEvent::ProcessesFailed(_)))
        .count();
    assert_eq!(failure_count, 1);
    let range = HistoryRange {
        from_ms: START_MS,
        to_ms: START_MS + MINUTE_MS,
    };
    let reader = Database::open_reader(&path)?;
    let details = reader.history_details(range, rig.clock.current_ms())?;
    assert!(details.summary.is_some());
    assert_eq!(details.coverage.measured_ms, MINUTE_MS);
    assert_eq!(list_minute_processes(&path)?, []);
    Ok(())
}

#[test]
fn starts_the_baseline_over_when_the_clock_goes_back() -> RigResult {
    let (_directory, path) = create_database_dir()?;
    let rig = RecordingRig::start(&path)?;
    let _viewer = rig.monitor.watch_live();
    rig.processes
        .replace_readings(vec![create_process_reading("render", 1_000)]);

    rig.tick_after(-LIVE_MS)?;
    assert_eq!(list_minute_processes(&path)?, []);

    rig.processes
        .replace_readings(vec![create_process_reading("render", 1_500)]);
    rig.tick_after(LIVE_MS)?;

    assert_eq!(
        list_minute_processes(&path)?,
        [(-MINUTE_MS, "render".to_owned(), 5000)]
    );
    Ok(())
}

#[test]
fn removes_old_samples_at_start_and_then_once_an_hour() -> RigResult {
    let (_directory, path) = create_database_dir()?;
    insert_old_sample(&path)?;
    let rig = RecordingRig::start(&path)?;
    assert!(!has_old_sample(&path)?);

    insert_old_sample(&path)?;
    rig.tick_through(MINUTE_MS)?;
    assert!(has_old_sample(&path)?);

    rig.tick_after(HOUR_MS)?;
    rig.tick_after(BACKGROUND_MS)?;
    assert!(!has_old_sample(&path)?);
    Ok(())
}
