mod schedule;

use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;

use crate::clock::Clock;
use crate::sample::Sample;
use crate::source::{MetricSource, SourceError};
use crate::storage::{Database, StorageError};

use self::schedule::SampleSchedule;

// TYPES:

pub type SourceFactory = Box<dyn FnOnce() -> Box<dyn MetricSource> + Send>;

pub type MonitorListener = Box<dyn Fn(MonitorEvent) + Send>;

pub struct MonitorDeps {
    pub source_factory: SourceFactory,
    pub database: Database,
    pub clock: Box<dyn Clock>,
    pub listener: MonitorListener,
}

#[derive(Debug)]
pub enum MonitorEvent {
    Sampled(Sample),
    SourceFailed(SourceError),
    StorageFailed(StorageError),
}

enum MonitorCommand {
    ViewerAdded,
    ViewerRemoved,
    Stopped,
}

// STRUCTS:

pub struct Monitor {
    commands: Sender<MonitorCommand>,
    latest: LatestSampleReader,
    worker: Option<thread::JoinHandle<()>>,
}

impl Monitor {
    pub fn start(deps: MonitorDeps) -> Self {
        let (commands, received_commands) = mpsc::channel();
        let latest = LatestSampleReader::default();
        let worker_latest = latest.clone();
        let worker = thread::spawn(move || {
            SamplingLoop::new(deps, worker_latest).run(&received_commands);
        });
        Self {
            commands,
            latest,
            worker: Some(worker),
        }
    }

    pub fn latest_sample(&self) -> Option<Sample> {
        self.latest.latest_sample()
    }

    pub fn latest_reader(&self) -> LatestSampleReader {
        self.latest.clone()
    }

    pub fn watch_live(&self) -> LiveViewer {
        let _ = self.commands.send(MonitorCommand::ViewerAdded);
        LiveViewer {
            commands: self.commands.clone(),
        }
    }
}

impl Drop for Monitor {
    fn drop(&mut self) {
        let _ = self.commands.send(MonitorCommand::Stopped);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

#[derive(Clone, Default)]
pub struct LatestSampleReader {
    latest: Arc<Mutex<Option<Sample>>>,
}

impl LatestSampleReader {
    pub fn latest_sample(&self) -> Option<Sample> {
        self.latest
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn replace_sample(&self, sample: Option<Sample>) {
        *self.latest.lock().unwrap_or_else(PoisonError::into_inner) = sample;
    }
}

pub struct LiveViewer {
    commands: Sender<MonitorCommand>,
}

impl Drop for LiveViewer {
    fn drop(&mut self) {
        let _ = self.commands.send(MonitorCommand::ViewerRemoved);
    }
}

struct SamplingLoop {
    source: Box<dyn MetricSource>,
    database: Database,
    clock: Box<dyn Clock>,
    listener: MonitorListener,
    latest: LatestSampleReader,
    schedule: SampleSchedule,
}

impl SamplingLoop {
    fn new(deps: MonitorDeps, latest: LatestSampleReader) -> Self {
        Self {
            source: (deps.source_factory)(),
            database: deps.database,
            clock: deps.clock,
            listener: deps.listener,
            latest,
            schedule: SampleSchedule::default(),
        }
    }

    fn run(mut self, commands: &Receiver<MonitorCommand>) {
        loop {
            let wait = self.schedule.wait_from(self.clock.now_ms());
            match commands.recv_timeout(wait) {
                Ok(MonitorCommand::ViewerAdded) => self.schedule.add_viewer(),
                Ok(MonitorCommand::ViewerRemoved) => self.schedule.remove_viewer(),
                Err(mpsc::RecvTimeoutError::Timeout) => self.take_sample(),
                Ok(MonitorCommand::Stopped) | Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
        }
    }

    fn take_sample(&mut self) {
        let now_ms = self.clock.now_ms();
        let is_stale = self.schedule.is_after_gap(now_ms);
        self.schedule.mark_read(now_ms);
        match self.source.read_metrics() {
            Ok(_) if is_stale => {}
            Ok(metrics) => self.publish_sample(Sample {
                taken_at_ms: now_ms,
                metrics,
            }),
            Err(error) => self.report_source_failure(error),
        }
    }

    fn publish_sample(&self, sample: Sample) {
        let stored = self.database.insert_sample(&sample);
        self.latest.replace_sample(Some(sample.clone()));

        if let Err(error) = stored {
            (self.listener)(MonitorEvent::StorageFailed(error));
        }
        (self.listener)(MonitorEvent::Sampled(sample));
    }

    fn report_source_failure(&self, error: SourceError) {
        self.latest.replace_sample(None);
        (self.listener)(MonitorEvent::SourceFailed(error));
    }
}
