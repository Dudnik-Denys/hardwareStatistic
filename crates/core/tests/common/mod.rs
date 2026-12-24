// Каждый тестовый crate берёт только часть общих помощников.
#![allow(dead_code)]

pub mod database;
pub mod fakes;
pub mod rig;

use std::io;
use std::path::PathBuf;

use hwstat_core::paths::AppPaths;
use hwstat_core::process::ProcessUsage;
use hwstat_core::recording::Recording;
use hwstat_core::sample::{
    BatteryMetrics, CpuMetrics, GpuMetrics, MemoryMetrics, Metrics, PowerMetrics, Sample,
    TrafficMetrics,
};
use tempfile::TempDir;

// FUNCTIONS:

pub fn create_database_dir() -> io::Result<(TempDir, PathBuf)> {
    let directory = TempDir::new()?;
    let paths = AppPaths::in_directory(directory.path().to_path_buf());
    Ok((directory, paths.database))
}

pub fn create_sample(taken_at_ms: i64) -> Sample {
    Sample {
        taken_at_ms,
        metrics: Metrics {
            cpu: create_cpu_metrics(),
            gpu: create_gpu_metrics(),
            memory: create_memory_metrics(),
            power: create_power_metrics(),
            traffic: create_traffic_metrics(),
            battery: create_battery_metrics(),
        },
    }
}

pub fn create_load_sample(taken_at_ms: i64, load_percent: f32) -> Sample {
    let mut metrics = Metrics::default();
    metrics.cpu.load_percent = Some(load_percent);
    Sample {
        taken_at_ms,
        metrics,
    }
}

pub fn create_process_usage(name: &str, load_percent: f32) -> ProcessUsage {
    ProcessUsage {
        name: name.to_owned(),
        load_percent,
        memory_bytes: 268_435_456,
    }
}

pub fn create_recording(name: Option<String>) -> Recording {
    Recording {
        id: 5,
        name,
        started_at_ms: 1_800_000_000_000,
        ended_at_ms: None,
        end_reason: None,
    }
}

fn create_cpu_metrics() -> CpuMetrics {
    CpuMetrics {
        load_percent: Some(42.5),
        frequency_mhz: Some(3228),
        power_watts: Some(3.125),
        temperature_celsius: Some(61.25),
    }
}

fn create_gpu_metrics() -> GpuMetrics {
    GpuMetrics {
        load_percent: Some(12.25),
        frequency_mhz: Some(1296),
        power_watts: Some(0.0),
        temperature_celsius: Some(48.5),
        memory_bytes: Some(2_147_483_648),
    }
}

fn create_memory_metrics() -> MemoryMetrics {
    MemoryMetrics {
        used_bytes: Some(12_884_901_888),
        total_bytes: Some(17_179_869_184),
        swap_used_bytes: Some(0),
        pressure_percent: Some(37),
    }
}

fn create_power_metrics() -> PowerMetrics {
    PowerMetrics {
        neural_engine_watts: Some(0.0),
        chip_watts: Some(5.25),
        system_watts: Some(11.5),
    }
}

fn create_traffic_metrics() -> TrafficMetrics {
    TrafficMetrics {
        disk_read_bytes: Some(1_048_576),
        disk_written_bytes: Some(524_288),
        network_received_bytes: Some(2048),
        network_sent_bytes: Some(1024),
    }
}

fn create_battery_metrics() -> BatteryMetrics {
    BatteryMetrics {
        charge_percent: Some(80),
        is_charging: Some(false),
        is_plugged: Some(true),
    }
}
