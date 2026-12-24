#[cfg(test)]
mod tests;

use hwstat_core::monitor::MonitorClient;
use hwstat_core::recording::Recording;
use hwstat_core::sample::Sample;
use tauri::menu::{Menu, MenuEvent, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Manager};

use crate::startup::AppState;
use crate::window;

// TYPES:

struct RecordingMenuItem(MenuItem<tauri::Wry>);

// CONSTANTS:

const TRAY_ID: &str = "main";
const OPEN_ITEM_ID: &str = "open";
const RECORDING_ITEM_ID: &str = "recording";
const QUIT_ITEM_ID: &str = "quit";
const OPEN_ITEM_TITLE: &str = "Открыть Hardware Statistic";
const START_ITEM_TITLE: &str = "Начать запись";
const STOP_ITEM_TITLE: &str = "Остановить запись";
const QUIT_ITEM_TITLE: &str = "Выйти";
const RECORDING_MARK: &str = "● ";
const NO_VALUE: &str = "–";

// FUNCTIONS:

pub(crate) fn create_tray(app: &AppHandle) -> tauri::Result<()> {
    let recording_item = build_item(app, RECORDING_ITEM_ID, START_ITEM_TITLE)?;
    TrayIconBuilder::with_id(TRAY_ID)
        .title(format_title(None, None))
        .menu(&build_menu(app, &recording_item)?)
        .on_menu_event(|app, event| handle_menu_event(app, &event))
        .build(app)?;
    app.manage(RecordingMenuItem(recording_item));
    Ok(())
}

pub(crate) fn show_sample(app: &AppHandle, sample: Option<&Sample>) -> tauri::Result<()> {
    let active = app.state::<AppState>().monitor.client().active_recording();
    show_title(app, format_title(sample, active.as_ref()))
}

pub(crate) fn show_recording(app: &AppHandle, active: Option<&Recording>) -> tauri::Result<()> {
    if let Some(item) = app.try_state::<RecordingMenuItem>() {
        item.0.set_text(choose_recording_title(active))?;
    }
    let sample = app.state::<AppState>().monitor.latest_sample();
    show_title(app, format_title(sample.as_ref(), active))
}

fn build_menu(
    app: &AppHandle,
    recording_item: &MenuItem<tauri::Wry>,
) -> tauri::Result<Menu<tauri::Wry>> {
    let open_item = build_item(app, OPEN_ITEM_ID, OPEN_ITEM_TITLE)?;
    let quit_item = build_item(app, QUIT_ITEM_ID, QUIT_ITEM_TITLE)?;
    Menu::with_items(app, &[&open_item, recording_item, &quit_item])
}

fn build_item(app: &AppHandle, id: &str, title: &str) -> tauri::Result<MenuItem<tauri::Wry>> {
    MenuItem::with_id(app, id, title, true, None::<&str>)
}

fn handle_menu_event(app: &AppHandle, event: &MenuEvent) {
    match event.id().as_ref() {
        OPEN_ITEM_ID => window::open_window_or_log(app),
        RECORDING_ITEM_ID => toggle_recording(app),
        QUIT_ITEM_ID => app.exit(0),
        _ => {}
    }
}

fn toggle_recording(app: &AppHandle) {
    let client = app.state::<AppState>().monitor.client();

    match client.active_recording() {
        Some(_) => stop_recording_from_menu(app.clone(), client),
        None => start_recording_from_menu(client),
    }
}

fn start_recording_from_menu(client: MonitorClient) {
    tauri::async_runtime::spawn_blocking(move || {
        if let Err(error) = client.start_recording(None) {
            eprintln!("Начало записи: {error}");
        }
    });
}

fn stop_recording_from_menu(app: AppHandle, client: MonitorClient) {
    tauri::async_runtime::spawn_blocking(move || match client.stop_recording() {
        Ok(recording) => request_report(&app, recording.id),
        Err(error) => eprintln!("Остановка записи: {error}"),
    });
}

fn request_report(app: &AppHandle, recording_id: i64) {
    let main_app = app.clone();
    let shown = app.run_on_main_thread(move || window::open_report(&main_app, recording_id));

    if let Err(error) = shown {
        eprintln!("Не удалось показать отчёт: {error}");
    }
}

fn show_title(app: &AppHandle, title: String) -> tauri::Result<()> {
    match app.tray_by_id(TRAY_ID) {
        Some(tray) => tray.set_title(Some(title)),
        None => Ok(()),
    }
}

fn choose_recording_title(active: Option<&Recording>) -> &'static str {
    match active {
        Some(_) => STOP_ITEM_TITLE,
        None => START_ITEM_TITLE,
    }
}

fn format_title(sample: Option<&Sample>, active: Option<&Recording>) -> String {
    let cpu = sample.map(|sample| &sample.metrics.cpu);
    let load = format_whole(cpu.and_then(|cpu| cpu.load_percent));
    let temperature = format_whole(cpu.and_then(|cpu| cpu.temperature_celsius));
    let mark = active.map_or("", |_| RECORDING_MARK);
    format!("{mark}{load}% {temperature}°")
}

fn format_whole(value: Option<f32>) -> String {
    value.map_or_else(|| NO_VALUE.to_owned(), |value| format!("{value:.0}"))
}
