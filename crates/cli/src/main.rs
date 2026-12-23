mod output;

use std::process::ExitCode;

use clap::Parser;
use hwstat_core::ipc::IpcError;
use hwstat_core::ipc::client::send_request;
use hwstat_core::ipc::protocol::{Request, Response};
use hwstat_core::paths::{AppPaths, PathError};
use hwstat_core::sample::Sample;
use thiserror::Error;

// TYPES:

#[derive(Parser)]
#[command(name = "hwstat", version, about = "Текущие показатели компьютера")]
struct Arguments {}

#[derive(Debug, Error)]
enum CliError {
    #[error(transparent)]
    Paths(#[from] PathError),
    #[error(transparent)]
    Ipc(#[from] IpcError),
    #[error("приложение не поддерживает этот запрос, обновите его")]
    Unsupported,
}

// CONSTANTS:

const APP_NOT_RUNNING_CODE: u8 = 3;
const APP_NOT_RUNNING_MESSAGE: &str = "Приложение hwstat не запущено";

// FUNCTIONS:

fn main() -> ExitCode {
    Arguments::parse();
    match read_latest_sample() {
        Ok(sample) => {
            println!("{}", output::format_report(sample.as_ref()));
            ExitCode::SUCCESS
        }
        Err(error) => report_failure(&error),
    }
}

fn read_latest_sample() -> Result<Option<Sample>, CliError> {
    let paths = AppPaths::from_environment()?;
    match send_request(&paths.socket, &Request::LatestSample)? {
        Response::LatestSample { sample } => Ok(sample),
        Response::Unsupported => Err(CliError::Unsupported),
    }
}

fn report_failure(error: &CliError) -> ExitCode {
    match error {
        CliError::Ipc(IpcError::AppNotRunning) => {
            eprintln!("{APP_NOT_RUNNING_MESSAGE}");
            ExitCode::from(APP_NOT_RUNNING_CODE)
        }
        _ => {
            eprintln!("Ошибка: {error}");
            ExitCode::FAILURE
        }
    }
}
