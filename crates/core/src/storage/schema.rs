use rusqlite::Connection;

use super::StorageError;

// CONSTANTS:

const MIGRATIONS: [&str; 3] = [
    include_str!("../../migrations/001_create_sample.sql"),
    include_str!("../../migrations/002_create_recording.sql"),
    include_str!("../../migrations/003_create_history.sql"),
];
const SCHEMA_VERSION: i64 = MIGRATIONS.len() as i64;

// FUNCTIONS:

pub(super) fn apply_migrations(connection: &mut Connection) -> Result<(), StorageError> {
    let found = read_version(connection)?;
    if !(0..=SCHEMA_VERSION).contains(&found) {
        return Err(describe_mismatch(found));
    }

    let pending = (1_i64..)
        .zip(MIGRATIONS)
        .filter(|(version, _)| *version > found);
    for (version, migration) in pending {
        apply_migration(connection, version, migration)?;
    }
    Ok(())
}

pub(super) fn verify_version(connection: &Connection) -> Result<(), StorageError> {
    let found = read_version(connection)?;
    if found != SCHEMA_VERSION {
        return Err(describe_mismatch(found));
    }
    Ok(())
}

fn read_version(connection: &Connection) -> rusqlite::Result<i64> {
    connection.pragma_query_value(None, "user_version", |row| row.get(0))
}

fn describe_mismatch(found: i64) -> StorageError {
    StorageError::SchemaMismatch {
        found,
        expected: SCHEMA_VERSION,
    }
}

fn apply_migration(
    connection: &mut Connection,
    version: i64,
    migration: &str,
) -> rusqlite::Result<()> {
    let transaction = connection.transaction()?;
    transaction.execute_batch(migration)?;
    transaction.pragma_update(None, "user_version", version)?;
    transaction.commit()
}
