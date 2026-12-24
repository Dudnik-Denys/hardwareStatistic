mod output;
mod recording;

use std::process::ExitCode;

use clap::{Parser, Subcommand};
use hwstat_core::ipc::IpcError;
use hwstat_core::ipc::client::send_request;
use hwstat_core::ipc::protocol::{Request, Response};
use hwstat_core::paths::{AppPaths, PathError};
use hwstat_core::recording::RecordingError;
use hwstat_core::storage::StorageError;
use thiserror::Error;

use crate::recording::RecordingCommand;

// TYPES:

#[derive(Parser)]
#[command(name = "hwstat", version, about = "Текущие показатели компьютера")]
struct Arguments {
    #[command(subcommand)]
    command: Option<CliCommand>,
}

#[derive(Subcommand)]
enum CliCommand {
    #[command(name = "rec", subcommand, about = "Запись сеанса")]
    Recording(RecordingCommand),
}

#[derive(Debug, Error)]
enum CliError {
    #[error(transparent)]
    Paths(#[from] PathError),
    #[error(transparent)]
    Ipc(#[from] IpcError),
    #[error(transparent)]
    Storage(#[from] StorageError),
    #[error(transparent)]
    Rejected(#[from] RecordingError),
    #[error("Запись № {0} не найдена")]
    RecordingNotFound(i64),
    #[error("приложение не поддерживает этот запрос, обновите его")]
    Unsupported,
}

// CONSTANTS:

const APP_NOT_RUNNING_CODE: u8 = 3;
const APP_NOT_RUNNING_MESSAGE: &str = "Приложение hwstat не запущено";

// FUNCTIONS:

fn main() -> ExitCode {
    let arguments = Arguments::parse();
    match run_command(arguments.command) {
        Ok(printed) => {
            println!("{printed}");
            ExitCode::SUCCESS
        }
        Err(error) => report_failure(&error),
    }
}

fn run_command(command: Option<CliCommand>) -> Result<String, CliError> {
    let paths = AppPaths::from_environment()?;
    match command {
        None => read_current_values(&paths),
        Some(CliCommand::Recording(command)) => recording::run_recording_command(&paths, command),
    }
}

fn read_current_values(paths: &AppPaths) -> Result<String, CliError> {
    match request_app(paths, &Request::LatestSample)? {
        Response::LatestSample { sample } => Ok(output::format_report(sample.as_ref())),
        _ => Err(IpcError::InvalidMessage.into()),
    }
}

fn request_app(paths: &AppPaths, request: &Request) -> Result<Response, CliError> {
    match send_request(&paths.socket, request)? {
        Response::Unsupported => Err(CliError::Unsupported),
        Response::RecordingRejected { error } => Err(error.into()),
        response => Ok(response),
    }
}

fn report_failure(error: &CliError) -> ExitCode {
    match error {
        CliError::Ipc(IpcError::AppNotRunning) => {
            eprintln!("{APP_NOT_RUNNING_MESSAGE}");
            ExitCode::from(APP_NOT_RUNNING_CODE)
        }
        CliError::RecordingNotFound(_) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
        _ => {
            eprintln!("Ошибка: {error}");
            ExitCode::FAILURE
        }
    }
}
