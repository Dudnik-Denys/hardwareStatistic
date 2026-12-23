#[cfg(test)]
mod tests;

use std::error::Error;
use std::panic::{self, AssertUnwindSafe};
use std::thread;
use std::time::Duration;

use crate::sample::{
    BatteryMetrics, CpuMetrics, GpuMetrics, MemoryMetrics, Metrics, PowerMetrics, TrafficMetrics,
};
use crate::source::{MetricSource, SourceError};

// CONSTANTS:

const WARM_UP: Duration = Duration::from_millis(500);
const MAX_PERCENT: f32 = 100.0;
const MAX_ROUNDED_PERCENT: f32 = 100.5;
const MAX_VALID_CELSIUS: f32 = 130.0;

// STRUCTS:

#[derive(Default)]
pub struct MacmonSource {
    sampler: Option<macmon::Sampler>,
}

impl MacmonSource {
    pub fn new() -> Self {
        Self::default()
    }

    fn read_sampler(&mut self) -> Result<macmon::Metrics, SourceError> {
        let sampler = match &mut self.sampler {
            Some(sampler) => sampler,
            None => self.sampler.insert(create_sampler()?),
        };
        sampler.get_metrics_now().map_err(describe_failure)
    }
}

impl MetricSource for MacmonSource {
    fn read_metrics(&mut self) -> Result<Metrics, SourceError> {
        match panic::catch_unwind(AssertUnwindSafe(|| self.read_sampler())) {
            Ok(reading) => reading.map(|raw| convert_metrics(&raw)),
            Err(_) => {
                self.sampler = None;
                Err(SourceError::Panicked)
            }
        }
    }
}

// FUNCTIONS:

fn create_sampler() -> Result<macmon::Sampler, SourceError> {
    let sampler = macmon::Sampler::new().map_err(describe_failure)?;
    thread::sleep(WARM_UP);
    Ok(sampler)
}

fn describe_failure(error: Box<dyn Error>) -> SourceError {
    SourceError::Unavailable(error.to_string())
}

fn convert_metrics(raw: &macmon::Metrics) -> Metrics {
    Metrics {
        cpu: convert_cpu(raw),
        gpu: convert_gpu(raw),
        memory: convert_memory(&raw.memory),
        power: convert_power(raw),
        traffic: convert_traffic(raw),
        battery: convert_battery(raw),
    }
}

fn convert_cpu(raw: &macmon::Metrics) -> CpuMetrics {
    let fastest_tier = raw.cpu_tiers.last();

    CpuMetrics {
        load_percent: convert_ratio(raw.cpu_active_ratio),
        frequency_mhz: fastest_tier.and_then(|tier| filter_frequency(tier.freq_mhz)),
        power_watts: filter_positive_power(raw.cpu_power),
        temperature_celsius: raw.temp.cpu_temp_avg.and_then(filter_temperature),
    }
}

fn convert_gpu(raw: &macmon::Metrics) -> GpuMetrics {
    GpuMetrics {
        load_percent: convert_ratio(raw.gpu_active_ratio),
        frequency_mhz: filter_frequency(raw.gpu_freq_mhz),
        power_watts: filter_non_negative_power(raw.gpu_power),
        temperature_celsius: raw.temp.gpu_temp_avg.and_then(filter_temperature),
        memory_bytes: raw.gpu_mem_in_use,
    }
}

fn convert_memory(memory: &macmon::MemMetrics) -> MemoryMetrics {
    let has_total = memory.ram_total > 0;

    MemoryMetrics {
        used_bytes: has_total.then_some(memory.ram_usage),
        total_bytes: has_total.then_some(memory.ram_total),
        swap_used_bytes: Some(memory.swap_usage),
        pressure_percent: memory.pressure_percent,
    }
}

fn convert_power(raw: &macmon::Metrics) -> PowerMetrics {
    PowerMetrics {
        neural_engine_watts: filter_non_negative_power(raw.ane_power),
        chip_watts: filter_positive_power(raw.chip_power),
        system_watts: filter_positive_power(raw.sys_power),
    }
}

fn convert_traffic(raw: &macmon::Metrics) -> TrafficMetrics {
    TrafficMetrics {
        disk_read_bytes: raw.disk_read,
        disk_written_bytes: raw.disk_write,
        network_received_bytes: raw.net_in,
        network_sent_bytes: raw.net_out,
    }
}

fn convert_battery(raw: &macmon::Metrics) -> BatteryMetrics {
    BatteryMetrics {
        charge_percent: raw.battery_percent,
        is_charging: raw.battery_charging,
        is_plugged: raw.battery_plugged,
    }
}

fn convert_ratio(ratio: f32) -> Option<f32> {
    let percent = ratio * MAX_PERCENT;
    let is_plausible = (0.0..=MAX_ROUNDED_PERCENT).contains(&percent);
    is_plausible.then(|| percent.min(MAX_PERCENT))
}

fn filter_frequency(frequency_mhz: u32) -> Option<u32> {
    (frequency_mhz > 0).then_some(frequency_mhz)
}

fn filter_positive_power(watts: f32) -> Option<f32> {
    filter_non_negative_power(watts).filter(|watts| *watts > 0.0)
}

fn filter_non_negative_power(watts: f32) -> Option<f32> {
    (watts.is_finite() && watts >= 0.0).then_some(watts)
}

fn filter_temperature(celsius: f32) -> Option<f32> {
    (celsius > 0.0 && celsius <= MAX_VALID_CELSIUS).then_some(celsius)
}
