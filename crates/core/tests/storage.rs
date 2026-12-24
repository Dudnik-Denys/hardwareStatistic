mod common;

use std::error::Error;
use std::path::Path;

use hwstat_core::history::HistoryRange;
use hwstat_core::recording::{EndReason, RecordingName};
use hwstat_core::settings::{AutoStop, Settings};
use hwstat_core::storage::{Database, StorageError, TimeRange};
use rusqlite::Connection;

use crate::common::{create_database_dir, create_sample};

// CONSTANTS:

const FIRST_MS: i64 = 1_800_000_000_000;
const SECOND_MS: i64 = FIRST_MS + 1000;
const THIRD_MS: i64 = FIRST_MS + 2000;
const FOURTH_MS: i64 = FIRST_MS + 3000;
const MINUTE_MS: i64 = 60_000;
const SCHEMA_VERSION: i64 = 3;
const FIRST_VERSION: i64 = 1;
const SECOND_VERSION: i64 = 2;
const NEWER_VERSION: i64 = 99;
const STORED_LOAD: i64 = 4250;
const RESTORED_LOAD: f32 = 42.5;
const AUTO_STOP_HOURS: u32 = 3;
const WHOLE_RANGE: TimeRange = TimeRange {
    from_ms: 0,
    to_ms: i64::MAX,
};

// FUNCTIONS:

fn create_second_schema(path: &Path) -> Result<(), Box<dyn Error>> {
    // Прямое создание БД: схему прежней версии через публичный API не получить.
    let old = Connection::open(path)?;
    old.execute_batch(include_str!("../migrations/001_create_sample.sql"))?;
    old.execute_batch(include_str!("../migrations/002_create_recording.sql"))?;
    old.pragma_update(None, "user_version", SECOND_VERSION)?;
    old.execute(
        "INSERT INTO sample (taken_at_ms, cpu_load_centipercent) VALUES (?1, ?2)",
        [SECOND_MS, STORED_LOAD],
    )?;
    old.execute(
        "INSERT INTO recording (started_at_ms, ended_at_ms, end_reason)
         VALUES (?1, ?2, 'stopped')",
        [FIRST_MS, SECOND_MS],
    )?;
    old.execute("INSERT INTO process (id, name) VALUES (1, 'editor')", [])?;
    old.execute(
        "INSERT INTO process_sample VALUES (?1, 1, ?2, 1024)",
        [SECOND_MS, STORED_LOAD],
    )?;
    Ok(())
}

#[test]
fn creates_schema_on_first_open() -> Result<(), Box<dyn Error>> {
    let (_directory, path) = create_database_dir()?;

    let _writer = Database::open_writer(&path)?;

    let reader = Database::open_reader(&path)?;
    assert_eq!(reader.list_samples(WHOLE_RANGE)?, []);
    Ok(())
}

#[test]
fn keeps_samples_after_reopening() -> Result<(), Box<dyn Error>> {
    let (_directory, path) = create_database_dir()?;
    Database::open_writer(&path)?.insert_sample(&create_sample(FIRST_MS))?;

    let reopened = Database::open_writer(&path)?;

    assert_eq!(
        reopened.list_samples(WHOLE_RANGE)?,
        [create_sample(FIRST_MS)]
    );
    Ok(())
}

#[test]
fn includes_both_range_bounds_in_time_order() -> Result<(), Box<dyn Error>> {
    let (_directory, path) = create_database_dir()?;
    let writer = Database::open_writer(&path)?;
    for taken_at_ms in [FOURTH_MS, SECOND_MS, THIRD_MS, FIRST_MS] {
        writer.insert_sample(&create_sample(taken_at_ms))?;
    }

    let samples = writer.list_samples(TimeRange {
        from_ms: SECOND_MS,
        to_ms: THIRD_MS,
    })?;

    assert_eq!(samples, [create_sample(SECOND_MS), create_sample(THIRD_MS)]);
    Ok(())
}

#[test]
fn keeps_the_first_sample_of_a_repeated_time() -> Result<(), Box<dyn Error>> {
    let (_directory, path) = create_database_dir()?;
    let writer = Database::open_writer(&path)?;
    let mut repeated = create_sample(FIRST_MS);
    repeated.metrics.cpu.load_percent = None;

    writer.insert_sample(&create_sample(FIRST_MS))?;
    writer.insert_sample(&repeated)?;

    assert_eq!(writer.list_samples(WHOLE_RANGE)?, [create_sample(FIRST_MS)]);
    Ok(())
}

#[test]
fn rejects_database_newer_than_the_program() -> Result<(), Box<dyn Error>> {
    let (_directory, path) = create_database_dir()?;
    drop(Database::open_writer(&path)?);
    // Прямая правка БД: версию новее программы через публичный API не получить.
    Connection::open(&path)?.pragma_update(None, "user_version", NEWER_VERSION)?;

    for opened in [Database::open_writer(&path), Database::open_reader(&path)] {
        assert!(matches!(
            opened,
            Err(StorageError::SchemaMismatch {
                found: NEWER_VERSION,
                expected: SCHEMA_VERSION,
            })
        ));
    }
    Ok(())
}

#[test]
fn does_not_read_database_without_schema() -> Result<(), Box<dyn Error>> {
    let (_directory, path) = create_database_dir()?;
    // Прямое создание БД: файл без схемы через публичный API не получить.
    drop(Connection::open(&path)?);

    let opened = Database::open_reader(&path);

    assert!(matches!(
        opened,
        Err(StorageError::SchemaMismatch {
            found: 0,
            expected: SCHEMA_VERSION,
        })
    ));
    Ok(())
}

