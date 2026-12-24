#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};
use thiserror::Error;
use ts_rs::TS;

use crate::constants::{AUTO_STOP_HOURS_MAX, AUTO_STOP_HOURS_MIN, RECORDING_NAME_CHARS_MAX};
use crate::storage::{StorageError, TimeRange};

// TYPES:

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Recording {
    pub id: i64,
    pub name: Option<String>,
    pub started_at_ms: i64,
    pub ended_at_ms: Option<i64>,
    pub end_reason: Option<EndReason>,
}

impl Recording {
    pub fn is_active(&self) -> bool {
        self.ended_at_ms.is_none()
    }

    pub(crate) fn sample_range(&self, now_ms: i64) -> TimeRange {
        let ended_at_ms = self.ended_at_ms.unwrap_or(now_ms);
        TimeRange {
            from_ms: self.started_at_ms.saturating_add(1),
            to_ms: ended_at_ms.max(self.started_at_ms),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum EndReason {
    Stopped,
    TimeLimit,
    AppQuit,
    Interrupted,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordingName(String);

#[derive(Debug, Clone, PartialEq, Eq, Error, Serialize, Deserialize)]
#[serde(tag = "kind", content = "detail", rename_all = "snake_case")]
pub enum RecordingError {
    #[error("запись уже идёт")]
    AlreadyActive,
    #[error("запись не идёт")]
    NotActive,
    #[error("запись не найдена")]
    NotFound,
    #[error(
        "название записи — не длиннее {} символов и без управляющих символов",
        RECORDING_NAME_CHARS_MAX
    )]
    InvalidName,
    #[error(
        "срок автоостановки — от {} до {} часов",
        AUTO_STOP_HOURS_MIN,
        AUTO_STOP_HOURS_MAX
    )]
    InvalidSettings,
    #[error("приложение не ответило на команду")]
    NoReply,
    #[error("ошибка базы: {0}")]
    Storage(String),
}

impl From<StorageError> for RecordingError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error.to_string())
    }
}

// STRUCTS:

impl RecordingName {
    pub fn parse(text: &str) -> Result<Option<Self>, RecordingError> {
        let name = text.trim();
        if name.is_empty() {
            return Ok(None);
        }
        if !is_acceptable_name(name) {
            return Err(RecordingError::InvalidName);
        }

        Ok(Some(Self(name.to_owned())))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

// FUNCTIONS:

fn is_acceptable_name(name: &str) -> bool {
    name.chars().count() <= RECORDING_NAME_CHARS_MAX && !name.chars().any(char::is_control)
}
