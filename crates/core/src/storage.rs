mod history;
mod minutes;
mod recording;
mod report;
mod row;
mod schema;
mod settings;
#[cfg(test)]
mod tests;

use std::path::Path;

use rusqlite::{Connection, OpenFlags, params_from_iter};
use thiserror::Error;

use crate::history::DataSource;
use crate::process::ProcessUsage;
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
        connection.pragma_update(None, "foreign_keys", false)?;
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

    pub fn insert_snapshot(
        &self,
        sample: &Sample,
        processes: &[ProcessUsage],
    ) -> Result<(), StorageError> {
        let transaction = self.connection.unchecked_transaction()?;
        self.insert_sample(sample)?;
        for usage in processes {
            self.insert_process_usage(DataSource::Detailed, sample.taken_at_ms, usage)?;
        }
        transaction.commit()?;
        Ok(())
    }

    pub fn list_samples(&self, range: TimeRange) -> Result<Vec<Sample>, StorageError> {
        let mut statement = self.connection.prepare_cached(&build_select_query())?;
        let rows = statement.query_map([range.from_ms, range.to_ms], row::decode_row)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    fn insert_process_usage(
        &self,
        source: DataSource,
        taken_at_ms: i64,
        usage: &ProcessUsage,
    ) -> Result<(), StorageError> {
        let mut name_statement = self
            .connection
            .prepare_cached("INSERT OR IGNORE INTO process (name) VALUES (?1)")?;
        name_statement.execute([&usage.name])?;
        let mut usage_statement = self
            .connection
            .prepare_cached(&build_usage_insert_query(source))?;
        usage_statement.execute((
            taken_at_ms,
            &usage.name,
            row::encode_load(usage.load_percent),
            row::encode_bytes(usage.memory_bytes),
        ))?;
        Ok(())
    }
}

impl DataSource {
    fn process_table(self) -> &'static str {
        match self {
            Self::Detailed => "process_sample",
            Self::Minutes => "process_minute",
        }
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

fn build_usage_insert_query(source: DataSource) -> String {
    let table = source.process_table();
    format!(
        "INSERT OR IGNORE INTO {table} (taken_at_ms, process_id, cpu_load_centipercent, memory_bytes)
         SELECT ?1, id, ?3, ?4 FROM process WHERE name = ?2"
    )
}