#[test]
fn reads_committed_samples_while_a_write_is_open() -> Result<(), Box<dyn Error>> {
    let (_directory, path) = create_database_dir()?;
    let writer = Database::open_writer(&path)?;
    writer.insert_sample(&create_sample(FIRST_MS))?;
    // Прямая запись: незавершённую транзакцию через публичный API не открыть.
    let other_writer = Connection::open(&path)?;
    other_writer.execute_batch("BEGIN IMMEDIATE")?;
    other_writer.execute("INSERT INTO sample (taken_at_ms) VALUES (?1)", [SECOND_MS])?;
    let reader = Database::open_reader(&path)?;

    assert_eq!(reader.list_samples(WHOLE_RANGE)?, [create_sample(FIRST_MS)]);

    other_writer.execute_batch("COMMIT")?;
    assert_eq!(reader.list_samples(WHOLE_RANGE)?.len(), 2);
    Ok(())
}

#[test]
fn upgrades_the_first_schema_without_losing_samples() -> Result<(), Box<dyn Error>> {
    let (_directory, path) = create_database_dir()?;
    // Прямое создание БД: схему прежней версии через публичный API не получить.
    let old = Connection::open(&path)?;
    old.execute_batch(include_str!("../migrations/001_create_sample.sql"))?;
    old.pragma_update(None, "user_version", FIRST_VERSION)?;
    old.execute(
        "INSERT INTO sample (taken_at_ms, cpu_load_centipercent) VALUES (?1, ?2)",
        [FIRST_MS, STORED_LOAD],
    )?;
    drop(old);

    let upgraded = Database::open_writer(&path)?;

    let samples = upgraded.list_samples(WHOLE_RANGE)?;
    assert_eq!(samples.len(), 1);
    assert_eq!(samples[0].metrics.cpu.load_percent, Some(RESTORED_LOAD));
    assert_eq!(upgraded.list_recordings()?, []);
    assert!(Database::open_reader(&path).is_ok());
    Ok(())
}

#[test]
fn upgrades_the_second_schema_without_losing_data() -> Result<(), Box<dyn Error>> {
    let (_directory, path) = create_database_dir()?;
    create_second_schema(&path)?;

    let upgraded = Database::open_writer(&path)?;
    upgraded.summarize_minutes(FIRST_MS + MINUTE_MS)?;

    let recording = upgraded.find_latest_recording()?.ok_or("нет записи")?;
    let report = upgraded
        .recording_report(recording.id, SECOND_MS)?
        .ok_or("нет отчёта")?;
    assert_eq!(report.processes.by_load[0].name, "editor");
    let range = HistoryRange {
        from_ms: FIRST_MS,
        to_ms: FIRST_MS + MINUTE_MS,
    };
    let history = upgraded.history_details(range, FIRST_MS + MINUTE_MS)?;
    let summary = history.summary.ok_or("нет итогов")?;
    assert_eq!(summary.average.cpu.load_percent, Some(RESTORED_LOAD));
    assert_eq!(upgraded.list_samples(WHOLE_RANGE)?.len(), 1);
    Ok(())
}

#[test]
fn reads_default_settings_until_they_are_saved() -> Result<(), Box<dyn Error>> {
    let (_directory, path) = create_database_dir()?;
    let writer = Database::open_writer(&path)?;
    assert_eq!(writer.read_settings()?, Settings::default());
    let changed = Settings {
        auto_stop: AutoStop {
            is_enabled: false,
            hours: AUTO_STOP_HOURS,
        },
    };

    writer.save_settings(&Settings::default())?;
    writer.save_settings(&changed)?;

    assert_eq!(Database::open_reader(&path)?.read_settings()?, changed);
    Ok(())
}

#[test]
fn lists_recordings_newest_first() -> Result<(), Box<dyn Error>> {
    let (_directory, path) = create_database_dir()?;
    let writer = Database::open_writer(&path)?;
    let name = RecordingName::parse("Рендер видео")?;
    let first = writer.insert_recording(name.as_ref(), FIRST_MS)?;
    let first = writer.finish_recording(first.id, SECOND_MS, EndReason::Stopped)?;
    let second = writer.insert_recording(None, THIRD_MS)?;

    assert_eq!(writer.list_recordings()?, [second.clone(), first.clone()]);
    assert_eq!(writer.find_latest_recording()?, Some(second));
    assert_eq!(writer.find_recording(first.id)?, Some(first));
    Ok(())
}

#[test]
fn never_ends_a_recording_before_its_start() -> Result<(), Box<dyn Error>> {
    let (_directory, path) = create_database_dir()?;
    let writer = Database::open_writer(&path)?;
    let started = writer.insert_recording(None, SECOND_MS)?;

    let finished = writer.finish_recording(started.id, FIRST_MS, EndReason::Stopped)?;

    assert_eq!(finished.ended_at_ms, Some(SECOND_MS));
    Ok(())
}

#[test]
fn keeps_only_one_recording_active() -> Result<(), Box<dyn Error>> {
    let (_directory, path) = create_database_dir()?;
    let writer = Database::open_writer(&path)?;
    writer.insert_recording(None, FIRST_MS)?;

    let second = writer.insert_recording(None, SECOND_MS);

    assert!(matches!(second, Err(StorageError::Sqlite(_))));
    Ok(())
}
