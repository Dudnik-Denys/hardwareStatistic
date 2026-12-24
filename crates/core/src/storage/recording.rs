use rusqlite::{OptionalExtension, Row};

use crate::recording::{EndReason, Recording, RecordingName};

use super::{Database, StorageError, TimeRange};

// CONSTANTS:

const SELECT_RECORDINGS: &str =
    "SELECT id, name, started_at_ms, ended_at_ms, end_reason FROM recording";

// STRUCTS:

impl Database {
    pub fn insert_recording(
        &self,
        name: Option<&RecordingName>,
        started_at_ms: i64,
    ) -> Result<Recording, StorageError> {
        let name = name.map(RecordingName::as_str);
        self.connection.execute(
            "INSERT INTO recording (name, started_at_ms) VALUES (?1, ?2)",
            (name, started_at_ms),
        )?;
        Ok(Recording {
            id: self.connection.last_insert_rowid(),
            name: name.map(str::to_owned),
            started_at_ms,
            ended_at_ms: None,
            end_reason: None,
        })
    }

    pub fn finish_recording(
        &self,
        recording_id: i64,
        ended_at_ms: i64,
        reason: EndReason,
    ) -> Result<Recording, StorageError> {
        self.connection.execute(
            "UPDATE recording SET ended_at_ms = MAX(?2, started_at_ms), end_reason = ?3
             WHERE id = ?1",
            (recording_id, ended_at_ms, encode_end_reason(reason)),
        )?;
        Ok(self.read_recording(recording_id)?)
    }

    pub fn rename_recording(
        &self,
        recording_id: i64,
        name: Option<&RecordingName>,
    ) -> Result<Option<Recording>, StorageError> {
        self.connection.execute(
            "UPDATE recording SET name = ?2 WHERE id = ?1",
            (recording_id, name.map(RecordingName::as_str)),
        )?;
        self.find_recording(recording_id)
    }

    pub fn find_recording(&self, recording_id: i64) -> Result<Option<Recording>, StorageError> {
        Ok(self.read_recording(recording_id).optional()?)
    }

    pub fn find_latest_recording(&self) -> Result<Option<Recording>, StorageError> {
        let query = format!("{SELECT_RECORDINGS} ORDER BY id DESC LIMIT 1");
        let latest = self.connection.query_row(&query, [], decode_recording);
        Ok(latest.optional()?)
    }

    pub fn list_recordings(&self) -> Result<Vec<Recording>, StorageError> {
        let query = format!("{SELECT_RECORDINGS} ORDER BY id DESC");
        let mut statement = self.connection.prepare(&query)?;
        let rows = statement.query_map([], decode_recording)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn find_last_sample_time(&self, range: TimeRange) -> Result<Option<i64>, StorageError> {
        let last_time = self.connection.query_row(
            "SELECT MAX(taken_at_ms) FROM sample WHERE taken_at_ms BETWEEN ?1 AND ?2",
            [range.from_ms, range.to_ms],
            |row| row.get(0),
        )?;
        Ok(last_time)
    }

    pub fn delete_recording(&self, recording_id: i64) -> Result<(), StorageError> {
        let transaction = self.connection.unchecked_transaction()?;
        let finished = self
            .find_recording(recording_id)?
            .filter(|recording| !recording.is_active());

        if let Some(recording) = finished {
            self.delete_recording_rows(&recording)?;
            self.delete_unused_processes()?;
        }
        transaction.commit()?;
        Ok(())
    }

    fn read_recording(&self, recording_id: i64) -> rusqlite::Result<Recording> {
        let query = format!("{SELECT_RECORDINGS} WHERE id = ?1");
        self.connection
            .query_row(&query, [recording_id], decode_recording)
    }

    fn delete_recording_rows(&self, recording: &Recording) -> Result<(), StorageError> {
        let range = recording.sample_range(recording.started_at_ms);
        self.connection.execute(
            "DELETE FROM process_sample WHERE taken_at_ms BETWEEN ?1 AND ?2",
            [range.from_ms, range.to_ms],
        )?;
        self.connection
            .execute("DELETE FROM recording WHERE id = ?1", [recording.id])?;
        Ok(())
    }

    pub(super) fn delete_unused_processes(&self) -> Result<(), StorageError> {
        self.connection.execute(
            "DELETE FROM process
             WHERE last_minute_ms IS NULL AND id NOT IN (SELECT process_id FROM process_sample)",
            [],
        )?;
        Ok(())
    }
}

// FUNCTIONS:

fn decode_recording(row: &Row<'_>) -> rusqlite::Result<Recording> {
    let end_reason: Option<String> = row.get(4)?;
    Ok(Recording {
        id: row.get(0)?,
        name: row.get(1)?,
        started_at_ms: row.get(2)?,
        ended_at_ms: row.get(3)?,
        end_reason: end_reason.as_deref().and_then(decode_end_reason),
    })
}

fn encode_end_reason(reason: EndReason) -> &'static str {
    match reason {
        EndReason::Stopped => "stopped",
        EndReason::TimeLimit => "time_limit",
        EndReason::AppQuit => "app_quit",
        EndReason::Interrupted => "interrupted",
    }
}

fn decode_end_reason(stored: &str) -> Option<EndReason> {
    match stored {
        "stopped" => Some(EndReason::Stopped),
        "time_limit" => Some(EndReason::TimeLimit),
        "app_quit" => Some(EndReason::AppQuit),
        "interrupted" => Some(EndReason::Interrupted),
        _ => None,
    }
}
