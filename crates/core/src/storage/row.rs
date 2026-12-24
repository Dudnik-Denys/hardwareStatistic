use std::iter;

use rusqlite::Row;

use crate::sample::{Metrics, Sample};

// TYPES:

struct Codec<T> {
    encode: fn(T) -> Option<i64>,
    decode: fn(i64) -> Option<T>,
}

struct Column {
    name: &'static str,
    encode: fn(&Metrics) -> Option<i64>,
    decode: fn(&mut Metrics, Option<i64>),
}

// CONSTANTS:

const TIME_COLUMN: &str = "taken_at_ms";

const CENTI: Codec<f32> = Codec {
    encode: |value| scale_up(value, 100.0),
    decode: |stored| scale_down(stored, 100.0),
};
const MILLI: Codec<f32> = Codec {
    encode: |value| scale_up(value, 1000.0),
    decode: |stored| scale_down(stored, 1000.0),
};
const BYTES: Codec<u64> = Codec {
    encode: |value| i64::try_from(value).ok(),
    decode: |stored| u64::try_from(stored).ok(),
};
const MEGAHERTZ: Codec<u32> = Codec {
    encode: |value| Some(i64::from(value)),
    decode: |stored| u32::try_from(stored).ok(),
};
const WHOLE_PERCENT: Codec<u8> = Codec {
    encode: |value| Some(i64::from(value)),
    decode: |stored| u8::try_from(stored).ok(),
};
const FLAG: Codec<bool> = Codec {
    encode: |value| Some(i64::from(value)),
    decode: |stored| Some(stored != 0),
};

macro_rules! column {
    ($name:literal, $group:ident.$field:ident, $codec:ident) => {
        Column {
            name: $name,
            encode: |metrics| metrics.$group.$field.and_then($codec.encode),
            decode: |metrics, stored| metrics.$group.$field = stored.and_then($codec.decode),
        }
    };
}

const COLUMNS: &[Column] = &[
    column!("cpu_load_centipercent", cpu.load_percent, CENTI),
    column!("cpu_frequency_mhz", cpu.frequency_mhz, MEGAHERTZ),
    column!("cpu_power_milliwatts", cpu.power_watts, MILLI),
    column!(
        "cpu_temperature_centicelsius",
        cpu.temperature_celsius,
        CENTI
    ),
    column!("gpu_load_centipercent", gpu.load_percent, CENTI),
    column!("gpu_frequency_mhz", gpu.frequency_mhz, MEGAHERTZ),
    column!("gpu_power_milliwatts", gpu.power_watts, MILLI),
    column!(
        "gpu_temperature_centicelsius",
        gpu.temperature_celsius,
        CENTI
    ),
    column!("gpu_memory_bytes", gpu.memory_bytes, BYTES),
    column!("memory_used_bytes", memory.used_bytes, BYTES),
    column!("memory_total_bytes", memory.total_bytes, BYTES),
    column!("swap_used_bytes", memory.swap_used_bytes, BYTES),
    column!(
        "memory_pressure_percent",
        memory.pressure_percent,
        WHOLE_PERCENT
    ),
    column!("neural_engine_milliwatts", power.neural_engine_watts, MILLI),
    column!("chip_milliwatts", power.chip_watts, MILLI),
    column!("system_milliwatts", power.system_watts, MILLI),
    column!("disk_read_bytes", traffic.disk_read_bytes, BYTES),
    column!("disk_written_bytes", traffic.disk_written_bytes, BYTES),
    column!(
        "network_received_bytes",
        traffic.network_received_bytes,
        BYTES
    ),
    column!("network_sent_bytes", traffic.network_sent_bytes, BYTES),
    column!(
        "battery_charge_percent",
        battery.charge_percent,
        WHOLE_PERCENT
    ),
    column!("battery_is_charging", battery.is_charging, FLAG),
    column!("battery_is_plugged", battery.is_plugged, FLAG),
];

// FUNCTIONS:

pub(super) fn list_column_names() -> Vec<&'static str> {
    iter::once(TIME_COLUMN).chain(list_metric_names()).collect()
}

pub(super) fn list_metric_names() -> Vec<&'static str> {
    COLUMNS.iter().map(|column| column.name).collect()
}

pub(super) fn encode_sample(sample: &Sample) -> Vec<Option<i64>> {
    let stored_metrics = COLUMNS
        .iter()
        .map(|column| (column.encode)(&sample.metrics));
    iter::once(Some(sample.taken_at_ms))
        .chain(stored_metrics)
        .collect()
}

pub(super) fn decode_row(row: &Row<'_>) -> rusqlite::Result<Sample> {
    Ok(Sample {
        taken_at_ms: row.get(0)?,
        metrics: decode_metrics(row, 1)?,
    })
}

pub(super) fn decode_metrics(row: &Row<'_>, first_index: usize) -> rusqlite::Result<Metrics> {
    let mut metrics = Metrics::default();
    for (index, column) in (first_index..).zip(COLUMNS) {
        (column.decode)(&mut metrics, row.get(index)?);
    }
    Ok(metrics)
}

pub(super) fn encode_load(percent: f32) -> Option<i64> {
    (CENTI.encode)(percent)
}

pub(super) fn decode_load(stored: i64) -> Option<f32> {
    (CENTI.decode)(stored)
}

pub(super) fn encode_bytes(bytes: u64) -> Option<i64> {
    (BYTES.encode)(bytes)
}

fn scale_up(value: f32, factor: f64) -> Option<i64> {
    value
        .is_finite()
        .then(|| (f64::from(value) * factor).round() as i64)
}

fn scale_down(stored: i64, factor: f64) -> Option<f32> {
    Some((stored as f64 / factor) as f32)
}
