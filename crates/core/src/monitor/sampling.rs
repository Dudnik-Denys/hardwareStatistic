use std::sync::mpsc;

use crate::clock::Clock;
use crate::recording::{Recording, RecordingError, RecordingName};
use crate::sample::Sample;
use crate::source::MetricSource;
use crate::storage::StorageError;

use super::MonitorDeps;
use super::client::{MonitorCommand, MonitorPublisher, RecordingCommand, SharedState};
use super::recorder::Recorder;
use super::schedule::SampleSchedule;

// STRUCTS:

pub(super) struct SamplingLoop {
    source: Box<dyn MetricSource>,
    clock: Box<dyn Clock>,
    recorder: Recorder,
    publisher: MonitorPublisher,
    schedule: SampleSchedule,
}

impl SamplingLoop {
    pub(super) fn new(deps: MonitorDeps, state: SharedState) -> Self {
        Self {
            source: (deps.source_factory)(),
            clock: deps.clock,
            recorder: Recorder::new(deps.database, deps.process_source),
            publisher: MonitorPublisher::new(state, deps.listener),
            schedule: SampleSchedule::default(),
        }
    }

    pub(super) fn run(mut self, commands: &mpsc::Receiver<MonitorCommand>) {
        self.close_interrupted();
        loop {
            let wait = self.schedule.wait_from(self.clock.now_ms());
            match commands.recv_timeout(wait) {
                Ok(MonitorCommand::ViewerAdded) => self.schedule.add_viewer(),
                Ok(MonitorCommand::ViewerRemoved) => self.schedule.remove_viewer(),
                Ok(MonitorCommand::Recording(command)) => self.handle_command(command),
                Err(mpsc::RecvTimeoutError::Timeout) => self.take_sample(),
                Ok(MonitorCommand::Stopped) | Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
        }
        self.finish_on_quit();
    }

    fn handle_command(&mut self, command: RecordingCommand) {
        match command {
            RecordingCommand::Start { name, reply } => {
                let _ = reply.send(self.start_recording(name));
            }
            RecordingCommand::Stop { reply } => {
                let _ = reply.send(self.stop_recording());
            }
            RecordingCommand::Rename {
                recording_id,
                name,
                reply,
            } => {
                let _ = reply.send(self.rename_recording(recording_id, name));
            }
            RecordingCommand::Delete {
                recording_id,
                reply,
            } => {
                let _ = reply.send(self.recorder.delete_recording(recording_id));
            }
            RecordingCommand::SaveSettings { settings, reply } => {
                let saved = self.recorder.save_settings(&settings);
                self.finish_expired(self.clock.now_ms());
                let _ = reply.send(saved);
            }
        }
    }

    fn start_recording(
        &mut self,
        name: Option<RecordingName>,
    ) -> Result<Recording, RecordingError> {
        self.recorder.ensure_no_active_recording()?;

        let now_ms = self.clock.now_ms();
        let _ = self.source.read_metrics();
        self.reset_process_baseline(now_ms);
        let recording = self.recorder.start_recording(name.as_ref(), now_ms)?;
        self.publish_recording();
        self.schedule.mark_read(now_ms);
        Ok(recording)
    }

    fn stop_recording(&mut self) -> Result<Recording, RecordingError> {
        let recording = self.recorder.stop_recording(self.clock.now_ms())?;
        self.publish_recording();
        Ok(recording)
    }

    fn rename_recording(
        &mut self,
        recording_id: i64,
        name: Option<RecordingName>,
    ) -> Result<Recording, RecordingError> {
        let renamed = self
            .recorder
            .rename_recording(recording_id, name.as_ref())?;
        if renamed.is_active() {
            self.publish_recording();
        }
        Ok(renamed)
    }

    fn take_sample(&mut self) {
        let now_ms = self.clock.now_ms();
        let is_stale = self.schedule.is_after_gap(now_ms);
        self.finish_expired(now_ms);
        self.schedule.mark_read(now_ms);
        let reading = self.source.read_metrics();

        if is_stale && self.recorder.active_recording().is_some() {
            self.reset_process_baseline(now_ms);
        }

        match reading {
            Ok(_) if is_stale => {}
            Ok(metrics) => self.publish_sample(Sample {
                taken_at_ms: now_ms,
                metrics,
            }),
            Err(error) => self.publisher.report_source_failure(error),
        }
    }

    fn publish_sample(&mut self, sample: Sample) {
        let measured = self.recorder.measure_processes(sample.taken_at_ms);
        let processes = measured.unwrap_or_else(|error| {
            self.publisher.report_processes_failure(error);
            Vec::new()
        });
        let stored = self.recorder.store_snapshot(&sample, &processes);
        self.publisher.publish_sample(sample, stored);
    }

    fn reset_process_baseline(&mut self, now_ms: i64) {
        if let Err(error) = self.recorder.set_process_baseline(now_ms) {
            self.publisher.report_processes_failure(error);
        }
    }

    fn close_interrupted(&mut self) {
        let finished = self.recorder.close_interrupted(self.clock.now_ms());
        self.publish_finished_recording(finished);
    }

    fn finish_expired(&mut self, now_ms: i64) {
        let finished = self.recorder.finish_expired(now_ms);
        self.publish_finished_recording(finished);
    }

    fn finish_on_quit(&mut self) {
        let finished = self.recorder.finish_on_quit(self.clock.now_ms());
        self.publish_finished_recording(finished);
    }

    fn publish_finished_recording(&mut self, finished: Result<Option<Recording>, StorageError>) {
        match finished {
            Ok(Some(_)) => self.publish_recording(),
            Ok(None) => {}
            Err(error) => self.publisher.report_storage_failure(error),
        }
    }

    fn publish_recording(&mut self) {
        let active = self.recorder.active_recording().cloned();
        self.schedule.set_recording(active.is_some());
        self.publisher.publish_recording(active);
    }
}
