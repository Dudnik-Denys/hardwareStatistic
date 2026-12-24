use crate::recording::{Recording, RecordingError, RecordingName};
use crate::storage::StorageError;

use super::super::client::RecordingCommand;
use super::SamplingLoop;

// STRUCTS:

impl SamplingLoop {
    pub(super) fn handle_command(&mut self, command: RecordingCommand) {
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

    pub(super) fn close_interrupted(&mut self) {
        let finished = self.recorder.close_interrupted(self.clock.now_ms());
        self.publish_finished_recording(finished);
    }

    pub(super) fn finish_expired(&mut self, now_ms: i64) {
        let finished = self.recorder.finish_expired(now_ms);
        self.publish_finished_recording(finished);
    }

    pub(super) fn finish_on_quit(&mut self) {
        let finished = self.recorder.finish_on_quit(self.clock.now_ms());
        self.publish_finished_recording(finished);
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
