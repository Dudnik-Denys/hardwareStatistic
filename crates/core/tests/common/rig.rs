use std::path::Path;
use std::sync::{Arc, atomic, mpsc};
use std::time::Duration;

use hwstat_core::constants::{GAP_INTERVALS, LIVE_INTERVAL};
use hwstat_core::monitor::{Monitor, MonitorClient, MonitorDeps, MonitorEvent};
use hwstat_core::recording::{Recording, RecordingError};
use hwstat_core::storage::Database;

use super::fakes::{FakeProcesses, SteadySource, SteppingClock};

// TYPES:

pub type RigResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

// CONSTANTS:

pub const START_MS: i64 = 1_800_000_000_000;
const STEADY_STEP_MS: i64 = LIVE_INTERVAL.as_millis() as i64 * GAP_INTERVALS as i64;
const FROZEN_STEP_MS: i64 = 0;
const UNKNOWN_RECORDING_ID: i64 = i64::MAX;
const EVENT_TIMEOUT: Duration = Duration::from_secs(2);

// STRUCTS:

pub struct RecordingRig {
    pub monitor: Monitor,
    pub client: MonitorClient,
    pub clock: SteppingClock,
    pub processes: FakeProcesses,
    pub is_metrics_failing: Arc<atomic::AtomicBool>,
    reads: mpsc::Receiver<i64>,
    events: mpsc::Receiver<MonitorEvent>,
}

impl RecordingRig {
    pub fn start(path: &Path) -> RigResult<Self> {
        Self::start_with_database(Database::open_writer(path)?)
    }

    pub fn start_with_database(database: Database) -> RigResult<Self> {
        let clock = SteppingClock::new(START_MS, FROZEN_STEP_MS);
        let processes = FakeProcesses::default();
        let is_metrics_failing = Arc::new(atomic::AtomicBool::new(false));
        let (read_sender, reads) = mpsc::channel();
        let (event_sender, events) = mpsc::channel();
        let source = SteadySource {
            clock: clock.clone(),
            reads: read_sender,
            is_failing: Arc::clone(&is_metrics_failing),
        };
        let monitor = Monitor::start(MonitorDeps {
            source_factory: source.into_factory(),
            process_source: Box::new(processes.clone()),
            database,
            clock: Box::new(clock.clone()),
            listener: Box::new(move |event| {
                let _ = event_sender.send(event);
            }),
        });
        let rig = Self {
            client: monitor.client(),
            monitor,
            clock,
            processes,
            is_metrics_failing,
            reads,
            events,
        };
        rig.wait_for_read(START_MS)?;
        Ok(rig)
    }

    pub fn tick_after(&self, elapsed_ms: i64) -> RigResult<i64> {
        let now_ms = self.clock.advance(elapsed_ms);
        drop(self.monitor.watch_live());
        self.wait_for_read(now_ms)?;
        Ok(now_ms)
    }

    pub fn tick_through(&self, duration_ms: i64) -> RigResult {
        let _viewer = self.monitor.watch_live();

        for _ in 0..duration_ms / STEADY_STEP_MS {
            self.tick_after(STEADY_STEP_MS)?;
        }
        Ok(())
    }

    pub fn wait_for_recording_change(&self) -> RigResult<Option<Recording>> {
        loop {
            let event = self.events.recv_timeout(EVENT_TIMEOUT)?;
            if let MonitorEvent::RecordingChanged(active) = event {
                return Ok(active);
            }
        }
    }

    pub fn take_events(&self) -> Vec<MonitorEvent> {
        self.events.try_iter().collect()
    }

    fn wait_for_read(&self, at_ms: i64) -> RigResult {
        while self.reads.recv_timeout(EVENT_TIMEOUT)? != at_ms {}
        self.wait_until_idle()
    }

    fn wait_until_idle(&self) -> RigResult {
        match self.client.delete_recording(UNKNOWN_RECORDING_ID) {
            Err(RecordingError::NotFound) => Ok(()),
            outcome => Err(format!("монитор не ответил: {outcome:?}").into()),
        }
    }
}
