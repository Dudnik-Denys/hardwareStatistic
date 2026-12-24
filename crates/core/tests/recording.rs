mod common;

use hwstat_core::constants::{AUTO_STOP_HOURS_MAX, BACKGROUND_INTERVAL, LIVE_INTERVAL};
use hwstat_core::monitor::MonitorEvent;
use hwstat_core::recording::{EndReason, Recording, RecordingError, RecordingName};
use hwstat_core::settings::{AutoStop, Settings};
use hwstat_core::storage::{Database, TimeRange};

use crate::common::fakes::create_process_reading;
use crate::common::rig::{RecordingRig, RigResult, START_MS};
use crate::common::{create_database_dir, create_sample};

// CONSTANTS:

const LIVE_MS: i64 = LIVE_INTERVAL.as_millis() as i64;
const BACKGROUND_MS: i64 = BACKGROUND_INTERVAL.as_millis() as i64;
const HOUR_MS: i64 = 3_600_000;
const SLEEP_MS: i64 = HOUR_MS;
const SHORT_TERM_HOURS: u32 = 1;
const BEYOND_DEFAULT_TERM_MS: i64 = 13 * HOUR_MS;
const WHOLE_RANGE: TimeRange = TimeRange {
    from_ms: 0,
    to_ms: i64::MAX,
};

// FUNCTIONS:

fn create_settings(is_enabled: bool, hours: u32) -> Settings {
    Settings {
        auto_stop: AutoStop { is_enabled, hours },
    }
}

fn find_recording(path: &std::path::Path, recording_id: i64) -> RigResult<Recording> {
    let found = Database::open_reader(path)?.find_recording(recording_id)?;
    Ok(found.ok_or("запись не найдена")?)
}

fn list_sample_times(path: &std::path::Path) -> RigResult<Vec<i64>> {
    let samples = Database::open_reader(path)?.list_samples(WHOLE_RANGE)?;
    Ok(samples.iter().map(|sample| sample.taken_at_ms).collect())
}

fn assert_ended(recording: &Recording, ended_at_ms: i64, reason: EndReason) {
    assert_eq!(recording.ended_at_ms, Some(ended_at_ms));
    assert_eq!(recording.end_reason, Some(reason));
}

#[test]
fn starts_and_stops_a_recording() -> RigResult {
    let (_directory, path) = create_database_dir()?;
    let rig = RecordingRig::start(&path)?;
    let name = RecordingName::parse("Рендер видео")?;

    let started = rig.client.start_recording(name)?;
    assert_eq!(rig.client.active_recording(), Some(started.clone()));
    assert_eq!(rig.wait_for_recording_change()?, Some(started.clone()));

    rig.tick_after(LIVE_MS)?;
    let stopped_at_ms = rig.clock.advance(LIVE_MS);
    let stopped = rig.client.stop_recording()?;

    assert_eq!(started.name.as_deref(), Some("Рендер видео"));
    assert_eq!(started.started_at_ms, START_MS);
    assert_ended(&stopped, stopped_at_ms, EndReason::Stopped);
    assert_eq!(rig.client.active_recording(), None);
    assert_eq!(rig.wait_for_recording_change()?, None);
    assert_eq!(find_recording(&path, started.id)?, stopped);
    Ok(())
}

#[test]
fn keeps_the_reading_taken_at_start_out_of_the_database() -> RigResult {
    let (_directory, path) = create_database_dir()?;
    let rig = RecordingRig::start(&path)?;
    let started_at_ms = rig.clock.advance(BACKGROUND_MS);

    let started = rig.client.start_recording(None)?;
    let sampled_at_ms = rig.tick_after(LIVE_MS)?;

    assert_eq!(started.started_at_ms, started_at_ms);
    assert_eq!(list_sample_times(&path)?, [START_MS, sampled_at_ms]);
    Ok(())
}

#[test]
fn rejects_a_second_start_and_a_stop_without_recording() -> RigResult {
    let (_directory, path) = create_database_dir()?;
    let rig = RecordingRig::start(&path)?;
    assert_eq!(rig.client.stop_recording(), Err(RecordingError::NotActive));

    rig.client.start_recording(None)?;

    assert_eq!(
        rig.client.start_recording(None),
        Err(RecordingError::AlreadyActive)
    );
    Ok(())
}

#[test]
fn reads_processes_within_a_minute_only_while_recording() -> RigResult {
    let (_directory, path) = create_database_dir()?;
    let rig = RecordingRig::start(&path)?;
    let first_count = rig.processes.read_count();
    rig.tick_after(BACKGROUND_MS)?;
    assert_eq!(first_count, 1);
    assert_eq!(rig.processes.read_count(), first_count);

    rig.client.start_recording(None)?;
    rig.tick_after(LIVE_MS)?;
    rig.client.stop_recording()?;
    let recorded_count = rig.processes.read_count();
    rig.tick_after(BACKGROUND_MS)?;

    assert!(recorded_count >= first_count + 2);
    assert_eq!(rig.processes.read_count(), recorded_count);
    Ok(())
}

