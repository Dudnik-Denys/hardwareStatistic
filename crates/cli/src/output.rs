pub mod report;
#[cfg(test)]
mod tests;
mod time;

use chrono::TimeZone;
use hwstat_core::recording::Recording;
use hwstat_core::sample::{
    BatteryMetrics, CpuMetrics, GpuMetrics, MemoryMetrics, Metrics, PowerMetrics, Sample,
    TrafficMetrics,
};

use self::time::{format_duration, format_moment};

// TYPES:

type Row = (&'static str, Option<String>);

type Group = (&'static str, Vec<Row>);

// CONSTANTS:

pub const NO_RECORDINGS_MESSAGE: &str = "Записей ещё нет";
const NUMBER_TITLE: &str = "№";
const NAME_TITLE: &str = "Название";
const STARTED_TITLE: &str = "Начало";
const DURATION_TITLE: &str = "Длительность";
const ONGOING_DURATION: &str = "идёт";
const NUMBER_WIDTH: usize = 6;
const STARTED_WIDTH: usize = 25;
const COLUMN_SPACING: usize = 2;

const NO_SAMPLES_MESSAGE: &str = "Замеров ещё нет, повторите через несколько секунд";
const NAME_WIDTH: usize = 18;

const KILOBYTE: u64 = 1024;
const MEGABYTE: u64 = 1024 * KILOBYTE;
const GIGABYTE: u64 = 1024 * MEGABYTE;

// FUNCTIONS:

pub fn format_report(sample: Option<&Sample>) -> String {
    match sample {
        Some(sample) => format_metrics(&sample.metrics),
        None => NO_SAMPLES_MESSAGE.to_owned(),
    }
}

pub fn format_started_recording(recording: &Recording, time_zone: &impl TimeZone) -> String {
    let name = name_recording(recording, time_zone);
    format!("Запись № {} началась: {name}", recording.id)
}

pub fn format_recording_list(recordings: &[Recording], time_zone: &impl TimeZone) -> String {
    if recordings.is_empty() {
        return NO_RECORDINGS_MESSAGE.to_owned();
    }

    let names: Vec<String> = recordings
        .iter()
        .map(|recording| name_recording(recording, time_zone))
        .collect();
    let name_width = measure_name_width(&names);
    let titles = [NUMBER_TITLE, NAME_TITLE, STARTED_TITLE, DURATION_TITLE];
    let header = format_list_line(titles, name_width);
    let lines = recordings.iter().zip(&names).map(|(recording, name)| {
        let number = recording.id.to_string();
        let started = format_moment(recording.started_at_ms, time_zone);
        let duration = format_listed_duration(recording);
        format_list_line([&number, name, &started, &duration], name_width)
    });
    let table: Vec<String> = std::iter::once(header).chain(lines).collect();
    table.join("\n")
}

fn name_recording(recording: &Recording, time_zone: &impl TimeZone) -> String {
    recording
        .name
        .clone()
        .unwrap_or_else(|| format_moment(recording.started_at_ms, time_zone))
}

fn measure_name_width(names: &[String]) -> usize {
    let titles = std::iter::once(NAME_TITLE);
    let longest = names
        .iter()
        .map(String::as_str)
        .chain(titles)
        .map(|name| name.chars().count())
        .max();
    longest.unwrap_or_default() + COLUMN_SPACING
}

fn format_listed_duration(recording: &Recording) -> String {
    match recording.ended_at_ms {
        Some(ended_at_ms) => format_duration(ended_at_ms.saturating_sub(recording.started_at_ms)),
        None => ONGOING_DURATION.to_owned(),
    }
}

fn format_list_line(cells: [&str; 4], name_width: usize) -> String {
    let [number, name, started, duration] = cells;
    format!("{number:<NUMBER_WIDTH$}{name:<name_width$}{started:<STARTED_WIDTH$}{duration}")
}

fn format_metrics(metrics: &Metrics) -> String {
    let tables: Vec<String> = list_groups(metrics)
        .into_iter()
        .filter_map(|(title, rows)| format_group(title, rows))
        .collect();
    tables.join("\n\n")
}

fn list_groups(metrics: &Metrics) -> [Group; 6] {
    [
        ("Процессор", list_cpu_rows(&metrics.cpu)),
        ("Графика", list_gpu_rows(&metrics.gpu)),
        ("Память", list_memory_rows(&metrics.memory)),
        ("Мощность", list_power_rows(&metrics.power)),
        ("Диск и сеть", list_traffic_rows(&metrics.traffic)),
        ("Батарея", list_battery_rows(&metrics.battery)),
    ]
}

fn format_group(title: &str, rows: Vec<Row>) -> Option<String> {
    let lines: Vec<String> = rows
        .into_iter()
        .filter_map(|(name, value)| value.map(|value| format!("  {name:<NAME_WIDTH$}{value}")))
        .collect();
    format_titled_block(title, lines)
}

fn format_titled_block(title: &str, lines: Vec<String>) -> Option<String> {
    (!lines.is_empty()).then(|| format!("{title}\n{}", lines.join("\n")))
}

fn list_cpu_rows(cpu: &CpuMetrics) -> Vec<Row> {
    vec![
        ("Загрузка", cpu.load_percent.map(format_percent)),
        ("Частота", cpu.frequency_mhz.map(format_frequency)),
        ("Мощность", cpu.power_watts.map(format_power)),
        (
            "Температура",
            cpu.temperature_celsius.map(format_temperature),
        ),
    ]
}

fn list_gpu_rows(gpu: &GpuMetrics) -> Vec<Row> {
    vec![
        ("Загрузка", gpu.load_percent.map(format_percent)),
        ("Частота", gpu.frequency_mhz.map(format_frequency)),
        ("Мощность", gpu.power_watts.map(format_power)),
        (
            "Температура",
            gpu.temperature_celsius.map(format_temperature),
        ),
        ("Память", gpu.memory_bytes.map(format_bytes)),
    ]
}

fn list_memory_rows(memory: &MemoryMetrics) -> Vec<Row> {
    vec![
        ("Занято", memory.used_bytes.map(format_bytes)),
        ("Всего", memory.total_bytes.map(format_bytes)),
        ("Подкачка", memory.swap_used_bytes.map(format_bytes)),
        ("Давление", memory.pressure_percent.map(format_percent)),
    ]
}

fn list_power_rows(power: &PowerMetrics) -> Vec<Row> {
    vec![
        (
            "Нейронный блок",
            power.neural_engine_watts.map(format_power),
        ),
        ("Чип", power.chip_watts.map(format_power)),
        ("Вся система", power.system_watts.map(format_power)),
    ]
}

fn list_traffic_rows(traffic: &TrafficMetrics) -> Vec<Row> {
    vec![
        ("Чтение с диска", traffic.disk_read_bytes.map(format_speed)),
        (
            "Запись на диск",
            traffic.disk_written_bytes.map(format_speed),
        ),
        (
            "Приём по сети",
            traffic.network_received_bytes.map(format_speed),
        ),
        (
            "Отдача по сети",
            traffic.network_sent_bytes.map(format_speed),
        ),
    ]
}

fn list_battery_rows(battery: &BatteryMetrics) -> Vec<Row> {
    vec![
        ("Заряд", battery.charge_percent.map(format_percent)),
        ("Заряжается", battery.is_charging.map(format_flag)),
        ("Питание от сети", battery.is_plugged.map(format_flag)),
    ]
}

fn format_percent(percent: impl Into<f32>) -> String {
    format!("{:.0} %", percent.into())
}

fn format_frequency(frequency_mhz: u32) -> String {
    format!("{frequency_mhz} МГц")
}

fn format_power(watts: f32) -> String {
    format!("{} Вт", format_decimal(f64::from(watts)))
}

fn format_temperature(celsius: f32) -> String {
    format!("{celsius:.0} °C")
}

fn format_bytes(bytes: u64) -> String {
    let (divisor, unit) = match bytes {
        GIGABYTE.. => (GIGABYTE, "ГБ"),
        MEGABYTE.. => (MEGABYTE, "МБ"),
        _ => (KILOBYTE, "КБ"),
    };
    format!("{} {unit}", format_decimal(bytes as f64 / divisor as f64))
}

fn format_speed(bytes_per_second: u64) -> String {
    format!("{}/с", format_bytes(bytes_per_second))
}

fn format_flag(is_set: bool) -> String {
    let answer = if is_set { "да" } else { "нет" };
    answer.to_owned()
}

fn format_decimal(value: f64) -> String {
    format!("{value:.1}").replace('.', ",")
}
