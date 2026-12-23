mod row;
mod schema;
#[cfg(test)]
mod tests;

use std::path::Path;

use rusqlite::{Connection, OpenFlags, params_from_iter};
use thiserror::Error;

use crate::sample::Sample;

// TYPES:

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeRange {
    pub from_ms: i64,
    pub to_ms: i64,
}

#[derive(Debug, Error)]
pub enum StorageError {
    #[error("версия схемы базы — {found}, программе нужна {expected}")]
    SchemaMismatch { found: i64, expected: i64 },
    #[error("ошибка SQLite: {0}")]
    Sqlite(#[from] rusqlite::Error),
}

// STRUCTS:

pub struct Database {
    connection: Connection,
}

impl Database {
    pub fn open_writer(path: &Path) -> Result<Self, StorageError> {
        let mut connection = Connection::open(path)?;
        connection.pragma_update(None, "journal_mode", "WAL")?;
        connection.pragma_update(None, "synchronous", "NORMAL")?;
        schema::apply_migrations(&mut connection)?;
        Ok(Self { connection })
    }

    pub fn open_reader(path: &Path) -> Result<Self, StorageError> {
        let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
        let connection = Connection::open_with_flags(path, flags)?;
        schema::verify_version(&connection)?;
        Ok(Self { connection })
    }

    pub fn insert_sample(&self, sample: &Sample) -> Result<(), StorageError> {
        let mut statement = self.connection.prepare_cached(&build_insert_query())?;
        statement.execute(params_from_iter(row::encode_sample(sample)))?;
        Ok(())
    }

    pub fn list_samples(&self, range: TimeRange) -> Result<Vec<Sample>, StorageError> {
        let mut statement = self.connection.prepare_cached(&build_select_query())?;
        let rows = statement.query_map([range.from_ms, range.to_ms], row::decode_row)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
}

// FUNCTIONS:

fn build_insert_query() -> String {
    let names = row::list_column_names();
    let placeholders = vec!["?"; names.len()].join(", ");
    let columns = names.join(", ");
    format!("INSERT OR IGNORE INTO sample ({columns}) VALUES ({placeholders})")
}

fn build_select_query() -> String {
    let columns = row::list_column_names().join(", ");
    format!("SELECT {columns} FROM sample WHERE taken_at_ms BETWEEN ?1 AND ?2 ORDER BY taken_at_ms")
}
