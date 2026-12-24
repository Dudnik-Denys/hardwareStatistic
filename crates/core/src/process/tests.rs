use super::*;

// CONSTANTS:

const BASELINE_MS: i64 = 1_800_000_000_000;
const SECOND_MS: i64 = BASELINE_MS + 1000;
const PID: u32 = 100;
const OTHER_PID: u32 = 200;
const MEMORY_BYTES: u64 = 1_048_576;

// FUNCTIONS:

fn create_reading(pid: u32, name: &str, cpu_ms: u64) -> ProcessReading {
    ProcessReading {
        pid,
        name: name.to_owned(),
        cpu_time: Duration::from_millis(cpu_ms),
        memory_bytes: MEMORY_BYTES,
    }
}

fn create_usage(name: &str, load_percent: f32) -> ProcessUsage {
    ProcessUsage {
        name: name.to_owned(),
        load_percent,
        memory_bytes: MEMORY_BYTES,
    }
}

fn measure_after_second(before: &[ProcessReading], after: &[ProcessReading]) -> Vec<ProcessUsage> {
    let mut tracker = ProcessTracker::default();
    tracker.set_baseline(before, BASELINE_MS);
    tracker.measure_usage(after, SECOND_MS)
}

#[test]
fn returns_nothing_without_a_baseline() {
    let mut tracker = ProcessTracker::default();

    let usages = tracker.measure_usage(&[create_reading(PID, "render", 500)], BASELINE_MS);

    assert_eq!(usages, []);
}

#[test]
fn measures_load_as_processor_time_over_elapsed_time() {
    let usages = measure_after_second(
        &[create_reading(PID, "render", 1000)],
        &[create_reading(PID, "render", 1500)],
    );

    assert_eq!(usages, [create_usage("render", 50.0)]);
}

#[test]
fn allows_load_above_one_core() {
    let usages = measure_after_second(
        &[create_reading(PID, "render", 0)],
        &[create_reading(PID, "render", 3500)],
    );

    assert_eq!(usages, [create_usage("render", 350.0)]);
}

#[test]
fn counts_the_whole_time_of_a_new_process() {
    let usages = measure_after_second(&[], &[create_reading(PID, "render", 250)]);

    assert_eq!(usages, [create_usage("render", 25.0)]);
}

#[test]
fn counts_the_whole_time_when_the_pid_got_another_name() {
    let usages = measure_after_second(
        &[create_reading(PID, "editor", 100)],
        &[create_reading(PID, "render", 300)],
    );

    assert_eq!(usages, [create_usage("render", 30.0)]);
}

#[test]
fn counts_the_whole_time_when_the_counter_decreased() {
    let usages = measure_after_second(
        &[create_reading(PID, "render", 900)],
        &[create_reading(PID, "render", 200)],
    );

    assert_eq!(usages, [create_usage("render", 20.0)]);
}

#[test]
fn adds_up_processes_with_the_same_name() {
    let usages = measure_after_second(
        &[
            create_reading(PID, "render", 0),
            create_reading(OTHER_PID, "render", 0),
        ],
        &[
            create_reading(PID, "render", 200),
            create_reading(OTHER_PID, "render", 300),
        ],
    );

    let expected = ProcessUsage {
        name: "render".to_owned(),
        load_percent: 50.0,
        memory_bytes: MEMORY_BYTES * 2,
    };
    assert_eq!(usages, [expected]);
}

#[test]
fn keeps_the_memory_leader_outside_the_load_leaders() {
    let mut readings: Vec<ProcessReading> = (1..)
        .zip(0..PROCESS_LEADERS)
        .map(|(pid, index)| create_reading(pid, &format!("busy-{index:02}"), 500))
        .collect();
    let mut heavy = create_reading(OTHER_PID, "heavy", 1);
    heavy.memory_bytes = MEMORY_BYTES * 100;
    readings.push(heavy);

    let usages = measure_after_second(&[], &readings);

    assert_eq!(usages.len(), PROCESS_LEADERS + 1);
    assert_eq!(usages[PROCESS_LEADERS].name, "heavy");
}

#[test]
fn drops_an_idle_process_that_leads_neither_list() {
    let mut readings: Vec<ProcessReading> = (1..)
        .zip(0..PROCESS_LEADERS)
        .map(|(pid, index)| create_reading(pid, &format!("idle-{index:02}"), 0))
        .collect();
    readings.push(create_reading(OTHER_PID, "tail", 0));

    let usages = measure_after_second(&readings, &readings);

    assert_eq!(usages.len(), PROCESS_LEADERS);
    assert!(usages.iter().all(|usage| usage.name != "tail"));
}

#[test]
fn returns_nothing_when_the_clock_goes_back_and_recovers() {
    let mut tracker = ProcessTracker::default();
    tracker.set_baseline(&[create_reading(PID, "render", 0)], SECOND_MS);

    let went_back = tracker.measure_usage(&[create_reading(PID, "render", 100)], BASELINE_MS);
    let recovered = tracker.measure_usage(&[create_reading(PID, "render", 600)], SECOND_MS);

    assert_eq!(went_back, []);
    assert_eq!(recovered, [create_usage("render", 50.0)]);
}
