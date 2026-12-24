use chrono::{FixedOffset, Utc};

use super::*;

// CONSTANTS:

const MOMENT_MS: i64 = 1_800_000_000_000;
const EAST_SECONDS: i32 = 3 * 3600;
const WEST_SECONDS: i32 = -10 * 3600;

// FUNCTIONS:

#[test]
fn shows_the_moment_in_the_given_time_zone() {
    let east = FixedOffset::east_opt(EAST_SECONDS).unwrap();
    let west = FixedOffset::east_opt(WEST_SECONDS).unwrap();

    assert_eq!(format_moment(MOMENT_MS, &Utc), "15 января 2027, 08:00");
    assert_eq!(format_moment(MOMENT_MS, &east), "15 января 2027, 11:00");
    assert_eq!(format_moment(MOMENT_MS, &west), "14 января 2027, 22:00");
}

#[test]
fn shows_duration_in_the_largest_units() {
    let cases = [
        (-1000, "0 с"),
        (45_000, "45 с"),
        (59_999, "59 с"),
        (60_000, "1 мин"),
        (90_000, "1 мин"),
        (7_200_000, "2 ч"),
        (7_800_000, "2 ч 10 мин"),
    ];

    for (duration_ms, expected) in cases {
        assert_eq!(format_duration(duration_ms), expected);
    }
}
