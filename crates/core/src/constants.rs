use std::time::Duration;

pub const APP_IDENTIFIER: &str = "app.hwstat";

pub const BACKGROUND_INTERVAL: Duration = Duration::from_secs(5);
pub const LIVE_INTERVAL: Duration = Duration::from_secs(1);
pub const GAP_INTERVALS: u32 = 3;

pub const RECENT_PERIOD: Duration = Duration::from_secs(5 * 60);

pub const DETAILED_RETENTION: Duration = Duration::from_secs(30 * 24 * 60 * 60);
pub const MINUTE_RETENTION: Duration = Duration::from_secs(365 * 24 * 60 * 60);
pub const CLEANUP_INTERVAL: Duration = Duration::from_secs(60 * 60);

pub const HISTORY_SPAN_MIN: Duration = Duration::from_secs(5 * 60);
pub const HISTORY_SPAN_MAX: Duration = Duration::from_secs(30 * 24 * 60 * 60);

pub const RECORDING_NAME_CHARS_MAX: usize = 100;
pub const CHART_POINTS_MAX: i64 = 1200;
pub const PROCESS_LEADERS: usize = 10;

pub const AUTO_STOP_HOURS_DEFAULT: u32 = 12;
pub const AUTO_STOP_HOURS_MIN: u32 = 1;
// Те же границы проверяет схема базы (migrations/002_create_recording.sql).
pub const AUTO_STOP_HOURS_MAX: u32 = 168;
