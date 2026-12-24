use std::sync::{Arc, Mutex, PoisonError, atomic, mpsc};
use std::time::Duration;

use hwstat_core::clock::Clock;
use hwstat_core::monitor::SourceFactory;
use hwstat_core::process::{ProcessReading, ProcessSource};
use hwstat_core::sample::Metrics;
use hwstat_core::source::{MetricSource, SourceError};

use super::create_sample;

// TYPES:

type ScriptedProcesses = Result<Vec<ProcessReading>, SourceError>;

// STRUCTS:

#[derive(Clone)]
pub struct SteppingClock {
    now_ms: Arc<atomic::AtomicI64>,
    step_ms: i64,
}

impl SteppingClock {
    pub fn new(start_ms: i64, step_ms: i64) -> Self {
        Self {
            now_ms: Arc::new(atomic::AtomicI64::new(start_ms)),
            step_ms,
        }
    }

    pub fn advance(&self, elapsed_ms: i64) -> i64 {
        self.now_ms.fetch_add(elapsed_ms, atomic::Ordering::SeqCst) + elapsed_ms
    }

    pub fn current_ms(&self) -> i64 {
        self.now_ms.load(atomic::Ordering::SeqCst)
    }
}

impl Clock for SteppingClock {
    fn now_ms(&self) -> i64 {
        self.now_ms
            .fetch_add(self.step_ms, atomic::Ordering::SeqCst)
    }
}

#[derive(Clone)]
pub struct FakeProcesses {
    scripted: Arc<Mutex<ScriptedProcesses>>,
    read_count: Arc<atomic::AtomicUsize>,
}

impl FakeProcesses {
    pub fn replace_readings(&self, readings: Vec<ProcessReading>) {
        self.replace_scripted(Ok(readings));
    }

    pub fn fail_reading(&self) {
        self.replace_scripted(Err(SourceError::Unavailable(String::new())));
    }

    pub fn read_count(&self) -> usize {
        self.read_count.load(atomic::Ordering::SeqCst)
    }

    fn replace_scripted(&self, scripted: ScriptedProcesses) {
        *self.scripted.lock().unwrap_or_else(PoisonError::into_inner) = scripted;
    }
}

impl Default for FakeProcesses {
    fn default() -> Self {
        Self {
            scripted: Arc::new(Mutex::new(Ok(Vec::new()))),
            read_count: Arc::default(),
        }
    }
}

impl ProcessSource for FakeProcesses {
    fn read_processes(&mut self) -> ScriptedProcesses {
        self.read_count.fetch_add(1, atomic::Ordering::SeqCst);
        self.scripted
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

pub struct SteadySource {
    pub clock: SteppingClock,
    pub reads: mpsc::Sender<i64>,
    pub is_failing: Arc<atomic::AtomicBool>,
}

impl SteadySource {
    pub fn into_factory(self) -> SourceFactory {
        Box::new(move || -> Box<dyn MetricSource> { Box::new(self) })
    }
}

impl MetricSource for SteadySource {
    fn read_metrics(&mut self) -> Result<Metrics, SourceError> {
        let _ = self.reads.send(self.clock.current_ms());
        if self.is_failing.load(atomic::Ordering::SeqCst) {
            return Err(SourceError::Panicked);
        }

        Ok(create_sample(0).metrics)
    }
}

// FUNCTIONS:

pub fn create_process_reading(name: &str, cpu_ms: u64) -> ProcessReading {
    ProcessReading {
        pid: 501,
        name: name.to_owned(),
        cpu_time: Duration::from_millis(cpu_ms),
        memory_bytes: 268_435_456,
    }
}
