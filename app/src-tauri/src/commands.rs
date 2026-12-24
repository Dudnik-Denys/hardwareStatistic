pub(crate) mod history;
pub(crate) mod recordings;

use hwstat_core::clock::{Clock, SystemClock};
use hwstat_core::constants::RECENT_PERIOD;
use hwstat_core::recording::RecordingError;
use hwstat_core::sample::Sample;
use hwstat_core::storage::{Database, StorageError, TimeRange};
use serde::Serialize;
use tauri::State;

use crate::startup::AppState;

// TYPES:

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum CommandErrorKind {
    SchemaMismatch,
    Storage,
    Recording,
}

#[derive(Debug, Serialize)]
pub(crate) struct CommandError {
    kind: CommandErrorKind,
    message: String,
}

impl From<StorageError> for CommandError {
    fn from(error: StorageError) -> Self {
        let kind = match error {
            StorageError::SchemaMismatch { .. } => CommandErrorKind::SchemaMismatch,
            StorageError::Sqlite(_) => CommandErrorKind::Storage,
        };
        Self {
            kind,
            message: format!("Не удалось прочитать базу: {error}"),
        }
    }
}

impl From<RecordingError> for CommandError {
    fn from(error: RecordingError) -> Self {
        Self {
            kind: CommandErrorKind::Recording,
            message: format!("Ошибка: {error}"),
        }
    }
}

// FUNCTIONS:

#[tauri::command(async)]
pub(crate) fn list_recent_samples(state: State<'_, AppState>) -> Result<Vec<Sample>, CommandError> {
    let database = Database::open_reader(&state.database_path)?;
    Ok(database.list_samples(build_recent_range(SystemClock.now_ms()))?)
}

#[tauri::command]
pub(crate) fn latest_sample(state: State<'_, AppState>) -> Option<Sample> {
    state.monitor.latest_sample()
}

fn build_recent_range(now_ms: i64) -> TimeRange {
    let period_ms = i64::try_from(RECENT_PERIOD.as_millis()).unwrap_or(i64::MAX);
    TimeRange {
        from_ms: now_ms.saturating_sub(period_ms),
        to_ms: now_ms,
    }
}
