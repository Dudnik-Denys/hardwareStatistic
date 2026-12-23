use std::time::Duration;

pub const APP_IDENTIFIER: &str = "app.hwstat";

pub const BACKGROUND_INTERVAL: Duration = Duration::from_secs(5);
pub const LIVE_INTERVAL: Duration = Duration::from_secs(1);

pub const RECENT_PERIOD: Duration = Duration::from_secs(5 * 60);
