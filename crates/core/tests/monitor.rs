mod common;

use std::sync::{Arc, atomic, mpsc};
use std::time::Duration;

use hwstat_core::clock::Clock;
use hwstat_core::constants::{BACKGROUND_INTERVAL, LIVE_INTERVAL};
use hwstat_core::monitor::{Monitor, MonitorDeps, MonitorEvent};
use hwstat_core::sample::Metrics;
use hwstat_core::source::{MetricSource, SourceError};
use hwstat_core::storage::{Database, TimeRange};

use crate::common::{create_database_dir, create_sample};

// TYPES:

type TestResult = Result<(), Box<dyn std::error::Error>>;

struct ScriptedRead {
    outcome: Result<Metrics, SourceError>,
    clock_jump_ms: i64,
}

// CONSTANTS:

const START_MS: i64 = 1_800_000_000_000;
const STEP_MS: i64 = BACKGROUND_INTERVAL.as_millis() as i64;
const SLEEP_MS: i64 = 3_600_000;
const NO_JUMP_MS: i64 = 0;
const FROZEN_STEP_MS: i64 = 0;
const EVENT_TIMEOUT: Duration = Duration::from_secs(2);
const WHOLE_RANGE: TimeRange = TimeRange {
    from_ms: 0,
    to_ms: i64::MAX,
};

// STRUCTS:

struct SteppingClock {
    now_ms: Arc<atomic::AtomicI64>,
    step_ms: i64,
}

impl Clock for SteppingClock {
    fn now_ms(&self) -> i64 {
        self.now_ms
            .fetch_add(self.step_ms, atomic::Ordering::SeqCst)
    }
}

struct ScriptedSource {
    script: mpsc::Receiver<ScriptedRead>,
    now_ms: Arc<atomic::AtomicI64>,
}

impl MetricSource for ScriptedSource {
    fn read_metrics(&mut self) -> Result<Metrics, SourceError> {
        let Ok(read) = self.script.recv_timeout(EVENT_TIMEOUT) else {
            return Err(SourceError::Unavailable(String::new()));
        };

        self.now_ms
            .fetch_add(read.clock_jump_ms, atomic::Ordering::SeqCst);
        read.outcome
    }
}

struct MonitorRig {
    script: mpsc::Sender<ScriptedRead>,
    events: mpsc::Receiver<MonitorEvent>,
    monitor: Monitor,
}

impl MonitorRig {
    fn start(database: Database, step_ms: i64) -> Self {
        let (script, reads) = mpsc::channel();
        let (event_sender, events) = mpsc::channel();
        let now_ms = Arc::new(atomic::AtomicI64::new(START_MS));
        let source = ScriptedSource {
            script: reads,
            now_ms: Arc::clone(&now_ms),
        };
        let monitor = Monitor::start(MonitorDeps {
            source_factory: Box::new(move || -> Box<dyn MetricSource> { Box::new(source) }),
            database,
            clock: Box::new(SteppingClock { now_ms, step_ms }),
            listener: Box::new(move |event| {
                let _ = event_sender.send(event);
            }),
        });
        Self {
            script,
            events,
            monitor,
        }
    }

    fn send_read(&self, outcome: Result<Metrics, SourceError>, clock_jump_ms: i64) -> TestResult {
        self.script.send(ScriptedRead {
            outcome,
            clock_jump_ms,
        })?;
        Ok(())
    }

    fn next_event(&self) -> Result<MonitorEvent, mpsc::RecvTimeoutError> {
        self.events.recv_timeout(EVENT_TIMEOUT)
    }
}

// FUNCTIONS:

#[test]
fn stores_sample_and_notifies_listener() -> TestResult {
    let (_directory, path) = create_database_dir()?;
    let rig = MonitorRig::start(Database::open_writer(&path)?, STEP_MS);

    rig.send_read(Ok(create_sample(START_MS).metrics), NO_JUMP_MS)?;

    let MonitorEvent::Sampled(sample) = rig.next_event()? else {
        panic!("ожидался замер");
    };
    assert_eq!(sample, create_sample(sample.taken_at_ms));
    assert_eq!(rig.monitor.latest_sample(), Some(sample.clone()));
    assert_eq!(
        rig.monitor.latest_reader().latest_sample(),
        Some(sample.clone())
    );
    let reader = Database::open_reader(&path)?;
    assert_eq!(reader.list_samples(WHOLE_RANGE)?, [sample]);
    Ok(())
}

