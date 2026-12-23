use std::time::{SystemTime, UNIX_EPOCH};

// TYPES:

pub trait Clock: Send {
    fn now_ms(&self) -> i64;
}

// STRUCTS:

pub struct SystemClock;

impl Clock for SystemClock {
    fn now_ms(&self) -> i64 {
        let since_epoch = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default();
        i64::try_from(since_epoch.as_millis()).unwrap_or(i64::MAX)
    }
}
