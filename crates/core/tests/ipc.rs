// Больше 15 импортов: все проверки протокола идут через один настоящий сокет.
mod common;

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};

use hwstat_core::ipc::IpcError;
use hwstat_core::ipc::client::send_request;
use hwstat_core::ipc::protocol::{Request, Response};
use hwstat_core::ipc::server::IpcServer;
use hwstat_core::paths::AppPaths;
use hwstat_core::recording::RecordingError;
use tempfile::TempDir;

use crate::common::{create_recording, create_sample};

// TYPES:

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

// CONSTANTS:

const SHORT_TEMP_DIR: &str = "/tmp";
const LOCK_FILE: &str = "hwstat.lock";
const TAKEN_AT_MS: i64 = 1_800_000_000_000;
const OVERSIZED_LINE_BYTES: usize = 64 * 1024 + 1;
const UNSUPPORTED_LINE: &str = "{\"kind\":\"unsupported\"}\n";

// FUNCTIONS:

#[test]
fn returns_the_latest_sample() -> TestResult {
    let (_directory, paths) = create_socket_dir()?;
    let expected = Response::LatestSample {
        sample: Some(create_sample(TAKEN_AT_MS)),
    };
    let _server = start_server(&paths, expected.clone())?;

    let response = send_request(&paths.socket, &Request::LatestSample)?;

    assert_eq!(response, expected);
    Ok(())
}

#[test]
fn answers_without_sample_before_the_first_read() -> TestResult {
    let (_directory, paths) = create_socket_dir()?;
    let _server = start_server(&paths, Response::LatestSample { sample: None })?;

    let response = send_request(&paths.socket, &Request::LatestSample)?;

    assert_eq!(response, Response::LatestSample { sample: None });
    Ok(())
}

#[test]
fn passes_the_recording_name_to_the_app() -> TestResult {
    let (_directory, paths) = create_socket_dir()?;
    let _server = IpcServer::start(&paths.socket, Box::new(answer_recording_request))?;

    for name in [Some("Рендер видео".to_owned()), None] {
        let request = Request::StartRecording { name: name.clone() };

        let response = send_request(&paths.socket, &request)?;

        let recording = create_recording(name);
        assert_eq!(response, Response::RecordingStarted { recording });
    }
    Ok(())
}

#[test]
fn returns_the_stopped_recording() -> TestResult {
    let (_directory, paths) = create_socket_dir()?;
    let _server = IpcServer::start(&paths.socket, Box::new(answer_recording_request))?;

    let response = send_request(&paths.socket, &Request::StopRecording)?;

    let recording = create_recording(None);
    assert_eq!(response, Response::RecordingStopped { recording });
    Ok(())
}

#[test]
fn returns_the_reason_of_a_rejected_recording_request() -> TestResult {
    let errors = [
        RecordingError::NotActive,
        RecordingError::Storage("база недоступна".to_owned()),
    ];

    for error in errors {
        let (_directory, paths) = create_socket_dir()?;
        let expected = Response::RecordingRejected { error };
        let _server = start_server(&paths, expected.clone())?;

        let response = send_request(&paths.socket, &Request::StopRecording)?;

        assert_eq!(response, expected);
    }
    Ok(())
}

#[test]
fn refuses_to_start_next_to_a_running_server() -> TestResult {
    let (_directory, paths) = create_socket_dir()?;
    let _server = start_server(&paths, Response::LatestSample { sample: None })?;

    let second = start_server(&paths, Response::Unsupported);

    assert!(matches!(second, Err(IpcError::AlreadyRunning)));
    let response = send_request(&paths.socket, &Request::LatestSample)?;
    assert_eq!(response, Response::LatestSample { sample: None });
    Ok(())
}

#[test]
fn starts_again_after_the_previous_server_stopped() -> TestResult {
    let (_directory, paths) = create_socket_dir()?;
    drop(start_server(&paths, Response::Unsupported)?);

    let _server = start_server(&paths, Response::LatestSample { sample: None })?;

    let response = send_request(&paths.socket, &Request::LatestSample)?;
    assert_eq!(response, Response::LatestSample { sample: None });
    assert!(paths.data_dir.join(LOCK_FILE).exists());
    Ok(())
}

#[test]
fn refuses_to_start_while_the_instance_lock_is_held() -> TestResult {
    let (_directory, paths) = create_socket_dir()?;
    let lock_file = fs::File::create(paths.data_dir.join(LOCK_FILE))?;
    lock_file.try_lock()?;

    let server = start_server(&paths, Response::Unsupported);

    assert!(matches!(server, Err(IpcError::AlreadyRunning)));
    assert!(!paths.socket.exists());
    Ok(())
}

#[test]
fn replaces_an_abandoned_socket_file() -> TestResult {
    let (_directory, paths) = create_socket_dir()?;
    drop(UnixListener::bind(&paths.socket)?);

    let _server = start_server(&paths, Response::LatestSample { sample: None })?;

    let response = send_request(&paths.socket, &Request::LatestSample)?;
    assert_eq!(response, Response::LatestSample { sample: None });
    Ok(())
}

#[test]
fn restricts_the_socket_to_its_owner_and_removes_it() -> TestResult {
    let (_directory, paths) = create_socket_dir()?;
    let server = start_server(&paths, Response::Unsupported)?;

    let mode = fs::metadata(&paths.socket)?.permissions().mode();
    drop(server);

    assert_eq!(mode & 0o777, 0o600);
    assert!(!paths.socket.exists());
    Ok(())
}

#[test]
fn answers_unsupported_to_invalid_requests() -> TestResult {
    let (_directory, paths) = create_socket_dir()?;
    let _server = start_server(&paths, Response::LatestSample { sample: None })?;
    let oversized = format!("{}\n", " ".repeat(OVERSIZED_LINE_BYTES));

    for line in ["не json\n", "{\"kind\":\"unknown\"}\n", &oversized] {
        assert_eq!(exchange_raw_line(&paths, line)?, UNSUPPORTED_LINE);
    }
    Ok(())
}

#[test]
fn reports_that_the_app_is_not_running() -> TestResult {
    let (_directory, paths) = create_socket_dir()?;

    let without_file = send_request(&paths.socket, &Request::LatestSample);
    drop(UnixListener::bind(&paths.socket)?);
    let abandoned_file = send_request(&paths.socket, &Request::LatestSample);

    assert!(matches!(without_file, Err(IpcError::AppNotRunning)));
    assert!(matches!(abandoned_file, Err(IpcError::AppNotRunning)));
    Ok(())
}

fn create_socket_dir() -> TestResult<(TempDir, AppPaths)> {
    let directory = tempfile::Builder::new().tempdir_in(SHORT_TEMP_DIR)?;
    let paths = AppPaths::in_directory(directory.path().to_path_buf());
    Ok((directory, paths))
}

fn start_server(paths: &AppPaths, response: Response) -> Result<IpcServer, IpcError> {
    IpcServer::start(&paths.socket, Box::new(move |_| response.clone()))
}

fn answer_recording_request(request: Request) -> Response {
    match request {
        Request::StartRecording { name } => Response::RecordingStarted {
            recording: create_recording(name),
        },
        Request::StopRecording => Response::RecordingStopped {
            recording: create_recording(None),
        },
        Request::LatestSample => Response::Unsupported,
    }
}

fn exchange_raw_line(paths: &AppPaths, line: &str) -> TestResult<String> {
    let mut stream = UnixStream::connect(&paths.socket)?;
    let _ = stream.write_all(line.as_bytes());
    let mut answer = String::new();
    BufReader::new(stream).read_line(&mut answer)?;
    Ok(answer)
}