#[test]
fn records_process_load_since_the_start() -> RigResult {
    let (_directory, path) = create_database_dir()?;
    let rig = RecordingRig::start(&path)?;
    rig.processes
        .replace_readings(vec![create_process_reading("render", 7_000)]);
    let started = rig.client.start_recording(None)?;

    rig.processes
        .replace_readings(vec![create_process_reading("render", 7_500)]);
    rig.tick_after(LIVE_MS)?;

    let reader = Database::open_reader(&path)?;
    let report = reader
        .recording_report(started.id, rig.clock.current_ms())?
        .ok_or("нет отчёта")?;
    assert_eq!(report.processes.by_load[0].name, "render");
    assert_eq!(report.processes.by_load[0].peak_load_percent, 50.0);
    Ok(())
}

#[test]
fn keeps_metrics_when_processes_cannot_be_read() -> RigResult {
    let (_directory, path) = create_database_dir()?;
    let rig = RecordingRig::start(&path)?;
    rig.processes.fail_reading();

    rig.client.start_recording(None)?;
    let sampled_at_ms = rig.tick_after(LIVE_MS)?;

    let events = rig.take_events();
    let has_failure = events
        .iter()
        .any(|event| matches!(event, MonitorEvent::ProcessesFailed(_)));
    assert!(has_failure);
    assert_eq!(list_sample_times(&path)?, [START_MS, sampled_at_ms]);
    Ok(())
}

#[test]
fn starts_even_when_the_sensor_fails() -> RigResult {
    let (_directory, path) = create_database_dir()?;
    let rig = RecordingRig::start(&path)?;
    rig.is_metrics_failing
        .store(true, std::sync::atomic::Ordering::SeqCst);

    let started = rig.client.start_recording(None)?;

    assert_eq!(rig.client.active_recording(), Some(started));
    Ok(())
}

#[test]
fn does_not_start_when_the_database_fails() -> RigResult {
    let (_directory, path) = create_database_dir()?;
    let _writer = Database::open_writer(&path)?;
    let rig = RecordingRig::start_with_database(Database::open_reader(&path)?)?;

    let started = rig.client.start_recording(None);

    assert!(matches!(started, Err(RecordingError::Storage(_))));
    assert_eq!(rig.client.active_recording(), None);
    Ok(())
}

#[test]
fn stops_when_the_term_is_reached() -> RigResult {
    let (_directory, path) = create_database_dir()?;
    let rig = RecordingRig::start(&path)?;
    rig.client
        .save_settings(create_settings(true, SHORT_TERM_HOURS))?;
    let started = rig.client.start_recording(None)?;
    rig.tick_after(HOUR_MS - 2 * LIVE_MS)?;
    let last_sampled_at_ms = rig.tick_after(LIVE_MS)?;
    assert!(rig.client.active_recording().is_some());

    rig.tick_after(LIVE_MS)?;

    assert_eq!(rig.client.active_recording(), None);
    let finished = find_recording(&path, started.id)?;
    assert_ended(&finished, last_sampled_at_ms, EndReason::TimeLimit);
    Ok(())
}

#[test]
fn ends_at_the_last_sample_when_the_term_passed_during_sleep() -> RigResult {
    let (_directory, path) = create_database_dir()?;
    let rig = RecordingRig::start(&path)?;
    let started = rig.client.start_recording(None)?;
    let last_sampled_at_ms = rig.tick_after(LIVE_MS)?;

    rig.tick_after(BEYOND_DEFAULT_TERM_MS)?;

    let finished = find_recording(&path, started.id)?;
    assert_ended(&finished, last_sampled_at_ms, EndReason::TimeLimit);
    Ok(())
}

#[test]
fn does_not_stop_by_itself_when_auto_stop_is_disabled() -> RigResult {
    let (_directory, path) = create_database_dir()?;
    let rig = RecordingRig::start(&path)?;
    rig.client
        .save_settings(create_settings(false, SHORT_TERM_HOURS))?;
    let started = rig.client.start_recording(None)?;

    rig.tick_after(BEYOND_DEFAULT_TERM_MS)?;
    rig.tick_after(LIVE_MS)?;

    assert_eq!(rig.client.active_recording(), Some(started));
    Ok(())
}

#[test]
fn closes_the_recording_when_the_term_is_shortened() -> RigResult {
    let (_directory, path) = create_database_dir()?;
    let rig = RecordingRig::start(&path)?;
    let started = rig.client.start_recording(None)?;
    let last_sampled_at_ms = rig.tick_after(LIVE_MS)?;
    rig.tick_after(2 * HOUR_MS)?;
    assert!(rig.client.active_recording().is_some());

    rig.client
        .save_settings(create_settings(true, SHORT_TERM_HOURS))?;

    assert_eq!(rig.client.active_recording(), None);
    let finished = find_recording(&path, started.id)?;
    assert_ended(&finished, last_sampled_at_ms, EndReason::TimeLimit);
    Ok(())
}

