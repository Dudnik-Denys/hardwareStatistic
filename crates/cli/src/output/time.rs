#[cfg(test)]
mod tests;

use chrono::{DateTime, Datelike, TimeZone, Timelike};

// CONSTANTS:

const MONTH_NAMES: [&str; 12] = [
    "января",
    "февраля",
    "марта",
    "апреля",
    "мая",
    "июня",
    "июля",
    "августа",
    "сентября",
    "октября",
    "ноября",
    "декабря",
];
const MILLIS_PER_SECOND: i64 = 1000;
const SECONDS_PER_MINUTE: i64 = 60;
const MINUTES_PER_HOUR: i64 = 60;

// FUNCTIONS:

pub fn format_moment(at_ms: i64, time_zone: &impl TimeZone) -> String {
    let moment = DateTime::from_timestamp_millis(at_ms)
        .unwrap_or_default()
        .with_timezone(time_zone);
    let day = moment.day();
    let month = MONTH_NAMES[moment.month0() as usize];
    let year = moment.year();
    let hour = moment.hour();
    let minute = moment.minute();
    format!("{day} {month} {year}, {hour:02}:{minute:02}")
}

pub fn format_duration(duration_ms: i64) -> String {
    let seconds = duration_ms.max(0) / MILLIS_PER_SECOND;
    let minutes = seconds / SECONDS_PER_MINUTE;
    match (minutes / MINUTES_PER_HOUR, minutes % MINUTES_PER_HOUR) {
        (0, 0) => format!("{seconds} с"),
        (0, minutes) => format!("{minutes} мин"),
        (hours, 0) => format!("{hours} ч"),
        (hours, minutes) => format!("{hours} ч {minutes} мин"),
    }
}
