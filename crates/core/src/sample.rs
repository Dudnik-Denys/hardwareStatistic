use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Sample {
    pub taken_at_ms: i64,
    pub metrics: Metrics,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Metrics {
    pub cpu: CpuMetrics,
    pub gpu: GpuMetrics,
    pub memory: MemoryMetrics,
    pub power: PowerMetrics,
    pub traffic: TrafficMetrics,
    pub battery: BatteryMetrics,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CpuMetrics {
    pub load_percent: Option<f32>,
    pub frequency_mhz: Option<u32>,
    pub power_watts: Option<f32>,
    pub temperature_celsius: Option<f32>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct GpuMetrics {
    pub load_percent: Option<f32>,
    pub frequency_mhz: Option<u32>,
    pub power_watts: Option<f32>,
    pub temperature_celsius: Option<f32>,
    pub memory_bytes: Option<u64>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct MemoryMetrics {
    pub used_bytes: Option<u64>,
    pub total_bytes: Option<u64>,
    pub swap_used_bytes: Option<u64>,
    pub pressure_percent: Option<u8>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct PowerMetrics {
    pub neural_engine_watts: Option<f32>,
    pub chip_watts: Option<f32>,
    pub system_watts: Option<f32>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct TrafficMetrics {
    pub disk_read_bytes: Option<u64>,
    pub disk_written_bytes: Option<u64>,
    pub network_received_bytes: Option<u64>,
    pub network_sent_bytes: Option<u64>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct BatteryMetrics {
    pub charge_percent: Option<u8>,
    pub is_charging: Option<bool>,
    pub is_plugged: Option<bool>,
}
