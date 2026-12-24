#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::constants::{AUTO_STOP_HOURS_DEFAULT, AUTO_STOP_HOURS_MAX, AUTO_STOP_HOURS_MIN};
use crate::recording::RecordingError;

// TYPES:

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Settings {
    pub auto_stop: AutoStop,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct AutoStop {
    pub is_enabled: bool,
    pub hours: u32,
}

// CONSTANTS:

const MILLIS_PER_HOUR: i64 = 60 * 60 * 1000;

// STRUCTS:

impl Settings {
    pub fn validate(&self) -> Result<(), RecordingError> {
        let allowed = AUTO_STOP_HOURS_MIN..=AUTO_STOP_HOURS_MAX;
        if !allowed.contains(&self.auto_stop.hours) {
            return Err(RecordingError::InvalidSettings);
        }

        Ok(())
    }
}

impl AutoStop {
    pub(crate) fn is_time_up(&self, elapsed_ms: i64) -> bool {
        self.is_enabled && elapsed_ms >= i64::from(self.hours) * MILLIS_PER_HOUR
    }
}

impl Default for AutoStop {
    fn default() -> Self {
        Self {
            is_enabled: true,
            hours: AUTO_STOP_HOURS_DEFAULT,
        }
    }
}
