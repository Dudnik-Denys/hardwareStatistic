use hwstat_core::clock::{Clock, SystemClock};
use hwstat_core::history::{HistoryDetails, HistoryRange};
use hwstat_core::storage::Database;
use tauri::State;

use super::CommandError;
use crate::startup::AppState;

// FUNCTIONS:

#[tauri::command(async)]
pub(crate) fn history_details(
    state: State<'_, AppState>,
    range: HistoryRange,
) -> Result<HistoryDetails, CommandError> {
    let database = Database::open_reader(&state.database_path)?;
    Ok(database.history_details(range, SystemClock.now_ms())?)
}
