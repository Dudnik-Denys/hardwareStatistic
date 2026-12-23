#[cfg(test)]
mod tests;

use hwstat_core::sample::Sample;
use tauri::AppHandle;
use tauri::menu::{Menu, MenuEvent, MenuItem};
use tauri::tray::TrayIconBuilder;

use crate::window;

// CONSTANTS:

const TRAY_ID: &str = "main";
const OPEN_ITEM_ID: &str = "open";
const QUIT_ITEM_ID: &str = "quit";
const OPEN_ITEM_TITLE: &str = "Открыть hwstat";
const QUIT_ITEM_TITLE: &str = "Выйти";
const NO_VALUE: &str = "–";

// FUNCTIONS:

pub(crate) fn create_tray(app: &AppHandle) -> tauri::Result<()> {
    TrayIconBuilder::with_id(TRAY_ID)
        .title(format_title(None))
        .menu(&build_menu(app)?)
        .on_menu_event(|app, event| handle_menu_event(app, &event))
        .build(app)?;
    Ok(())
}

pub(crate) fn show_sample(app: &AppHandle, sample: Option<&Sample>) -> tauri::Result<()> {
    match app.tray_by_id(TRAY_ID) {
        Some(tray) => tray.set_title(Some(format_title(sample))),
        None => Ok(()),
    }
}

fn build_menu(app: &AppHandle) -> tauri::Result<Menu<tauri::Wry>> {
    let open_item = MenuItem::with_id(app, OPEN_ITEM_ID, OPEN_ITEM_TITLE, true, None::<&str>)?;
    let quit_item = MenuItem::with_id(app, QUIT_ITEM_ID, QUIT_ITEM_TITLE, true, None::<&str>)?;
    Menu::with_items(app, &[&open_item, &quit_item])
}

fn handle_menu_event(app: &AppHandle, event: &MenuEvent) {
    match event.id().as_ref() {
        OPEN_ITEM_ID => open_main_window(app),
        QUIT_ITEM_ID => app.exit(0),
        _ => {}
    }
}

fn open_main_window(app: &AppHandle) {
    if let Err(error) = window::open_window(app) {
        eprintln!("Не удалось открыть окно: {error}");
    }
}

fn format_title(sample: Option<&Sample>) -> String {
    let cpu = sample.map(|sample| &sample.metrics.cpu);
    let load = format_whole(cpu.and_then(|cpu| cpu.load_percent));
    let temperature = format_whole(cpu.and_then(|cpu| cpu.temperature_celsius));
    format!("{load}% {temperature}°")
}

fn format_whole(value: Option<f32>) -> String {
    value.map_or_else(|| NO_VALUE.to_owned(), |value| format!("{value:.0}"))
}
