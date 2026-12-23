use std::error::Error;

use tempfile::TempDir;

use super::*;
use crate::paths::AppPaths;
use crate::sample::Metrics;

// CONSTANTS:

const TAKEN_AT_MS: i64 = 1_800_000_000_000;
const WHOLE_RANGE: TimeRange = TimeRange {
    from_ms: 0,
    to_ms: i64::MAX,
};

// FUNCTIONS:

fn open_database() -> Result<(TempDir, Database), Box<dyn Error>> {
    let directory = TempDir::new()?;
    let paths = AppPaths::in_directory(directory.path().to_path_buf());
    let database = Database::open_writer(&paths.database)?;
    Ok((directory, database))
}

fn read_column(database: &Database, column: &str) -> rusqlite::Result<Option<i64>> {
    let query = format!("SELECT {column} FROM sample");
    database.connection.query_row(&query, [], |row| row.get(0))
}

#[test]
fn stores_fractions_as_scaled_integers() -> Result<(), Box<dyn Error>> {
    let (_directory, database) = open_database()?;
    let mut metrics = Metrics::default();
    metrics.cpu.load_percent = Some(42.567);
    metrics.cpu.power_watts = Some(1.2346);
    metrics.cpu.temperature_celsius = Some(61.004);

    database.insert_sample(&Sample {
        taken_at_ms: TAKEN_AT_MS,
        metrics,
    })?;

    assert_eq!(read_column(&database, "cpu_load_centipercent")?, Some(4257));
    assert_eq!(read_column(&database, "cpu_power_milliwatts")?, Some(1235));
    assert_eq!(
        read_column(&database, "cpu_temperature_centicelsius")?,
        Some(6100)
    );

    let samples = database.list_samples(WHOLE_RANGE)?;
    let restored = &samples[0].metrics.cpu;
    assert_eq!(restored.load_percent, Some(42.57));
    assert_eq!(restored.power_watts, Some(1.235));
    assert_eq!(restored.temperature_celsius, Some(61.0));
    Ok(())
}

#[test]
fn keeps_missing_values_as_null() -> Result<(), Box<dyn Error>> {
    let (_directory, database) = open_database()?;
    let sample = Sample {
        taken_at_ms: TAKEN_AT_MS,
        metrics: Metrics::default(),
    };

    database.insert_sample(&sample)?;

    for column in row::list_column_names().into_iter().skip(1) {
        assert_eq!(read_column(&database, column)?, None, "{column}");
    }
    assert_eq!(database.list_samples(WHOLE_RANGE)?, [sample]);
    Ok(())
}
