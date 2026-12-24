use crate::process::{ProcessSource, ProcessTracker, ProcessUsage};
use crate::recording::{EndReason, Recording, RecordingError, RecordingName};
use crate::sample::Sample;
use crate::settings::Settings;
use crate::source::SourceError;
use crate::storage::{Database, StorageError};

// STRUCTS:

pub(super) struct Recorder {
    database: Database,
    process_source: Box<dyn ProcessSource + Send>,
    tracker: ProcessTracker,
    active: Option<Recording>,
}

impl Recorder {
    pub(super) fn new(database: Database, process_source: Box<dyn ProcessSource + Send>) -> Self {
        Self {
            database,
            process_source,
            tracker: ProcessTracker::default(),
            active: None,
        }
    }

    pub(super) fn ensure_no_active_recording(&self) -> Result<(), RecordingError> {
        match self.active {
            Some(_) => Err(RecordingError::AlreadyActive),
            None => Ok(()),
        }
    }

    pub(super) fn active_recording(&self) -> Option<&Recording> {
        self.active.as_ref()
    }

    pub(super) fn start_recording(
        &mut self,
        name: Option<&RecordingName>,
        now_ms: i64,
    ) -> Result<Recording, RecordingError> {
        let recording = self.database.insert_recording(name, now_ms)?;
        self.active = Some(recording.clone());
        Ok(recording)
    }

    pub(super) fn stop_recording(&mut self, now_ms: i64) -> Result<Recording, RecordingError> {
        self.finish_active(now_ms, EndReason::Stopped)?
            .ok_or(RecordingError::NotActive)
    }

    pub(super) fn finish_on_quit(
        &mut self,
        now_ms: i64,
    ) -> Result<Option<Recording>, StorageError> {
        self.finish_active(now_ms, EndReason::AppQuit)
    }

    pub(super) fn finish_expired(
        &mut self,
        now_ms: i64,
    ) -> Result<Option<Recording>, StorageError> {
        let Some(recording) = &self.active else {
            return Ok(None);
        };

        let elapsed_ms = now_ms.saturating_sub(recording.started_at_ms);
        if !self
            .database
            .read_settings()?
            .auto_stop
            .is_time_up(elapsed_ms)
        {
            return Ok(None);
        }

        let ended_at_ms = self.find_last_sampled_time(recording, now_ms)?;
        self.finish_active(ended_at_ms, EndReason::TimeLimit)
    }

    pub(super) fn close_interrupted(&self, now_ms: i64) -> Result<Option<Recording>, StorageError> {
        let latest = self.database.find_latest_recording()?;
        let Some(recording) = latest.filter(Recording::is_active) else {
            return Ok(None);
        };

        let ended_at_ms = self.find_last_sampled_time(&recording, now_ms)?;
        let closed =
            self.database
                .finish_recording(recording.id, ended_at_ms, EndReason::Interrupted)?;
        Ok(Some(closed))
    }

    pub(super) fn rename_recording(
        &mut self,
        recording_id: i64,
        name: Option<&RecordingName>,
    ) -> Result<Recording, RecordingError> {
        let renamed = self
            .database
            .rename_recording(recording_id, name)?
            .ok_or(RecordingError::NotFound)?;
        if let Some(active) = &mut self.active
            && active.id == renamed.id
        {
            active.name.clone_from(&renamed.name);
        }
        Ok(renamed)
    }

    pub(super) fn delete_recording(&self, recording_id: i64) -> Result<(), RecordingError> {
        let recording = self
            .database
            .find_recording(recording_id)?
            .ok_or(RecordingError::NotFound)?;
        if recording.is_active() {
            return Err(RecordingError::AlreadyActive);
        }

        Ok(self.database.delete_recording(recording_id)?)
    }

    pub(super) fn save_settings(&self, settings: &Settings) -> Result<(), RecordingError> {
        settings.validate()?;
        Ok(self.database.save_settings(settings)?)
    }

    pub(super) fn set_process_baseline(&mut self, now_ms: i64) -> Result<(), SourceError> {
        self.tracker = ProcessTracker::default();
        let readings = self.process_source.read_processes()?;
        self.tracker.set_baseline(&readings, now_ms);
        Ok(())
    }

    pub(super) fn measure_processes(
        &mut self,
        now_ms: i64,
    ) -> Result<Vec<ProcessUsage>, SourceError> {
        if self.active.is_none() {
            return Ok(Vec::new());
        }

        let readings = self.process_source.read_processes()?;
        Ok(self.tracker.measure_usage(&readings, now_ms))
    }

    pub(super) fn store_snapshot(
        &self,
        sample: &Sample,
        processes: &[ProcessUsage],
    ) -> Result<(), StorageError> {
        self.database.insert_snapshot(sample, processes)
    }

    fn finish_active(
        &mut self,
        ended_at_ms: i64,
        reason: EndReason,
    ) -> Result<Option<Recording>, StorageError> {
        let Some(recording) = &self.active else {
            return Ok(None);
        };

        let finished = self
            .database
            .finish_recording(recording.id, ended_at_ms, reason)?;
        self.active = None;
        Ok(Some(finished))
    }

    fn find_last_sampled_time(
        &self,
        recording: &Recording,
        now_ms: i64,
    ) -> Result<i64, StorageError> {
        let range = recording.sample_range(now_ms);
        let last_time = self.database.find_last_sample_time(range)?;
        Ok(last_time.unwrap_or(recording.started_at_ms))
    }
}
