use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use crate::recording::{Recording, RecordingError, RecordingName};
use crate::sample::Sample;
use crate::settings::Settings;
use crate::source::SourceError;
use crate::storage::StorageError;

use super::{MonitorEvent, MonitorListener};

// TYPES:

pub(super) enum MonitorCommand {
    ViewerAdded,
    ViewerRemoved,
    Recording(RecordingCommand),
    Stopped,
}

pub(super) enum RecordingCommand {
    Start {
        name: Option<RecordingName>,
        reply: Reply<Recording>,
    },
    Stop {
        reply: Reply<Recording>,
    },
    Rename {
        recording_id: i64,
        name: Option<RecordingName>,
        reply: Reply<Recording>,
    },
    Delete {
        recording_id: i64,
        reply: Reply<()>,
    },
    SaveSettings {
        settings: Settings,
        reply: Reply<()>,
    },
}

type Reply<T> = Sender<Result<T, RecordingError>>;

#[derive(Clone, Default)]
pub(super) struct SharedState {
    latest_sample: Arc<Mutex<Option<Sample>>>,
    active_recording: Arc<Mutex<Option<Recording>>>,
}

// CONSTANTS:

const REPLY_TIMEOUT: Duration = Duration::from_millis(1500);

// STRUCTS:

#[derive(Clone)]
pub struct MonitorClient {
    commands: Sender<MonitorCommand>,
    state: SharedState,
}

impl MonitorClient {
    pub(super) fn new(commands: Sender<MonitorCommand>) -> Self {
        Self {
            commands,
            state: SharedState::default(),
        }
    }

    pub fn latest_sample(&self) -> Option<Sample> {
        read_slot(&self.state.latest_sample)
    }

    pub fn active_recording(&self) -> Option<Recording> {
        read_slot(&self.state.active_recording)
    }

    pub fn start_recording(
        &self,
        name: Option<RecordingName>,
    ) -> Result<Recording, RecordingError> {
        self.request_change(|reply| RecordingCommand::Start { name, reply })
    }

    pub fn stop_recording(&self) -> Result<Recording, RecordingError> {
        self.request_change(|reply| RecordingCommand::Stop { reply })
    }

    pub fn rename_recording(
        &self,
        recording_id: i64,
        name: Option<RecordingName>,
    ) -> Result<Recording, RecordingError> {
        self.request_change(|reply| RecordingCommand::Rename {
            recording_id,
            name,
            reply,
        })
    }

    pub fn delete_recording(&self, recording_id: i64) -> Result<(), RecordingError> {
        self.request_change(|reply| RecordingCommand::Delete {
            recording_id,
            reply,
        })
    }

    pub fn save_settings(&self, settings: Settings) -> Result<(), RecordingError> {
        self.request_change(|reply| RecordingCommand::SaveSettings { settings, reply })
    }

    pub(super) fn share_state(&self) -> SharedState {
        self.state.clone()
    }

    pub(super) fn send_command(&self, command: MonitorCommand) {
        let _ = self.commands.send(command);
    }

    fn request_change<T>(
        &self,
        build_command: impl FnOnce(Reply<T>) -> RecordingCommand,
    ) -> Result<T, RecordingError> {
        let (reply, answer) = mpsc::channel();
        let command = MonitorCommand::Recording(build_command(reply));
        self.commands
            .send(command)
            .map_err(|_| RecordingError::NoReply)?;
        answer
            .recv_timeout(REPLY_TIMEOUT)
            .unwrap_or(Err(RecordingError::NoReply))
    }
}

pub(super) struct MonitorPublisher {
    state: SharedState,
    listener: MonitorListener,
}

impl MonitorPublisher {
    pub(super) fn new(state: SharedState, listener: MonitorListener) -> Self {
        Self { state, listener }
    }

    pub(super) fn publish_sample(&self, sample: Sample, stored: Result<(), StorageError>) {
        replace_slot(&self.state.latest_sample, Some(sample.clone()));

        if let Err(error) = stored {
            self.report_storage_failure(error);
        }
        (self.listener)(MonitorEvent::Sampled(sample));
    }

    pub(super) fn publish_recording(&self, active: Option<Recording>) {
        replace_slot(&self.state.active_recording, active.clone());
        (self.listener)(MonitorEvent::RecordingChanged(active));
    }

    pub(super) fn report_source_failure(&self, error: SourceError) {
        replace_slot(&self.state.latest_sample, None);
        (self.listener)(MonitorEvent::SourceFailed(error));
    }

    pub(super) fn report_processes_failure(&self, error: SourceError) {
        (self.listener)(MonitorEvent::ProcessesFailed(error));
    }

    pub(super) fn report_storage_failure(&self, error: StorageError) {
        (self.listener)(MonitorEvent::StorageFailed(error));
    }
}

// FUNCTIONS:

fn read_slot<T: Clone>(slot: &Mutex<Option<T>>) -> Option<T> {
    slot.lock().unwrap_or_else(PoisonError::into_inner).clone()
}

fn replace_slot<T>(slot: &Mutex<Option<T>>, value: Option<T>) {
    *slot.lock().unwrap_or_else(PoisonError::into_inner) = value;
}
