#[cfg(test)]
mod tests;

use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::time::Duration;

use crate::constants::PROCESS_LEADERS;
use crate::source::SourceError;

// TYPES:

pub trait ProcessSource {
    fn read_processes(&mut self) -> Result<Vec<ProcessReading>, SourceError>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcessReading {
    pub pid: u32,
    pub name: String,
    pub cpu_time: Duration,
    pub memory_bytes: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ProcessUsage {
    pub name: String,
    pub load_percent: f32,
    pub memory_bytes: u64,
}

struct ProcessCounter {
    name: String,
    cpu_time: Duration,
}

// STRUCTS:

#[derive(Default)]
pub(crate) struct ProcessTracker {
    baseline: Option<Baseline>,
}

impl ProcessTracker {
    pub(crate) fn set_baseline(&mut self, readings: &[ProcessReading], now_ms: i64) {
        self.baseline = Some(Baseline::new(readings, now_ms));
    }

    pub(crate) fn measure_usage(
        &mut self,
        readings: &[ProcessReading],
        now_ms: i64,
    ) -> Vec<ProcessUsage> {
        let previous = self.baseline.replace(Baseline::new(readings, now_ms));
        let Some(previous) = previous.filter(|previous| now_ms > previous.taken_at_ms) else {
            return Vec::new();
        };

        let elapsed = Duration::from_millis(now_ms.abs_diff(previous.taken_at_ms));
        let usages = readings
            .iter()
            .map(|reading| previous.measure_process(reading, elapsed));
        select_leaders(combine_by_name(usages))
    }
}

struct Baseline {
    taken_at_ms: i64,
    counters: BTreeMap<u32, ProcessCounter>,
}

impl Baseline {
    fn new(readings: &[ProcessReading], taken_at_ms: i64) -> Self {
        let counters = readings.iter().map(|reading| {
            let counter = ProcessCounter {
                name: reading.name.clone(),
                cpu_time: reading.cpu_time,
            };
            (reading.pid, counter)
        });
        Self {
            taken_at_ms,
            counters: counters.collect(),
        }
    }

    fn measure_process(&self, reading: &ProcessReading, elapsed: Duration) -> ProcessUsage {
        let spent = self
            .counters
            .get(&reading.pid)
            .filter(|counter| counter.name == reading.name)
            .and_then(|counter| reading.cpu_time.checked_sub(counter.cpu_time))
            .unwrap_or(reading.cpu_time);
        ProcessUsage {
            name: reading.name.clone(),
            load_percent: (spent.as_secs_f64() / elapsed.as_secs_f64() * 100.0) as f32,
            memory_bytes: reading.memory_bytes,
        }
    }
}

// FUNCTIONS:

fn combine_by_name(usages: impl Iterator<Item = ProcessUsage>) -> Vec<ProcessUsage> {
    let mut combined: BTreeMap<String, ProcessUsage> = BTreeMap::new();

    for usage in usages {
        combined
            .entry(usage.name.clone())
            .and_modify(|total| {
                total.load_percent += usage.load_percent;
                total.memory_bytes = total.memory_bytes.saturating_add(usage.memory_bytes);
            })
            .or_insert(usage);
    }
    combined.into_values().collect()
}

fn select_leaders(mut usages: Vec<ProcessUsage>) -> Vec<ProcessUsage> {
    usages.sort_by(compare_by_load);
    let mut leaders: Vec<ProcessUsage> = usages
        .iter()
        .filter(|usage| usage.load_percent > 0.0)
        .take(PROCESS_LEADERS)
        .cloned()
        .collect();

    usages.sort_by(compare_by_memory);
    for usage in usages.into_iter().take(PROCESS_LEADERS) {
        if !leaders.iter().any(|leader| leader.name == usage.name) {
            leaders.push(usage);
        }
    }
    leaders
}

fn compare_by_load(left: &ProcessUsage, right: &ProcessUsage) -> Ordering {
    let by_load = right.load_percent.total_cmp(&left.load_percent);
    by_load.then_with(|| left.name.cmp(&right.name))
}

fn compare_by_memory(left: &ProcessUsage, right: &ProcessUsage) -> Ordering {
    let by_memory = right.memory_bytes.cmp(&left.memory_bytes);
    by_memory.then_with(|| left.name.cmp(&right.name))
}
