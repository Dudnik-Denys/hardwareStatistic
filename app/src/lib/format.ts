import type { BatteryMetrics } from '../bindings/BatteryMetrics';
import type { CpuMetrics } from '../bindings/CpuMetrics';
import type { EndReason } from '../bindings/EndReason';
import type { GpuMetrics } from '../bindings/GpuMetrics';
import type { HistoryRange } from '../bindings/HistoryRange';
import type { MemoryMetrics } from '../bindings/MemoryMetrics';
import type { Metrics } from '../bindings/Metrics';
import type { MetricsSummary } from '../bindings/MetricsSummary';
import type { PowerMetrics } from '../bindings/PowerMetrics';
import type { ProcessSummary } from '../bindings/ProcessSummary';
import type { Recording } from '../bindings/Recording';
import type { TrafficMetrics } from '../bindings/TrafficMetrics';
import { MS_PER_SECOND } from './constants';

// TYPES:

export interface MetricRow {
	name: string;
	value: string;
}

export interface MetricCardView {
	title: string;
	rows: MetricRow[];
}

export interface TableRow {
	name: string;
	values: string[];
}

export interface TableGroup {
	title: string;
	rows: TableRow[];
}

type DraftRow = [name: string, value: string | null];

type DraftGroup = [title: string, rows: DraftRow[]];

// CONSTANTS:

const LOCALE = 'ru';
const KILOBYTE = 1024;
const MEGABYTE = 1024 * KILOBYTE;
const GIGABYTE = 1024 * MEGABYTE;
const SECONDS_PER_MINUTE = 60;
const MINUTES_PER_HOUR = 60;
const HOURS_PER_DAY = 24;
const MS_PER_MINUTE = SECONDS_PER_MINUTE * MS_PER_SECOND;
const MS_PER_DAY = HOURS_PER_DAY * MINUTES_PER_HOUR * MS_PER_MINUTE;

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
const DAY_MONTH = new Intl.DateTimeFormat(LOCALE, { day: 'numeric', month: 'long' });
const SHORT_DAY_MONTH = new Intl.DateTimeFormat(LOCALE, { day: 'numeric', month: 'short' });
const HOUR_MINUTE = new Intl.DateTimeFormat(LOCALE, { hour: '2-digit', minute: '2-digit' });

const END_REASON_TEXTS: Record<EndReason, string | null> = {
	stopped: null,
	time_limit: 'остановлена автоматически',
	app_quit: 'завершена при выходе из приложения',
	interrupted: 'прервана: приложение закрылось неожиданно',
};

// FUNCTIONS:

export function listMetricCards(metrics: Metrics): MetricCardView[] {
	return listMetricGroups(metrics)
		.map(([title, rows]) => ({ title, rows: keepPresentRows(rows) }))
		.filter((card) => card.rows.length > 0);
}

export function listSummaryGroups(summary: MetricsSummary): TableGroup[] {
	const minimums = listMetricGroups(omitConstantMetrics(summary.minimum));
	const averages = listMetricGroups(omitConstantMetrics(summary.average));
	const maximums = listMetricGroups(omitConstantMetrics(summary.maximum));
	return minimums
		.map(([title, rows], groupIndex) => ({
			title,
			rows: joinPresentRows([
				rows,
				averages[groupIndex]?.[1] ?? [],
				maximums[groupIndex]?.[1] ?? [],
			]),
		}))
		.filter((group) => group.rows.length > 0);
}

export function listLoadLeaderRows(leaders: ProcessSummary[]): TableRow[] {
	return leaders.map((leader) => ({
		name: leader.name,
		values: [formatPercent(leader.average_load_percent), formatPercent(leader.peak_load_percent)],
	}));
}

export function listMemoryLeaderRows(leaders: ProcessSummary[]): TableRow[] {
	return leaders.map((leader) => ({
		name: leader.name,
		values: [formatBytes(leader.peak_memory_bytes)],
	}));
}

export function nameRecording(recording: Recording): string {
	return recording.name ?? formatMoment(recording.started_at_ms);
}

export function describeEndReason(reason: EndReason | null): string | null {
	return reason === null ? null : END_REASON_TEXTS[reason];
}

