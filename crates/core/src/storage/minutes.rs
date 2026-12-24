use crate::constants::{DETAILED_RETENTION, MINUTE_RETENTION};
use crate::history::{self, DataSource};
use crate::process::ProcessUsage;

use super::report::Aggregate;
use super::{Database, StorageError, row};

// CONSTANTS:

const DETAILED_RETENTION_MS: i64 = DETAILED_RETENTION.as_millis() as i64;
const MINUTE_RETENTION_MS: i64 = MINUTE_RETENTION.as_millis() as i64;

const FIND_UNSUMMARIZED_START: &str = "
    SELECT COALESCE(
        (SELECT MAX(taken_at_ms) + ?3 FROM sample_minute WHERE kind = ?2 AND taken_at_ms < ?1),
        (SELECT MIN(taken_at_ms) FROM sample),
        ?1
    )";

const MARK_MINUTE_PROCESS: &str = "UPDATE process
    SET last_minute_ms = MAX(COALESCE(last_minute_ms, ?1), ?1) WHERE name = ?2";

const LIST_RECORDED_SPANS: &str = "
    SELECT started_at_ms, COALESCE(ended_at_ms, ?2) FROM recording
    WHERE started_at_ms < ?1 ORDER BY started_at_ms";

// STRUCTS:

impl Database {
    pub fn summarize_minutes(&self, now_ms: i64) -> Result<(), StorageError> {
        let until_ms = history::find_minute_start(now_ms);
        let transaction = self.connection.unchecked_transaction()?;
        let from_ms = self.find_unsummarized_start(until_ms)?;

        for aggregate in Aggregate::ALL {
            let query = build_minute_query(aggregate);
            self.connection.execute(&query, [from_ms, until_ms])?;
        }
        transaction.commit()?;
        Ok(())
    }

    pub fn insert_minute_processes(
        &self,
        minute_ms: i64,
        processes: &[ProcessUsage],
    ) -> Result<(), StorageError> {
        let transaction = self.connection.unchecked_transaction()?;

        for usage in processes {
            self.insert_process_usage(DataSource::Minutes, minute_ms, usage)?;
            self.mark_minute_process(minute_ms, &usage.name)?;
        }
        transaction.commit()?;
        Ok(())
    }

    pub fn delete_expired(&self, now_ms: i64) -> Result<(), StorageError> {
        let transaction = self.connection.unchecked_transaction()?;
        self.delete_expired_samples(now_ms.saturating_sub(DETAILED_RETENTION_MS))?;
        self.delete_expired_minutes(now_ms.saturating_sub(MINUTE_RETENTION_MS))?;
        transaction.commit()?;
        Ok(())
    }

    fn find_unsummarized_start(&self, until_ms: i64) -> Result<i64, StorageError> {
        let kind = Aggregate::Average.minute_kind();
        let from_ms = self.connection.query_row(
            FIND_UNSUMMARIZED_START,
            [until_ms, kind, history::MINUTE_MS],
            |row| row.get(0),
        )?;
        Ok(from_ms)
    }

    fn mark_minute_process(&self, minute_ms: i64, name: &str) -> Result<(), StorageError> {
        let mut statement = self.connection.prepare_cached(MARK_MINUTE_PROCESS)?;
        statement.execute((minute_ms, name))?;
        Ok(())
    }

    fn delete_expired_samples(&self, before_ms: i64) -> Result<(), StorageError> {
        let mut kept_until_ms = i64::MIN;
        for (started_at_ms, ended_at_ms) in self.list_recorded_spans(before_ms)? {
            self.delete_samples_between(kept_until_ms, started_at_ms)?;
            kept_until_ms = kept_until_ms.max(ended_at_ms);
        }
        self.delete_samples_between(kept_until_ms, before_ms.saturating_sub(1))
    }

    fn list_recorded_spans(&self, before_ms: i64) -> Result<Vec<(i64, i64)>, StorageError> {
        let mut statement = self.connection.prepare(LIST_RECORDED_SPANS)?;
        let spans =
            statement.query_map([before_ms, i64::MAX], |row| Ok((row.get(0)?, row.get(1)?)))?;
        Ok(spans.collect::<rusqlite::Result<_>>()?)
    }

    fn delete_samples_between(&self, after_ms: i64, last_ms: i64) -> Result<(), StorageError> {
        self.connection.execute(
            "DELETE FROM sample WHERE taken_at_ms > ?1 AND taken_at_ms <= ?2",
            [after_ms, last_ms],
        )?;
        Ok(())
    }

    fn delete_expired_minutes(&self, before_ms: i64) -> Result<(), StorageError> {
        let kinds = Aggregate::list_minute_kinds();
        self.connection.execute(
            &format!("DELETE FROM sample_minute WHERE kind IN ({kinds}) AND taken_at_ms < ?1"),
            [before_ms],
        )?;
        self.connection.execute(
            "DELETE FROM process_minute WHERE taken_at_ms < ?1",
            [before_ms],
        )?;
        self.forget_minute_processes(before_ms)
    }

    fn forget_minute_processes(&self, before_ms: i64) -> Result<(), StorageError> {
        let forgotten_count = self.connection.execute(
            "UPDATE process SET last_minute_ms = NULL WHERE last_minute_ms < ?1",
            [before_ms],
        )?;

        if forgotten_count > 0 {
            self.delete_unused_processes()?;
        }
        Ok(())
    }
}

// FUNCTIONS:

fn build_minute_query(aggregate: Aggregate) -> String {
    let names = row::list_metric_names();
    let columns = names.join(", ");
    let aggregates: Vec<String> = names
        .iter()
        .map(|name| aggregate.format_column(name))
        .collect();
    let values = aggregates.join(", ");
    let kind = aggregate.minute_kind();
    let minute_ms = history::MINUTE_MS;
    format!(
        "INSERT OR REPLACE INTO sample_minute (kind, taken_at_ms, {columns})
         SELECT {kind}, taken_at_ms / {minute_ms} * {minute_ms}, {values} FROM sample
         WHERE taken_at_ms >= ?1 AND taken_at_ms < ?2 GROUP BY 2"
    )
}
