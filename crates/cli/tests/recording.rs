mod common;

use hwstat_core::ipc::protocol::{Request, Response};
use hwstat_core::recording::RecordingError;

use crate::common::{
    RECORDING_NAME, TestResult, create_data_dir, create_recording, run_hwstat,
    start_observed_server, start_server, write_active_recording, write_finished_recording,
};

// CONSTANTS:

const SUCCESS_CODE: i32 = 0;
const FAILURE_CODE: i32 = 1;
const APP_NOT_RUNNING_CODE: i32 = 3;
const NO_RECORDINGS_LINE: &str = "Записей ещё нет\n";

// FUNCTIONS:

#[test]
fn starts_a_named_recording() -> TestResult {
    let (_directory, paths) = create_data_dir()?;
    let recording = create_recording(Some(RECORDING_NAME));
    let response = Response::RecordingStarted { recording };
    let (_server, requests) = start_observed_server(&paths, response)?;

    let output = run_hwstat(&paths, &["rec", "start", RECORDING_NAME])?;

    let name = Some(RECORDING_NAME.to_owned());
    assert_eq!(requests.try_recv()?, Request::StartRecording { name });
    assert!(output.status.success());
    assert_eq!(
        String::from_utf8(output.stdout)?,
        "Запись № 5 началась: Рендер видео\n"
    );
    Ok(())
}

#[test]
fn starts_a_recording_named_by_its_start_time() -> TestResult {
    let (_directory, paths) = create_data_dir()?;
    let recording = create_recording(None);
    let response = Response::RecordingStarted { recording };
    let (_server, requests) = start_observed_server(&paths, response)?;

    let output = run_hwstat(&paths, &["rec", "start"])?;

    assert_eq!(requests.try_recv()?, Request::StartRecording { name: None });
    assert_eq!(
        String::from_utf8(output.stdout)?,
        "Запись № 5 началась: 14 ноября 2023, 22:13\n"
    );
    Ok(())
}

#[test]
fn prints_the_report_of_the_stopped_recording() -> TestResult {
    let (_directory, paths) = create_data_dir()?;
    let recording = write_finished_recording(&paths)?;
    let response = Response::RecordingStopped { recording };
    let (_server, requests) = start_observed_server(&paths, response)?;

    let output = run_hwstat(&paths, &["rec", "stop"])?;

    let printed = String::from_utf8(output.stdout)?;
    assert_eq!(requests.try_recv()?, Request::StopRecording);
    assert!(output.status.success());
    assert!(printed.starts_with("Запись № 1: Рендер видео\nНачало: 14 ноября 2023, 22:13\n"));
    assert!(printed.contains("Длительность: 2 с"));
    assert!(printed.contains("40 %         50 %         60 %"));
    assert!(printed.contains("Процессы по загрузке, % одного ядра"));
    assert!(printed.contains("Final Cut Pro"));
    Ok(())
}

#[test]
fn exits_with_code_1_when_the_app_rejects_the_command() -> TestResult {
    let (_directory, paths) = create_data_dir()?;
    let error = RecordingError::AlreadyActive;
    let _server = start_server(&paths, Response::RecordingRejected { error })?;

    let output = run_hwstat(&paths, &["rec", "start"])?;

    assert_eq!(output.status.code(), Some(FAILURE_CODE));
    assert_eq!(
        String::from_utf8(output.stderr)?,
        "Ошибка: запись уже идёт\n"
    );
    assert!(output.stdout.is_empty());
    Ok(())
}

#[test]
fn exits_with_code_3_on_start_and_stop_without_the_app() -> TestResult {
    let (_directory, paths) = create_data_dir()?;

    for action in ["start", "stop"] {
        let output = run_hwstat(&paths, &["rec", action])?;

        assert_eq!(output.status.code(), Some(APP_NOT_RUNNING_CODE));
        assert!(output.stdout.is_empty());
    }
    Ok(())
}

#[test]
fn lists_recordings_without_the_app() -> TestResult {
    let (_directory, paths) = create_data_dir()?;
    write_finished_recording(&paths)?;
    write_active_recording(&paths)?;

    let output = run_hwstat(&paths, &["rec", "list"])?;

    let printed = String::from_utf8(output.stdout)?;
    let lines: Vec<&str> = printed.lines().skip(1).collect();
    assert!(output.status.success());
    assert_eq!(lines.len(), 2);
    assert!(lines[0].starts_with("2     14 ноября 2023, 22:14"));
    assert!(lines[0].ends_with("идёт"));
    assert!(lines[1].starts_with("1     Рендер видео"));
    assert!(lines[1].ends_with("2 с"));
    Ok(())
}

#[test]
fn reports_the_latest_or_the_requested_recording_without_the_app() -> TestResult {
    let (_directory, paths) = create_data_dir()?;
    write_finished_recording(&paths)?;
    write_active_recording(&paths)?;

    let latest = run_hwstat(&paths, &["rec", "report"])?;
    let requested = run_hwstat(&paths, &["rec", "report", "1"])?;

    let latest_printed = String::from_utf8(latest.stdout)?;
    let requested_printed = String::from_utf8(requested.stdout)?;
    assert!(latest_printed.starts_with("Запись № 2: 14 ноября 2023, 22:14\n"));
    assert!(requested_printed.starts_with("Запись № 1: Рендер видео\n"));
    Ok(())
}

#[test]
fn says_that_there_are_no_recordings_without_a_database() -> TestResult {
    let (_directory, paths) = create_data_dir()?;
    let commands: [&[&str]; 3] = [
        &["rec", "list"],
        &["rec", "report"],
        &["rec", "report", "9"],
    ];

    for arguments in commands {
        let output = run_hwstat(&paths, arguments)?;

        assert_eq!(output.status.code(), Some(SUCCESS_CODE));
        assert_eq!(String::from_utf8(output.stdout)?, NO_RECORDINGS_LINE);
    }
    assert!(!paths.database.exists());
    Ok(())
}

#[test]
fn exits_with_code_1_on_an_unknown_recording_number() -> TestResult {
    let (_directory, paths) = create_data_dir()?;
    write_finished_recording(&paths)?;

    let output = run_hwstat(&paths, &["rec", "report", "9"])?;

    assert_eq!(output.status.code(), Some(FAILURE_CODE));
    assert_eq!(String::from_utf8(output.stderr)?, "Запись № 9 не найдена\n");
    Ok(())
}
