mod common;

use std::error::Error;

use hwstat_core::storage::{Database, StorageError, TimeRange};
use rusqlite::Connection;

use crate::common::{create_database_dir, create_sample};

// CONSTANTS:

const FIRST_MS: i64 = 1_800_000_000_000;
const SECOND_MS: i64 = FIRST_MS + 1000;
const THIRD_MS: i64 = FIRST_MS + 2000;
const FOURTH_MS: i64 = FIRST_MS + 3000;
const SCHEMA_VERSION: i64 = 1;
const NEWER_VERSION: i64 = 99;
const WHOLE_RANGE: TimeRange = TimeRange {
    from_ms: 0,
    to_ms: i64::MAX,
};

// FUNCTIONS:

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
