#[cfg(test)]
mod tests;

use std::time::Duration;

use crate::constants::{BACKGROUND_INTERVAL, LIVE_INTERVAL};

// TYPES:

#[derive(Clone, Copy)]
struct LastRead {
    at_ms: i64,
    interval: Duration,
}

// CONSTANTS:

const GAP_INTERVALS: u32 = 3;

// STRUCTS:

#[derive(Default)]
pub(super) struct SampleSchedule {
    viewers: usize,
    last_read: Option<LastRead>,
}

impl SampleSchedule {
    pub(super) fn interval(&self) -> Duration {
        if self.viewers > 0 {
            LIVE_INTERVAL
        } else {
            BACKGROUND_INTERVAL
        }
    }

    pub(super) fn add_viewer(&mut self) {
        self.viewers += 1;
    }

    pub(super) fn remove_viewer(&mut self) {
        self.viewers = self.viewers.saturating_sub(1);
    }

    pub(super) fn is_after_gap(&self, now_ms: i64) -> bool {
        let Some(last_read) = self.last_read else {
            return false;
        };

        let longest_interval = last_read.interval.max(self.interval());
        elapsed_between(last_read.at_ms, now_ms)
            .is_some_and(|elapsed| elapsed > longest_interval * GAP_INTERVALS)
    }

    pub(super) fn mark_read(&mut self, now_ms: i64) {
        self.last_read = Some(LastRead {
            at_ms: now_ms,
            interval: self.interval(),
        });
    }

    pub(super) fn wait_from(&self, now_ms: i64) -> Duration {
        let Some(last_read) = self.last_read else {
            return Duration::ZERO;
        };

        elapsed_between(last_read.at_ms, now_ms).map_or(self.interval(), |elapsed| {
            self.interval().saturating_sub(elapsed)
        })
    }
}

// FUNCTIONS:

fn elapsed_between(from_ms: i64, to_ms: i64) -> Option<Duration> {
    u64::try_from(to_ms.saturating_sub(from_ms))
        .ok()
        .map(Duration::from_millis)
}
