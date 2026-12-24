// Каждый тестовый crate берёт только часть общих помощников.
#![allow(dead_code)]

use std::process::{Command, Output};
use std::sync::mpsc;

use hwstat_core::ipc::protocol::{Request, Response};
use hwstat_core::ipc::server::IpcServer;
use hwstat_core::paths::AppPaths;
use hwstat_core::process::ProcessUsage;
use hwstat_core::recording::{EndReason, Recording, RecordingName};
use hwstat_core::sample::{Metrics, Sample};
use hwstat_core::storage::Database;
use tempfile::TempDir;

// TYPES:

pub type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

// CONSTANTS:

pub const RECORDING_NAME: &str = "Рендер видео";
pub const FIRST_START_MS: i64 = 1_700_000_000_000;
pub const SECOND_START_MS: i64 = FIRST_START_MS + 60_000;

const SHORT_TEMP_DIR: &str = "/tmp";
const TIME_ZONE: &str = "UTC";
const RECORDED_LOADS: [(i64, f32); 2] = [(1000, 40.0), (2000, 60.0)];
const PROCESS_NAME: &str = "Final Cut Pro";
const PROCESS_MEMORY_BYTES: u64 = 1_073_741_824;

// FUNCTIONS:

pub fn create_data_dir() -> TestResult<(TempDir, AppPaths)> {
    let directory = tempfile::Builder::new().tempdir_in(SHORT_TEMP_DIR)?;
    let paths = AppPaths::in_directory(directory.path().to_path_buf());
    Ok((directory, paths))
}

pub fn start_server(paths: &AppPaths, response: Response) -> TestResult<IpcServer> {
    let (server, _) = start_observed_server(paths, response)?;
    Ok(server)
}

pub fn start_observed_server(
    paths: &AppPaths,
    response: Response,
) -> TestResult<(IpcServer, mpsc::Receiver<Request>)> {
    let (sender, requests) = mpsc::channel();
    let handler = Box::new(move |request| {
        let _ = sender.send(request);
        response.clone()
    });
    let server = IpcServer::start(&paths.socket, handler)?;
    Ok((server, requests))
}

pub fn run_hwstat(paths: &AppPaths, arguments: &[&str]) -> TestResult<Output> {
    let output = Command::new(env!("CARGO_BIN_EXE_hwstat"))
        .args(arguments)
        .env("HWSTAT_DATA_DIR", &paths.data_dir)
        .env("TZ", TIME_ZONE)
        .output()?;
    Ok(output)
}

pub fn create_recording(name: Option<&str>) -> Recording {
    Recording {
        id: 5,
        name: name.map(str::to_owned),
        started_at_ms: FIRST_START_MS,
        ended_at_ms: None,
        end_reason: None,
    }
}

pub fn write_finished_recording(paths: &AppPaths) -> TestResult<Recording> {
    let database = Database::open_writer(&paths.database)?;
    let name = RecordingName::parse(RECORDING_NAME)?;
    let recording = database.insert_recording(name.as_ref(), FIRST_START_MS)?;

    let mut ended_at_ms = FIRST_START_MS;
    for (offset_ms, load_percent) in RECORDED_LOADS {
        ended_at_ms = FIRST_START_MS + offset_ms;
        let sample = create_loaded_sample(ended_at_ms, load_percent);
        database.insert_snapshot(&sample, &[create_process_usage(load_percent)])?;
    }
    Ok(database.finish_recording(recording.id, ended_at_ms, EndReason::Stopped)?)
}

pub fn write_active_recording(paths: &AppPaths) -> TestResult<Recording> {
    let database = Database::open_writer(&paths.database)?;
    Ok(database.insert_recording(None, SECOND_START_MS)?)
}

fn create_loaded_sample(taken_at_ms: i64, load_percent: f32) -> Sample {
    let mut metrics = Metrics::default();
    metrics.cpu.load_percent = Some(load_percent);
    Sample {
        taken_at_ms,
        metrics,
    }
}

fn create_process_usage(load_percent: f32) -> ProcessUsage {
    ProcessUsage {
        name: PROCESS_NAME.to_owned(),
        load_percent,
        memory_bytes: PROCESS_MEMORY_BYTES,
    }
}
