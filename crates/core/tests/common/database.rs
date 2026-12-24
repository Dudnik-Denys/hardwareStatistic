use std::path::Path;

use rusqlite::Connection;

// FUNCTIONS:

pub fn list_process_names(path: &Path) -> rusqlite::Result<Vec<String>> {
    let connection = Connection::open(path)?;
    let mut statement = connection.prepare("SELECT name FROM process ORDER BY name")?;
    let names = statement.query_map([], |row| row.get(0))?;
    names.collect()
}
