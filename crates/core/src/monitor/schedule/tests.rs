use super::*;

// CONSTANTS:

const READ_AT_MS: i64 = 1_800_000_000_000;
const VIEWER_CHANGE_MS: i64 = READ_AT_MS + 4_000;

// FUNCTIONS:

fn after_background_intervals(count: u32) -> i64 {
    READ_AT_MS + (BACKGROUND_INTERVAL * count).as_millis() as i64
}

fn create_read_schedule() -> SampleSchedule {
    let mut schedule = SampleSchedule::default();
    schedule.mark_read(READ_AT_MS);
    schedule
}

#[test]
fn switches_interval_with_viewers() {
    let mut schedule = SampleSchedule::default();
    assert_eq!(schedule.interval(), BACKGROUND_INTERVAL);

    schedule.add_viewer();
    assert_eq!(schedule.interval(), LIVE_INTERVAL);

    schedule.remove_viewer();
    assert_eq!(schedule.interval(), BACKGROUND_INTERVAL);
}

#[test]
fn reads_every_live_interval_while_recording_without_viewers() {
    let mut schedule = SampleSchedule::default();

    schedule.set_recording(true);
    assert_eq!(schedule.interval(), LIVE_INTERVAL);

    schedule.add_viewer();
    assert_eq!(schedule.interval(), LIVE_INTERVAL);

    schedule.remove_viewer();
    assert_eq!(schedule.interval(), LIVE_INTERVAL);

    schedule.set_recording(false);
    assert_eq!(schedule.interval(), BACKGROUND_INTERVAL);
}

#[test]
fn ignores_extra_viewer_removal() {
    let mut schedule = SampleSchedule::default();

    schedule.remove_viewer();
    schedule.add_viewer();

    assert_eq!(schedule.interval(), LIVE_INTERVAL);
}

#[test]
fn detects_gap_only_after_three_intervals() {
    let schedule = create_read_schedule();
    let limit_ms = after_background_intervals(GAP_INTERVALS);

    assert!(!schedule.is_after_gap(limit_ms));
    assert!(schedule.is_after_gap(limit_ms + 1));
}

#[test]
fn has_no_gap_when_viewer_appears_after_background_read() {
    let mut schedule = create_read_schedule();

    schedule.add_viewer();

    assert!(!schedule.is_after_gap(VIEWER_CHANGE_MS));
}

#[test]
fn has_no_gap_when_viewer_leaves_after_live_read() {
    let mut schedule = SampleSchedule::default();
    schedule.add_viewer();
    schedule.mark_read(READ_AT_MS);

    schedule.remove_viewer();

    assert!(!schedule.is_after_gap(VIEWER_CHANGE_MS));
}

#[test]
fn detects_gap_by_live_interval_while_watched() {
    let mut schedule = SampleSchedule::default();
    schedule.add_viewer();
    schedule.mark_read(READ_AT_MS);
    let limit_ms = READ_AT_MS + (LIVE_INTERVAL * GAP_INTERVALS).as_millis() as i64;

    assert!(!schedule.is_after_gap(limit_ms));
    assert!(schedule.is_after_gap(limit_ms + 1));
}

#[test]
fn has_no_gap_and_no_wait_before_the_first_read() {
    let schedule = SampleSchedule::default();

    assert!(!schedule.is_after_gap(READ_AT_MS));
    assert_eq!(schedule.wait_from(READ_AT_MS), Duration::ZERO);
}

#[test]
fn waits_for_the_rest_of_the_interval() {
    let schedule = create_read_schedule();
    let passed = Duration::from_millis(1);

    let wait = schedule.wait_from(READ_AT_MS + passed.as_millis() as i64);

    assert_eq!(wait, BACKGROUND_INTERVAL - passed);
    assert_eq!(
        schedule.wait_from(after_background_intervals(2)),
        Duration::ZERO
    );
}

#[test]
fn waits_full_interval_when_clock_goes_back() {
    let schedule = create_read_schedule();

    assert_eq!(schedule.wait_from(READ_AT_MS - 1), BACKGROUND_INTERVAL);
    assert!(!schedule.is_after_gap(READ_AT_MS - 1));
}
