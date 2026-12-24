use std::io;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::{Arc, OnceLock};

use hwstat_core::clock::SystemClock;
use hwstat_core::ipc::IpcError;
use hwstat_core::ipc::protocol::{Request, RequestHandler, Response};
use hwstat_core::ipc::server::IpcServer;
use hwstat_core::monitor::{Monitor, MonitorClient, MonitorDeps, MonitorEvent};
use hwstat_core::paths::{AppPaths, PathError};
use hwstat_core::recording::{Recording, RecordingError, RecordingName};
use hwstat_core::sources::macos::MacmonSource;
use hwstat_core::sources::ps::PsSource;
use hwstat_core::storage::{Database, StorageError};
use tauri::{ActivationPolicy, AppHandle, Manager, RunEvent};
use thiserror::Error;

use crate::{commands, tray, window};

// TYPES:

#[derive(Debug, Error)]
pub(crate) enum StartupError {
    #[error(transparent)]
    Paths(#[from] PathError),
    #[error("не удалось создать папку данных: {0}")]
    DataDir(#[source] io::Error),
    #[error(transparent)]
    Ipc(#[from] IpcError),
    #[error(transparent)]
    Storage(#[from] StorageError),
    #[error("ошибка приложения: {0}")]
    Tauri(#[from] tauri::Error),
}

pub(crate) struct AppState {
    pub(crate) monitor: Monitor,
    pub(crate) database_path: PathBuf,
}

type ClientSlot = Arc<OnceLock<MonitorClient>>;

struct ServiceDeps {
    database: Database,
    database_path: PathBuf,
    client_slot: ClientSlot,
}

// FUNCTIONS:

pub(crate) fn run_app() -> Result<ExitCode, StartupError> {
    let paths = AppPaths::from_environment()?;
    paths.create_data_dir().map_err(StartupError::DataDir)?;

    let client_slot = ClientSlot::default();
    let handler = create_request_handler(Arc::clone(&client_slot));
    let _server = match IpcServer::start(&paths.socket, handler) {
        Err(IpcError::AlreadyRunning) => return Ok(ExitCode::SUCCESS),
        server => server?,
    };

    let database = Database::open_writer(&paths.database)?;
    run_event_loop(ServiceDeps {
        database,
        database_path: paths.database,
        client_slot,
    })
}

pub(crate) fn report_startup_failure(error: &StartupError) {
    eprintln!("Ошибка запуска hwstat: {error}");
}

fn create_request_handler(client_slot: ClientSlot) -> RequestHandler {
    Box::new(move |request| answer_app_request(client_slot.get(), request))
}

fn answer_app_request(client: Option<&MonitorClient>, request: Request) -> Response {
    match request {
        Request::LatestSample => Response::LatestSample {
            sample: client.and_then(MonitorClient::latest_sample),
        },
        Request::StartRecording { name } => start_named_recording(client, name.as_deref())
            .map_or_else(reject_recording, |recording| Response::RecordingStarted {
                recording,
            }),
        Request::StopRecording => require_client(client)
            .and_then(MonitorClient::stop_recording)
            .map_or_else(reject_recording, |recording| Response::RecordingStopped {
                recording,
            }),
    }
}

fn start_named_recording(
    client: Option<&MonitorClient>,
    name: Option<&str>,
) -> Result<Recording, RecordingError> {
    let name = name.map(RecordingName::parse).transpose()?.flatten();
    require_client(client)?.start_recording(name)
}

fn require_client(client: Option<&MonitorClient>) -> Result<&MonitorClient, RecordingError> {
    client.ok_or(RecordingError::NoReply)
}

fn reject_recording(error: RecordingError) -> Response {
    Response::RecordingRejected { error }
}

fn run_event_loop(deps: ServiceDeps) -> Result<ExitCode, StartupError> {
    let mut app = tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            commands::list_recent_samples,
            commands::latest_sample
        ])
        .setup(move |app| {
            if let Err(error) = start_services(app.handle(), deps) {
                report_startup_failure(&StartupError::from(error));
                app.handle().exit(1);
            }
            Ok(())
        })
        .build(tauri::generate_context!())?;
    app.set_activation_policy(ActivationPolicy::Accessory);
    let exit_code = app.run_return(handle_run_event);
    Ok(u8::try_from(exit_code).map_or(ExitCode::FAILURE, ExitCode::from))
}

fn start_services(app: &AppHandle, deps: ServiceDeps) -> tauri::Result<()> {
    let monitor = start_monitor(app.clone(), deps.database);
    let _ = deps.client_slot.set(monitor.client());
    app.manage(AppState {
        monitor,
        database_path: deps.database_path,
    });
    tray::create_tray(app)
}

fn start_monitor(app: AppHandle, database: Database) -> Monitor {
    Monitor::start(MonitorDeps {
        source_factory: Box::new(|| Box::new(MacmonSource::new())),
        process_source: Box::new(PsSource::new()),
        database,
        clock: Box::new(SystemClock),
        listener: Box::new(move |event| forward_event(&app, event)),
    })
}

fn forward_event(app: &AppHandle, event: MonitorEvent) {
    let main_app = app.clone();
    if let Err(error) = app.run_on_main_thread(move || present_event(&main_app, event)) {
        eprintln!("Не удалось передать замер приложению: {error}");
    }
}

fn present_event(app: &AppHandle, event: MonitorEvent) {
    let outcome = match event {
        MonitorEvent::Sampled(sample) => {
            tray::show_sample(app, Some(&sample)).and_then(|()| window::send_sample(app, &sample))
        }
        MonitorEvent::SourceFailed(error) => {
            eprintln!("Ошибка замера: {error}");
            tray::show_sample(app, None)
        }
        MonitorEvent::ProcessesFailed(error) => {
            eprintln!("Ошибка чтения процессов: {error}");
            Ok(())
        }
        MonitorEvent::StorageFailed(error) => {
            eprintln!("Ошибка записи замера: {error}");
            Ok(())
        }
        MonitorEvent::RecordingChanged(_) => Ok(()),
    };
    if let Err(error) = outcome {
        eprintln!("Не удалось показать замер: {error}");
    }
}

fn handle_run_event(app: &AppHandle, event: RunEvent) {
    match event {
        RunEvent::ExitRequested {
            code: None, api, ..
        } => api.prevent_exit(),
        RunEvent::Reopen { .. } => window::open_or_report(app),
        _ => {}
    }
}
