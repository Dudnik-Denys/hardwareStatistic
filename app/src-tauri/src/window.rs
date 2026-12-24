use std::sync::{Mutex, PoisonError};

use hwstat_core::sample::Sample;
use tauri::{
    AppHandle, Emitter, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent,
};

use crate::startup::AppState;

// CONSTANTS:

const WINDOW_LABEL: &str = "main";
const WINDOW_TITLE: &str = "hwstat";
const WINDOW_WIDTH: f64 = 960.0;
const WINDOW_HEIGHT: f64 = 640.0;
const WINDOW_WIDTH_MIN: f64 = 720.0;
const WINDOW_HEIGHT_MIN: f64 = 480.0;
const SAMPLE_EVENT: &str = "sample";

// FUNCTIONS:

pub(crate) fn open_or_report(app: &AppHandle) {
    if let Err(error) = open_window(app) {
        eprintln!("Не удалось открыть окно: {error}");
    }
}

fn open_window(app: &AppHandle) -> tauri::Result<()> {
    match app.get_webview_window(WINDOW_LABEL) {
        Some(window) => focus_window(&window),
        None => create_window(app),
    }
}

pub(crate) fn send_sample(app: &AppHandle, sample: &Sample) -> tauri::Result<()> {
    match app.get_webview_window(WINDOW_LABEL) {
        Some(window) => window.emit(SAMPLE_EVENT, sample),
        None => Ok(()),
    }
}

fn focus_window(window: &WebviewWindow) -> tauri::Result<()> {
    window.unminimize()?;
    window.show()?;
    window.set_focus()
}

fn create_window(app: &AppHandle) -> tauri::Result<()> {
    let window = WebviewWindowBuilder::new(app, WINDOW_LABEL, WebviewUrl::default())
        .title(WINDOW_TITLE)
        .inner_size(WINDOW_WIDTH, WINDOW_HEIGHT)
        .min_inner_size(WINDOW_WIDTH_MIN, WINDOW_HEIGHT_MIN)
        .build()?;
    hold_live_viewer(app, &window);
    focus_window(&window)
}

fn hold_live_viewer(app: &AppHandle, window: &WebviewWindow) {
    let viewer = Mutex::new(Some(app.state::<AppState>().monitor.watch_live()));
    window.on_window_event(move |event| {
        if matches!(event, WindowEvent::Destroyed) {
            viewer.lock().unwrap_or_else(PoisonError::into_inner).take();
        }
    });
}