#[test]
fn rejects_settings_out_of_bounds() -> RigResult {
    let (_directory, path) = create_database_dir()?;
    let rig = RecordingRig::start(&path)?;

    let saved = rig
        .client
        .save_settings(create_settings(true, AUTO_STOP_HOURS_MAX + 1));

    assert_eq!(saved, Err(RecordingError::InvalidSettings));
    assert_eq!(
        Database::open_reader(&path)?.read_settings()?,
        Settings::default()
    );
    Ok(())
}

#[test]
fn leaves_sleep_out_of_samples_and_process_load() -> RigResult {
    let (_directory, path) = create_database_dir()?;
    let rig = RecordingRig::start(&path)?;
    let started = rig.client.start_recording(None)?;
    rig.tick_after(LIVE_MS)?;
    rig.processes
        .replace_readings(vec![create_process_reading("render", 10_000)]);
    rig.tick_after(SLEEP_MS)?;
    rig.processes
        .replace_readings(vec![create_process_reading("render", 10_500)]);
    rig.tick_after(LIVE_MS)?;
    rig.client.stop_recording()?;

    let reader = Database::open_reader(&path)?;
    let report = reader
        .recording_report(started.id, rig.clock.current_ms())?
        .ok_or("нет отчёта")?;
    assert_eq!(report.missed_ms, SLEEP_MS + LIVE_MS);
    assert_eq!(report.processes.by_load[0].peak_load_percent, 50.0);
    Ok(())
}

#[test]
fn finishes_the_recording_on_shutdown() -> RigResult {
    let (_directory, path) = create_database_dir()?;
    let rig = RecordingRig::start(&path)?;
    let started = rig.client.start_recording(None)?;
    let quit_at_ms = rig.clock.advance(LIVE_MS);

    rig.monitor.shutdown();
    rig.monitor.shutdown();

    let finished = find_recording(&path, started.id)?;
    assert_ended(&finished, quit_at_ms, EndReason::AppQuit);
    assert_eq!(rig.client.stop_recording(), Err(RecordingError::NoReply));
    Ok(())
}

#[test]
fn closes_an_unfinished_recording_at_its_last_sample() -> RigResult {
    let (_directory, path) = create_database_dir()?;
    let writer = Database::open_writer(&path)?;
    let unfinished = writer.insert_recording(None, START_MS - HOUR_MS)?;
    writer.insert_sample(&create_sample(START_MS - SLEEP_MS / 2))?;
    drop(writer);

    let rig = RecordingRig::start(&path)?;

    assert_eq!(rig.wait_for_recording_change()?, None);
    let closed = find_recording(&path, unfinished.id)?;
    assert_ended(&closed, START_MS - SLEEP_MS / 2, EndReason::Interrupted);
    Ok(())
}

#[test]
fn closes_an_unfinished_recording_without_samples_at_its_start() -> RigResult {
    let (_directory, path) = create_database_dir()?;
    let unfinished = Database::open_writer(&path)?.insert_recording(None, START_MS - HOUR_MS)?;

    let _rig = RecordingRig::start(&path)?;

    let closed = find_recording(&path, unfinished.id)?;
    assert_ended(&closed, START_MS - HOUR_MS, EndReason::Interrupted);
    Ok(())
}

#[test]
fn renames_active_and_finished_recordings() -> RigResult {
    let (_directory, path) = create_database_dir()?;
    let rig = RecordingRig::start(&path)?;
    let started = rig.client.start_recording(None)?;
    rig.wait_for_recording_change()?;

    let name = RecordingName::parse("Сборка")?;
    let renamed = rig.client.rename_recording(started.id, name)?;
    assert_eq!(rig.wait_for_recording_change()?, Some(renamed.clone()));
    assert_eq!(rig.client.active_recording(), Some(renamed));

    rig.client.stop_recording()?;
    let cleared = rig.client.rename_recording(started.id, None)?;
    assert_eq!(cleared.name, None);
    assert_eq!(
        rig.client.rename_recording(started.id + 1, None),
        Err(RecordingError::NotFound)
    );
    Ok(())
}

#[test]
fn deletes_only_finished_recordings() -> RigResult {
    let (_directory, path) = create_database_dir()?;
    let rig = RecordingRig::start(&path)?;
    let started = rig.client.start_recording(None)?;
    assert_eq!(
        rig.client.delete_recording(started.id),
        Err(RecordingError::AlreadyActive)
    );

    rig.client.stop_recording()?;
    rig.client.delete_recording(started.id)?;

    assert_eq!(Database::open_reader(&path)?.list_recordings()?, []);
    assert_eq!(
        rig.client.delete_recording(started.id),
        Err(RecordingError::NotFound)
    );
    Ok(())
}
