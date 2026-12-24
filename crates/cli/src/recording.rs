use chrono::Local;
use clap::Subcommand;
use hwstat_core::clock::{Clock, SystemClock};
use hwstat_core::ipc::IpcError;
use hwstat_core::ipc::protocol::{Request, Response};
use hwstat_core::paths::AppPaths;
use hwstat_core::storage::{Database, StorageError};

use crate::output::{self, report};
use crate::{CliError, request_app};

// TYPES:

#[derive(Subcommand)]
pub enum RecordingCommand {
    #[command(about = "Начать запись")]
    Start {
        #[arg(value_name = "имя")]
        name: Option<String>,
    },
    #[command(about = "Остановить запись и показать отчёт")]
    Stop,
    #[command(about = "Список записей")]
    List,
    #[command(about = "Отчёт о записи")]
    Report {
        #[arg(value_name = "номер")]
        recording_id: Option<i64>,
    },
}

// FUNCTIONS:

pub fn run_recording_command(
    paths: &AppPaths,
    command: RecordingCommand,
) -> Result<String, CliError> {
    match command {
        RecordingCommand::Start { name } => start_recording(paths, name),
        RecordingCommand::Stop => stop_recording(paths),
        RecordingCommand::List => list_recordings(paths),
        RecordingCommand::Report { recording_id } => report_recording(paths, recording_id),
    }
}

fn start_recording(paths: &AppPaths, name: Option<String>) -> Result<String, CliError> {
    match request_app(paths, &Request::StartRecording { name })? {
        Response::RecordingStarted { recording } => {
            Ok(output::format_started_recording(&recording, &Local))
        }
        _ => Err(IpcError::InvalidMessage.into()),
    }
}

fn stop_recording(paths: &AppPaths) -> Result<String, CliError> {
    match request_app(paths, &Request::StopRecording)? {
        Response::RecordingStopped { recording } => {
            let database = Database::open_reader(&paths.database)?;
            format_stored_report(&database, recording.id)
        }
        _ => Err(IpcError::InvalidMessage.into()),
    }
}

fn list_recordings(paths: &AppPaths) -> Result<String, CliError> {
    let recordings = match open_history(paths)? {
        Some(database) => database.list_recordings()?,
        None => Vec::new(),
    };
    Ok(output::format_recording_list(&recordings, &Local))
}

fn report_recording(paths: &AppPaths, requested_id: Option<i64>) -> Result<String, CliError> {
    let Some(database) = open_history(paths)? else {
        return Ok(output::NO_RECORDINGS_MESSAGE.to_owned());
    };

    match find_reported_id(&database, requested_id)? {
        Some(recording_id) => format_stored_report(&database, recording_id),
        None => Ok(output::NO_RECORDINGS_MESSAGE.to_owned()),
    }
}

fn open_history(paths: &AppPaths) -> Result<Option<Database>, StorageError> {
    if !paths.database.exists() {
        return Ok(None);
    }

    Database::open_reader(&paths.database).map(Some)
}

fn find_reported_id(
    database: &Database,
    requested_id: Option<i64>,
) -> Result<Option<i64>, StorageError> {
    match requested_id {
        Some(recording_id) => Ok(Some(recording_id)),
        None => Ok(database
            .find_latest_recording()?
            .map(|recording| recording.id)),
    }
}

fn format_stored_report(database: &Database, recording_id: i64) -> Result<String, CliError> {
    let stored = database.recording_report(recording_id, SystemClock.now_ms())?;
    let found = stored.ok_or(CliError::RecordingNotFound(recording_id))?;
    Ok(report::format_recording_report(&found, &Local))
}
