use std::rc::Rc;

use crate::constants::CLEANUP_INTERVAL;
use crate::history::{MINUTE_MS, find_minute_start};
use crate::process::{ProcessReading, ProcessTracker, ProcessUsage};
use crate::storage::{Database, StorageError};

// CONSTANTS:

const CLEANUP_INTERVAL_MS: i64 = CLEANUP_INTERVAL.as_millis() as i64;

// STRUCTS:

pub(super) struct HistoryKeeper {
    database: Rc<Database>,
    tracker: ProcessTracker,
    minute_ms: Option<i64>,
    cleaned_at_ms: Option<i64>,
}

impl HistoryKeeper {
    pub(super) fn new(database: Rc<Database>) -> Self {
        Self {
            database,
            tracker: ProcessTracker::default(),
            minute_ms: None,
            cleaned_at_ms: None,
        }
    }

    pub(super) fn is_new_minute(&self, now_ms: i64) -> bool {
        self.minute_ms != Some(find_minute_start(now_ms))
    }

    pub(super) fn reset_process_baseline(&mut self) {
        self.tracker = ProcessTracker::default();
    }

    pub(super) fn close_minute(
        &mut self,
        now_ms: i64,
        readings: Option<&[ProcessReading]>,
    ) -> Result<(), StorageError> {
        let finished_minute_ms = self.start_minute(now_ms);
        let usages = self.measure_processes(readings, now_ms);
        self.database.summarize_minutes(now_ms)?;
        if let Some(minute_ms) = finished_minute_ms {
            self.database.insert_minute_processes(minute_ms, &usages)?;
        }
        self.delete_expired_when_due(now_ms)
    }

    fn start_minute(&mut self, now_ms: i64) -> Option<i64> {
        let minute_ms = find_minute_start(now_ms);
        let previous_minute_ms = self.minute_ms.replace(minute_ms);
        previous_minute_ms.filter(|previous| previous.saturating_add(MINUTE_MS) == minute_ms)
    }

    fn measure_processes(
        &mut self,
        readings: Option<&[ProcessReading]>,
        now_ms: i64,
    ) -> Vec<ProcessUsage> {
        readings
            .map(|readings| self.tracker.measure_usage(readings, now_ms))
            .unwrap_or_default()
    }

    fn delete_expired_when_due(&mut self, now_ms: i64) -> Result<(), StorageError> {
        if !self.is_cleanup_due(now_ms) {
            return Ok(());
        }

        self.database.delete_expired(now_ms)?;
        self.cleaned_at_ms = Some(now_ms);
        Ok(())
    }

    fn is_cleanup_due(&self, now_ms: i64) -> bool {
        self.cleaned_at_ms.is_none_or(|cleaned_at_ms| {
            !(0..CLEANUP_INTERVAL_MS).contains(&now_ms.saturating_sub(cleaned_at_ms))
        })
    }
}
