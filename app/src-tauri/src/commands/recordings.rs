use hwstat_core::clock::{Clock, SystemClock};
use hwstat_core::recording::{Recording, RecordingError, RecordingName};
use hwstat_core::report::RecordingDetails;
use hwstat_core::settings::Settings;
use hwstat_core::storage::Database;
use tauri::State;

use super::CommandError;
use crate::startup::AppState;

// FUNCTIONS:

#[tauri::command(async)]
pub(crate) fn list_recordings(state: State<'_, AppState>) -> Result<Vec<Recording>, CommandError> {
    let database = Database::open_reader(&state.database_path)?;
    Ok(database.list_recordings()?)
}

#[tauri::command(async)]
pub(crate) fn recording_details(
    state: State<'_, AppState>,
    id: i64,
) -> Result<RecordingDetails, CommandError> {
    let database = Database::open_reader(&state.database_path)?;
    let details = database.recording_details(id, SystemClock.now_ms())?;
    Ok(details.ok_or(RecordingError::NotFound)?)
}

#[tauri::command(async)]
pub(crate) fn active_recording(state: State<'_, AppState>) -> Option<Recording> {
    state.monitor.client().active_recording()
}

#[tauri::command(async)]
pub(crate) fn start_recording(
    state: State<'_, AppState>,
    name: Option<String>,
) -> Result<Recording, CommandError> {
    let name = parse_recording_name(name.as_deref())?;
    Ok(state.monitor.client().start_recording(name)?)
}

#[tauri::command(async)]
pub(crate) fn stop_recording(state: State<'_, AppState>) -> Result<Recording, CommandError> {
    Ok(state.monitor.client().stop_recording()?)
}

#[tauri::command(async)]
pub(crate) fn rename_recording(
    state: State<'_, AppState>,
    id: i64,
    name: Option<String>,
) -> Result<Recording, CommandError> {
    let name = parse_recording_name(name.as_deref())?;
    Ok(state.monitor.client().rename_recording(id, name)?)
}

#[tauri::command(async)]
pub(crate) fn delete_recording(state: State<'_, AppState>, id: i64) -> Result<(), CommandError> {
    Ok(state.monitor.client().delete_recording(id)?)
}

#[tauri::command(async)]
pub(crate) fn read_settings(state: State<'_, AppState>) -> Result<Settings, CommandError> {
    let database = Database::open_reader(&state.database_path)?;
    Ok(database.read_settings()?)
}

#[tauri::command(async)]
pub(crate) fn save_settings(
    state: State<'_, AppState>,
    settings: Settings,
) -> Result<(), CommandError> {
    Ok(state.monitor.client().save_settings(settings)?)
}

#[tauri::command(async)]
pub(crate) fn take_requested_recording(state: State<'_, AppState>) -> Option<i64> {
    state.take_requested_recording()
}

pub(crate) fn parse_recording_name(
    name: Option<&str>,
) -> Result<Option<RecordingName>, RecordingError> {
    Ok(name.map(RecordingName::parse).transpose()?.flatten())
}
