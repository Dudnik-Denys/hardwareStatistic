use std::io;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::{Arc, Mutex, PoisonError};

use hwstat_core::clock::SystemClock;
use hwstat_core::ipc::IpcError;
use hwstat_core::ipc::server::IpcServer;
use hwstat_core::monitor::{Monitor, MonitorDeps, MonitorEvent};
use hwstat_core::paths::{AppPaths, PathError};
use hwstat_core::sources::macos::MacmonSource;
use hwstat_core::sources::ps::PsSource;
use hwstat_core::storage::{Database, StorageError};
use tauri::{ActivationPolicy, AppHandle, Manager, RunEvent};
use thiserror::Error;

use crate::commands::{history, recordings};
use crate::requests::{ClientSlot, create_request_handler};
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
    requested_recording: Mutex<Option<i64>>,
}

impl AppState {
    pub(crate) fn request_recording(&self, recording_id: i64) {
        *self
            .requested_recording
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(recording_id);
    }

    pub(crate) fn take_requested_recording(&self) -> Option<i64> {
        self.requested_recording
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
    }
}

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

fn run_event_loop(deps: ServiceDeps) -> Result<ExitCode, StartupError> {
    let mut app = tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            commands::list_recent_samples,
            commands::latest_sample,
            history::history_details,
            recordings::list_recordings,
            recordings::recording_details,
            recordings::active_recording,
            recordings::start_recording,
            recordings::stop_recording,
            recordings::rename_recording,
            recordings::delete_recording,
            recordings::read_settings,
            recordings::save_settings,
            recordings::take_requested_recording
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
        requested_recording: Mutex::default(),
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
        eprintln!("Не удалось передать событие приложению: {error}");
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
            eprintln!("Ошибка базы: {error}");
            Ok(())
        }
        MonitorEvent::RecordingChanged(active) => tray::show_recording(app, active.as_ref())
            .and_then(|()| window::send_recording(app, active.as_ref())),
    };
    if let Err(error) = outcome {
        eprintln!("Не удалось обновить интерфейс: {error}");
    }
}

fn handle_run_event(app: &AppHandle, event: RunEvent) {
    match event {
        RunEvent::ExitRequested {
            code: None, api, ..
        } => api.prevent_exit(),
        RunEvent::Reopen { .. } => window::open_window_or_log(app),
        RunEvent::Exit => shut_down_monitor(app),
        _ => {}
    }
}

fn shut_down_monitor(app: &AppHandle) {
    if let Some(state) = app.try_state::<AppState>() {
        state.monitor.shutdown();
    }
}
