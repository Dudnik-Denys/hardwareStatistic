mod client;
mod history;
mod recorder;
mod sampling;
mod schedule;

use std::sync::{Mutex, PoisonError, mpsc};
use std::thread;

use crate::clock::Clock;
use crate::process::ProcessSource;
use crate::recording::Recording;
use crate::sample::Sample;
use crate::source::{MetricSource, SourceError};
use crate::storage::{Database, StorageError};

pub use self::client::MonitorClient;
use self::client::MonitorCommand;
use self::sampling::SamplingLoop;

// TYPES:

pub type SourceFactory = Box<dyn FnOnce() -> Box<dyn MetricSource> + Send>;

pub type MonitorListener = Box<dyn Fn(MonitorEvent) + Send>;

pub struct MonitorDeps {
    pub source_factory: SourceFactory,
    pub process_source: Box<dyn ProcessSource + Send>,
    pub database: Database,
    pub clock: Box<dyn Clock>,
    pub listener: MonitorListener,
}

#[derive(Debug)]
pub enum MonitorEvent {
    Sampled(Sample),
    SourceFailed(SourceError),
    ProcessesFailed(SourceError),
    StorageFailed(StorageError),
    RecordingChanged(Option<Recording>),
}

// STRUCTS:

pub struct Monitor {
    client: MonitorClient,
    worker: Mutex<Option<thread::JoinHandle<()>>>,
}

impl Monitor {
    pub fn start(deps: MonitorDeps) -> Self {
        let (commands, received_commands) = mpsc::channel();
        let client = MonitorClient::new(commands);
        let state = client.share_state();
        let worker = thread::spawn(move || {
            SamplingLoop::new(deps, state).run(&received_commands);
        });
        Self {
            client,
            worker: Mutex::new(Some(worker)),
        }
    }

    pub fn latest_sample(&self) -> Option<Sample> {
        self.client.latest_sample()
    }

    pub fn client(&self) -> MonitorClient {
        self.client.clone()
    }

    pub fn watch_live(&self) -> LiveViewer {
        self.client.send_command(MonitorCommand::ViewerAdded);
        LiveViewer {
            client: self.client.clone(),
        }
    }

    pub fn shutdown(&self) {
        self.client.send_command(MonitorCommand::Stopped);
        let mut worker = self.worker.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(worker) = worker.take() {
            let _ = worker.join();
        }
    }
}

impl Drop for Monitor {
    fn drop(&mut self) {
        self.shutdown();
    }
}

pub struct LiveViewer {
    client: MonitorClient,
}

impl Drop for LiveViewer {
    fn drop(&mut self) {
        self.client.send_command(MonitorCommand::ViewerRemoved);
    }
}
