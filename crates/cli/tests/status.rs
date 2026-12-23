use std::io;
use std::process::{Command, Output};

use hwstat_core::ipc::IpcError;
use hwstat_core::ipc::protocol::Response;
use hwstat_core::ipc::server::IpcServer;
use hwstat_core::paths::AppPaths;
use hwstat_core::sample::{Metrics, Sample};
use tempfile::TempDir;

// TYPES:

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

// CONSTANTS:

const SHORT_TEMP_DIR: &str = "/tmp";
const TAKEN_AT_MS: i64 = 1_800_000_000_000;
const FAILURE_CODE: i32 = 1;
const APP_NOT_RUNNING_CODE: i32 = 3;

// FUNCTIONS:

#[test]
fn prints_values_of_the_latest_sample() -> TestResult {
    let (_directory, paths) = create_data_dir()?;
    let mut metrics = Metrics::default();
    metrics.cpu.load_percent = Some(42.6);
    let sample = Some(Sample {
        taken_at_ms: TAKEN_AT_MS,
        metrics,
    });
    let _server = start_server(&paths, Response::LatestSample { sample })?;

    let output = run_hwstat(&paths)?;

    let printed = String::from_utf8(output.stdout)?;
    assert!(output.status.success());
    assert!(printed.contains("Процессор"));
    assert!(printed.contains("43 %"));
    assert!(!printed.contains("Графика"));
    Ok(())
}

#[test]
fn says_that_there_are_no_samples_yet() -> TestResult {
    let (_directory, paths) = create_data_dir()?;
    let _server = start_server(&paths, Response::LatestSample { sample: None })?;

    let output = run_hwstat(&paths)?;

    let printed = String::from_utf8(output.stdout)?;
    assert!(output.status.success());
    assert_eq!(
        printed,
        "Замеров ещё нет, повторите через несколько секунд\n"
    );
    Ok(())
}

#[test]
fn exits_with_code_3_without_the_app() -> TestResult {
    let (_directory, paths) = create_data_dir()?;

    let output = run_hwstat(&paths)?;

    let printed = String::from_utf8(output.stderr)?;
    assert_eq!(output.status.code(), Some(APP_NOT_RUNNING_CODE));
    assert_eq!(printed, "Приложение hwstat не запущено\n");
    assert!(output.stdout.is_empty());
    Ok(())
}

#[test]
fn exits_with_code_1_on_unsupported_request() -> TestResult {
    let (_directory, paths) = create_data_dir()?;
    let _server = start_server(&paths, Response::Unsupported)?;

    let output = run_hwstat(&paths)?;

    assert_eq!(output.status.code(), Some(FAILURE_CODE));
    assert!(!output.stderr.is_empty());
    Ok(())
}

fn create_data_dir() -> TestResult<(TempDir, AppPaths)> {
    let directory = tempfile::Builder::new().tempdir_in(SHORT_TEMP_DIR)?;
    let paths = AppPaths::in_directory(directory.path().to_path_buf());
    Ok((directory, paths))
}

fn start_server(paths: &AppPaths, response: Response) -> Result<IpcServer, IpcError> {
    IpcServer::start(&paths.socket, Box::new(move |_| response.clone()))
}

fn run_hwstat(paths: &AppPaths) -> io::Result<Output> {
    Command::new(env!("CARGO_BIN_EXE_hwstat"))
        .env("HWSTAT_DATA_DIR", &paths.data_dir)
        .output()
}
