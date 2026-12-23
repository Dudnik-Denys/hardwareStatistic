import type { BatteryMetrics } from '../bindings/BatteryMetrics';
import type { CpuMetrics } from '../bindings/CpuMetrics';
import type { GpuMetrics } from '../bindings/GpuMetrics';
import type { MemoryMetrics } from '../bindings/MemoryMetrics';
import type { Metrics } from '../bindings/Metrics';
import type { PowerMetrics } from '../bindings/PowerMetrics';
import type { TrafficMetrics } from '../bindings/TrafficMetrics';

// TYPES:

export interface MetricRow {
	name: string;
	value: string;
}

export interface MetricCardView {
	title: string;
	rows: MetricRow[];
}

type DraftRow = [name: string, value: string | null];

// CONSTANTS:

const LOCALE = 'ru';
const KILOBYTE = 1024;
const MEGABYTE = 1024 * KILOBYTE;
const GIGABYTE = 1024 * MEGABYTE;

const WHOLE_NUMBER = new Intl.NumberFormat(LOCALE, {
	maximumFractionDigits: 0,
	useGrouping: false,
});
const DECIMAL_NUMBER = new Intl.NumberFormat(LOCALE, {
	minimumFractionDigits: 1,
	maximumFractionDigits: 1,
	useGrouping: false,
});
const CLOCK_TIME = new Intl.DateTimeFormat(LOCALE, {
	hour: '2-digit',
	minute: '2-digit',
	second: '2-digit',
});

// FUNCTIONS:

export function listMetricCards(metrics: Metrics): MetricCardView[] {
	const groups: [title: string, rows: DraftRow[]][] = [
		['Процессор', listCpuRows(metrics.cpu)],
		['Графика', listGpuRows(metrics.gpu)],
		['Память', listMemoryRows(metrics.memory)],
		['Мощность', listPowerRows(metrics.power)],
		['Диск и сеть', listTrafficRows(metrics.traffic)],
		['Батарея', listBatteryRows(metrics.battery)],
	];
	return groups
		.map(([title, rows]) => ({ title, rows: keepPresentRows(rows) }))
		.filter((card) => card.rows.length > 0);
}

export function formatPercent(percent: number): string {
	return `${WHOLE_NUMBER.format(percent)} %`;
}

export function formatTemperature(celsius: number): string {
	return `${WHOLE_NUMBER.format(celsius)} °C`;
}

export function formatClockTime(timeMs: number): string {
	return CLOCK_TIME.format(timeMs);
}

export function formatOptional<T>(value: T | null, format: (value: T) => string): string | null {
	return value === null ? null : format(value);
}

function listCpuRows(cpu: CpuMetrics): DraftRow[] {
	return [
		['Загрузка', formatOptional(cpu.load_percent, formatPercent)],
		['Частота', formatOptional(cpu.frequency_mhz, formatFrequency)],
		['Мощность', formatOptional(cpu.power_watts, formatPower)],
		['Температура', formatOptional(cpu.temperature_celsius, formatTemperature)],
	];
}

function listGpuRows(gpu: GpuMetrics): DraftRow[] {
	return [
		['Загрузка', formatOptional(gpu.load_percent, formatPercent)],
		['Частота', formatOptional(gpu.frequency_mhz, formatFrequency)],
		['Мощность', formatOptional(gpu.power_watts, formatPower)],
		['Температура', formatOptional(gpu.temperature_celsius, formatTemperature)],
		['Память', formatOptional(gpu.memory_bytes, formatBytes)],
	];
}

function listMemoryRows(memory: MemoryMetrics): DraftRow[] {
	return [
		['Занято', formatOptional(memory.used_bytes, formatBytes)],
		['Всего', formatOptional(memory.total_bytes, formatBytes)],
		['Подкачка', formatOptional(memory.swap_used_bytes, formatBytes)],
		['Давление', formatOptional(memory.pressure_percent, formatPercent)],
	];
}

function listPowerRows(power: PowerMetrics): DraftRow[] {
	return [
		['Нейронный блок', formatOptional(power.neural_engine_watts, formatPower)],
		['Чип', formatOptional(power.chip_watts, formatPower)],
		['Вся система', formatOptional(power.system_watts, formatPower)],
	];
}

function listTrafficRows(traffic: TrafficMetrics): DraftRow[] {
	return [
		['Чтение с диска', formatOptional(traffic.disk_read_bytes, formatSpeed)],
		['Запись на диск', formatOptional(traffic.disk_written_bytes, formatSpeed)],
		['Приём по сети', formatOptional(traffic.network_received_bytes, formatSpeed)],
		['Отдача по сети', formatOptional(traffic.network_sent_bytes, formatSpeed)],
	];
}

function listBatteryRows(battery: BatteryMetrics): DraftRow[] {
	return [
		['Заряд', formatOptional(battery.charge_percent, formatPercent)],
		['Заряжается', formatOptional(battery.is_charging, formatFlag)],
		['Питание от сети', formatOptional(battery.is_plugged, formatFlag)],
	];
}

function keepPresentRows(rows: DraftRow[]): MetricRow[] {
	return rows.flatMap(([name, value]) => (value === null ? [] : [{ name, value }]));
}

function formatFrequency(frequencyMhz: number): string {
	return `${WHOLE_NUMBER.format(frequencyMhz)} МГц`;
}

function formatPower(watts: number): string {
	return `${DECIMAL_NUMBER.format(watts)} Вт`;
}

function formatBytes(bytes: number): string {
	if (bytes >= GIGABYTE) {
		return `${DECIMAL_NUMBER.format(bytes / GIGABYTE)} ГБ`;
	}
	if (bytes >= MEGABYTE) {
		return `${DECIMAL_NUMBER.format(bytes / MEGABYTE)} МБ`;
	}
	return `${DECIMAL_NUMBER.format(bytes / KILOBYTE)} КБ`;
}

function formatSpeed(bytesPerSecond: number): string {
	return `${formatBytes(bytesPerSecond)}/с`;
}

function formatFlag(isSet: boolean): string {
	return isSet ? 'да' : 'нет';
}
