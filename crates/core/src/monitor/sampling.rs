mod recording;

use std::rc::Rc;
use std::sync::mpsc;

use crate::clock::Clock;
use crate::process::{ProcessReading, ProcessSource};
use crate::sample::Sample;
use crate::source::MetricSource;

use super::MonitorDeps;
use super::client::{MonitorCommand, MonitorPublisher, SharedState};
use super::history::HistoryKeeper;
use super::recorder::Recorder;
use super::schedule::SampleSchedule;

// STRUCTS:

pub(super) struct SamplingLoop {
    source: Box<dyn MetricSource>,
    process_source: Box<dyn ProcessSource + Send>,
    clock: Box<dyn Clock>,
    recorder: Recorder,
    history: HistoryKeeper,
    publisher: MonitorPublisher,
    schedule: SampleSchedule,
}

impl SamplingLoop {
    pub(super) fn new(deps: MonitorDeps, state: SharedState) -> Self {
        let database = Rc::new(deps.database);
        Self {
            source: (deps.source_factory)(),
            process_source: deps.process_source,
            clock: deps.clock,
            recorder: Recorder::new(Rc::clone(&database)),
            history: HistoryKeeper::new(database),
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

    fn take_sample(&mut self) {
        let now_ms = self.clock.now_ms();
        let is_stale = self.schedule.is_after_gap(now_ms);
        self.finish_expired(now_ms);
        self.schedule.mark_read(now_ms);
        let reading = self.source.read_metrics();

        if is_stale {
            self.discard_process_baselines(now_ms);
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
        let now_ms = sample.taken_at_ms;
        let is_new_minute = self.history.is_new_minute(now_ms);
        let needs_processes = is_new_minute || self.recorder.active_recording().is_some();
        let readings = needs_processes.then(|| self.read_processes()).flatten();

        self.store_sample(sample, readings.as_deref());
        if is_new_minute {
            self.close_minute(now_ms, readings.as_deref());
        }
    }

    fn store_sample(&mut self, sample: Sample, readings: Option<&[ProcessReading]>) {
        let processes = self
            .recorder
            .measure_processes(readings, sample.taken_at_ms);
        let stored = self.recorder.store_snapshot(&sample, &processes);
        self.publisher.publish_sample(sample, stored);
    }

    fn close_minute(&mut self, now_ms: i64, readings: Option<&[ProcessReading]>) {
        if let Err(error) = self.history.close_minute(now_ms, readings) {
            self.publisher.report_storage_failure(error);
        }
    }

    fn discard_process_baselines(&mut self, now_ms: i64) {
        self.history.reset_process_baseline();
        if self.recorder.active_recording().is_some() {
            self.reset_process_baseline(now_ms);
        }
    }

    fn reset_process_baseline(&mut self, now_ms: i64) {
        let readings = self.read_processes();
        self.recorder
            .set_process_baseline(readings.as_deref(), now_ms);
    }

    fn read_processes(&mut self) -> Option<Vec<ProcessReading>> {
        match self.process_source.read_processes() {
            Ok(readings) => Some(readings),
            Err(error) => {
                self.history.reset_process_baseline();
                self.publisher.report_processes_failure(error);
                None
            }
        }
    }
}