export function formatPercent(percent: number): string {
	return `${WHOLE_NUMBER.format(percent)} %`;
}

export function formatTemperature(celsius: number): string {
	return `${WHOLE_NUMBER.format(celsius)} °C`;
}

export function formatPower(watts: number): string {
	return `${DECIMAL_NUMBER.format(watts)} Вт`;
}

export function formatBytes(bytes: number): string {
	if (bytes >= GIGABYTE) {
		return `${DECIMAL_NUMBER.format(bytes / GIGABYTE)} ГБ`;
	}
	if (bytes >= MEGABYTE) {
		return `${DECIMAL_NUMBER.format(bytes / MEGABYTE)} МБ`;
	}
	return `${DECIMAL_NUMBER.format(bytes / KILOBYTE)} КБ`;
}

export function formatSpeed(bytesPerSecond: number): string {
	return `${formatBytes(bytesPerSecond)}/с`;
}

export function formatTimeTick(timeMs: number, stepMs: number): string {
	if (stepMs >= MS_PER_DAY || isMidnight(timeMs)) {
		return SHORT_DAY_MONTH.format(timeMs);
	}

	return stepMs >= MS_PER_MINUTE ? HOUR_MINUTE.format(timeMs) : CLOCK_TIME.format(timeMs);
}

export function formatChartTime(timeMs: number, chartSpanMs: number): string {
	const isLongerThanDay = chartSpanMs > MS_PER_DAY;
	return isLongerThanDay
		? `${SHORT_DAY_MONTH.format(timeMs)}, ${HOUR_MINUTE.format(timeMs)}`
		: CLOCK_TIME.format(timeMs);
}

export function formatRange(range: HistoryRange): string {
	return `${formatMoment(range.from_ms)} – ${formatMoment(range.to_ms)}`;
}

export function formatMoment(timeMs: number): string {
	const year = new Date(timeMs).getFullYear();
	return `${DAY_MONTH.format(timeMs)} ${year}, ${HOUR_MINUTE.format(timeMs)}`;
}

export function formatDuration(durationMs: number): string {
	const seconds = Math.floor(Math.max(durationMs, 0) / MS_PER_SECOND);
	const totalMinutes = Math.floor(seconds / SECONDS_PER_MINUTE);
	const hours = Math.floor(totalMinutes / MINUTES_PER_HOUR);
	const minutes = totalMinutes % MINUTES_PER_HOUR;

	if (totalMinutes === 0) {
		return `${seconds} с`;
	}

	if (hours === 0) {
		return `${minutes} мин`;
	}

	return minutes === 0 ? `${hours} ч` : `${hours} ч ${minutes} мин`;
}

export function formatOptional<T>(value: T | null, format: (value: T) => string): string | null {
	return value === null ? null : format(value);
}

function isMidnight(timeMs: number): boolean {
	const time = new Date(timeMs);
	return time.getHours() === 0 && time.getMinutes() === 0 && time.getSeconds() === 0;
}

function listMetricGroups(metrics: Metrics): DraftGroup[] {
	return [
		['Процессор', listCpuRows(metrics.cpu)],
		['Графика', listGpuRows(metrics.gpu)],
		['Память', listMemoryRows(metrics.memory)],
		['Мощность', listPowerRows(metrics.power)],
		['Диск и сеть', listTrafficRows(metrics.traffic)],
		['Батарея', listBatteryRows(metrics.battery)],
	];
}

function omitConstantMetrics(metrics: Metrics): Metrics {
	return {
		...metrics,
		memory: { ...metrics.memory, total_bytes: null },
		battery: { ...metrics.battery, is_charging: null, is_plugged: null },
	};
}

function joinPresentRows([first, ...others]: [DraftRow[], ...DraftRow[][]]): TableRow[] {
	return first.flatMap(([name, value], rowIndex) => {
		const values = [value, ...others.map((rows) => rows[rowIndex]?.[1] ?? null)];
		const present = values.filter((cell) => cell !== null);
		return present.length === values.length ? [{ name, values: present }] : [];
	});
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

function formatFlag(isSet: boolean): string {
	return isSet ? 'да' : 'нет';
}
