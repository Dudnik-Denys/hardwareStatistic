use rusqlite::{OptionalExtension, Row};

use crate::settings::{AutoStop, Settings};

use super::{Database, StorageError};

// STRUCTS:

impl Database {
    pub fn read_settings(&self) -> Result<Settings, StorageError> {
        let stored = self.connection.query_row(
            "SELECT auto_stop_enabled, auto_stop_hours FROM settings WHERE id = 1",
            [],
            decode_settings,
        );
        Ok(stored.optional()?.unwrap_or_default())
    }

    pub fn save_settings(&self, settings: &Settings) -> Result<(), StorageError> {
        self.connection.execute(
            "INSERT INTO settings (id, auto_stop_enabled, auto_stop_hours) VALUES (1, ?1, ?2)
             ON CONFLICT (id) DO UPDATE SET auto_stop_enabled = ?1, auto_stop_hours = ?2",
            (settings.auto_stop.is_enabled, settings.auto_stop.hours),
        )?;
        Ok(())
    }
}

// FUNCTIONS:

fn decode_settings(row: &Row<'_>) -> rusqlite::Result<Settings> {
    Ok(Settings {
        auto_stop: AutoStop {
            is_enabled: row.get(0)?,
            hours: row.get(1)?,
        },
    })
}
