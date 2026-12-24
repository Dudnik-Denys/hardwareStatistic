use super::*;

// CONSTANTS:

const NOW_MS: i64 = 1_800_000_000_000;
const HOUR_MS: i64 = 60 * MINUTE_MS;
const DAY_MS: i64 = 24 * HOUR_MS;
const MINUTE_STEP_SPAN_MS: i64 = CHART_POINTS_MAX * MINUTE_MS;

// FUNCTIONS:

fn create_range(from_ms: i64, to_ms: i64) -> HistoryRange {
    HistoryRange { from_ms, to_ms }
}

fn clamp(from_ms: i64, to_ms: i64) -> HistoryRange {
    clamp_history_range(create_range(from_ms, to_ms), NOW_MS)
}

fn plan_ending_at(to_ms: i64, span_ms: i64) -> ChartPlan {
    plan_history_chart(create_range(to_ms - span_ms, to_ms), NOW_MS)
}

#[test]
fn keeps_bounds_that_start_a_minute() {
    let range = clamp(NOW_MS - HOUR_MS, NOW_MS - MINUTE_MS);

    assert_eq!(range, create_range(NOW_MS - HOUR_MS, NOW_MS - MINUTE_MS));
}

#[test]
fn rounds_bounds_down_to_the_minute() {
    let range = clamp(NOW_MS - HOUR_MS - 1, NOW_MS - MINUTE_MS - 1);

    let expected = create_range(NOW_MS - HOUR_MS - MINUTE_MS, NOW_MS - 2 * MINUTE_MS);
    assert_eq!(range, expected);
}

#[test]
fn ends_no_later_than_the_current_minute() {
    let now_ms = NOW_MS + MINUTE_MS - 1;

    let range = clamp_history_range(create_range(NOW_MS - HOUR_MS, NOW_MS + DAY_MS), now_ms);

    assert_eq!(range, create_range(NOW_MS - HOUR_MS, NOW_MS));
}

#[test]
fn moves_a_start_after_the_end_back() {
    let range = clamp(NOW_MS, NOW_MS - HOUR_MS);

    let to_ms = NOW_MS - HOUR_MS;
    assert_eq!(range, create_range(to_ms - SPAN_MIN_MS, to_ms));
}

#[test]
fn widens_only_ranges_shorter_than_the_minimum() {
    let shortest = create_range(NOW_MS - SPAN_MIN_MS, NOW_MS);

    assert_eq!(clamp(shortest.from_ms, NOW_MS), shortest);
    assert_eq!(clamp(shortest.from_ms + MINUTE_MS, NOW_MS), shortest);
}

#[test]
fn narrows_only_ranges_longer_than_the_maximum() {
    let longest = create_range(NOW_MS - SPAN_MAX_MS, NOW_MS);

    assert_eq!(clamp(longest.from_ms, NOW_MS), longest);
    assert_eq!(clamp(longest.from_ms - MINUTE_MS, NOW_MS), longest);
}

#[test]
fn accepts_the_extreme_numbers() {
    let widest = clamp(i64::MIN, i64::MAX);
    let reversed = clamp(i64::MAX, i64::MIN);

    assert_eq!(widest, create_range(NOW_MS - SPAN_MAX_MS, NOW_MS));
    assert_eq!(reversed, create_range(i64::MIN, i64::MIN));
}

#[test]
fn draws_an_hour_from_samples_at_the_background_step() {
    let plan = plan_ending_at(NOW_MS, HOUR_MS);

    assert_eq!(plan.source, DataSource::Detailed);
    assert_eq!(plan.step_ms, SHORTEST_STEP_MS);
}

#[test]
fn draws_a_day_from_minutes_at_a_whole_minute_step() {
    let plan = plan_ending_at(NOW_MS, DAY_MS);

    assert_eq!(plan.source, DataSource::Minutes);
    assert_eq!(plan.step_ms, 2 * MINUTE_MS);
}

#[test]
fn draws_thirty_days_from_minutes() {
    let plan = plan_ending_at(NOW_MS, SPAN_MAX_MS);

    assert_eq!(plan.source, DataSource::Minutes);
    assert_eq!(plan.step_ms, 36 * MINUTE_MS);
}

#[test]
fn draws_a_short_range_from_samples_up_to_the_detailed_retention() {
    let oldest_to_ms = NOW_MS - DETAILED_RETENTION_MS + HOUR_MS;

    let kept = plan_ending_at(oldest_to_ms, HOUR_MS);
    let expired = plan_ending_at(oldest_to_ms - MINUTE_MS, HOUR_MS);

    assert_eq!(kept.source, DataSource::Detailed);
    assert_eq!(expired.source, DataSource::Minutes);
    assert_eq!(expired.step_ms, MINUTE_MS);
}

#[test]
fn draws_from_minutes_once_the_step_reaches_a_minute() {
    let plan = plan_ending_at(NOW_MS, MINUTE_STEP_SPAN_MS);

    assert_eq!(plan.source, DataSource::Minutes);
    assert_eq!(plan.step_ms, MINUTE_MS);
}