#[test]
fn resets_latest_sample_after_source_failure() -> TestResult {
    let (_directory, path) = create_database_dir()?;
    let rig = MonitorRig::start(Database::open_writer(&path)?, STEP_MS);
    rig.send_read(Ok(create_sample(START_MS).metrics), NO_JUMP_MS)?;
    assert!(matches!(rig.next_event()?, MonitorEvent::Sampled(_)));

    rig.send_read(Err(SourceError::Panicked), NO_JUMP_MS)?;

    assert!(matches!(
        rig.next_event()?,
        MonitorEvent::SourceFailed(SourceError::Panicked)
    ));
    assert_eq!(rig.monitor.latest_sample(), None);

    rig.send_read(Ok(create_sample(START_MS).metrics), NO_JUMP_MS)?;
    assert!(matches!(rig.next_event()?, MonitorEvent::Sampled(_)));
    Ok(())
}

#[test]
fn discards_sample_read_after_a_gap() -> TestResult {
    let (_directory, path) = create_database_dir()?;
    let rig = MonitorRig::start(Database::open_writer(&path)?, STEP_MS);
    let expected = create_sample(START_MS).metrics;
    rig.send_read(Ok(expected.clone()), SLEEP_MS)?;
    assert!(matches!(rig.next_event()?, MonitorEvent::Sampled(_)));

    rig.send_read(Ok(Metrics::default()), NO_JUMP_MS)?;
    rig.send_read(Ok(expected.clone()), NO_JUMP_MS)?;

    let MonitorEvent::Sampled(sample) = rig.next_event()? else {
        panic!("ожидался замер");
    };
    assert_eq!(sample.metrics, expected);
    let reader = Database::open_reader(&path)?;
    assert_eq!(reader.list_samples(WHOLE_RANGE)?.len(), 2);
    Ok(())
}

#[test]
fn shows_sample_when_storage_fails() -> TestResult {
    let (_directory, path) = create_database_dir()?;
    let _writer = Database::open_writer(&path)?;
    let rig = MonitorRig::start(Database::open_reader(&path)?, STEP_MS);

    rig.send_read(Ok(create_sample(START_MS).metrics), NO_JUMP_MS)?;

    assert!(matches!(rig.next_event()?, MonitorEvent::StorageFailed(_)));
    assert!(matches!(rig.next_event()?, MonitorEvent::Sampled(_)));
    assert!(rig.monitor.latest_sample().is_some());
    Ok(())
}

#[test]
fn reads_more_often_while_watched() -> TestResult {
    let (_directory, path) = create_database_dir()?;
    let rig = MonitorRig::start(Database::open_writer(&path)?, FROZEN_STEP_MS);
    let live_ms = LIVE_INTERVAL.as_millis() as i64;
    rig.send_read(Ok(create_sample(START_MS).metrics), live_ms)?;
    assert!(matches!(rig.next_event()?, MonitorEvent::Sampled(_)));

    let _viewer = rig.monitor.watch_live();
    rig.send_read(Ok(create_sample(START_MS).metrics), NO_JUMP_MS)?;

    assert!(matches!(rig.next_event()?, MonitorEvent::Sampled(_)));
    Ok(())
}

#[test]
fn stops_the_thread_on_drop() -> TestResult {
    let (_directory, path) = create_database_dir()?;
    let rig = MonitorRig::start(Database::open_writer(&path)?, FROZEN_STEP_MS);
    rig.send_read(Ok(create_sample(START_MS).metrics), NO_JUMP_MS)?;
    assert!(matches!(rig.next_event()?, MonitorEvent::Sampled(_)));
    let MonitorRig {
        script,
        events,
        monitor,
    } = rig;

    drop(monitor);

    let read = ScriptedRead {
        outcome: Err(SourceError::Panicked),
        clock_jump_ms: NO_JUMP_MS,
    };
    assert!(script.send(read).is_err());
    assert!(matches!(
        events.try_recv(),
        Err(mpsc::TryRecvError::Disconnected)
    ));
    Ok(())
}
