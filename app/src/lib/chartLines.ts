import type uPlot from 'uplot';

import type { Sample } from '../bindings/Sample';
import { ChartConst } from './constants';
import { formatBytes, formatPercent, formatPower, formatSpeed, formatTemperature } from './format';

// TYPES:

export enum ChartScale {
	Percent = 'percent',
	Temperature = 'celsius',
	Memory = 'bytes',
	Power = 'watts',
	Speed = 'bytes_per_second',
}

export interface ScaleStyle {
	format: (value: number) => string;
	range?: uPlot.Range.Function;
	axisSize: number;
	steps?: number[];
}

export interface ChartLine {
	label: string;
	scale: ChartScale;
	read: (sample: Sample) => number | null;
}

export interface ChartGroup {
	title: string;
	lines: ChartLine[];
}

// CONSTANTS:

const BYTE_STEPS = Array.from({ length: ChartConst.BYTE_STEP_COUNT }, (_, power) => 2 ** power);

export const SCALE_STYLES: Record<ChartScale, ScaleStyle> = {
	[ChartScale.Percent]: {
		format: formatPercent,
		range: (_plot, dataMin) =>
			dataMin === null ? [null, null] : [ChartConst.PERCENT_MIN, ChartConst.PERCENT_MAX],
		axisSize: ChartConst.AXIS_SIZE_NARROW,
	},
	[ChartScale.Temperature]: {
		format: formatTemperature,
		axisSize: ChartConst.AXIS_SIZE_NARROW,
	},
	[ChartScale.Memory]: {
		format: formatBytes,
		range: createRangeFromZero(ChartConst.BYTES_TOP_MIN),
		axisSize: ChartConst.AXIS_SIZE_WIDE,
		steps: BYTE_STEPS,
	},
	[ChartScale.Power]: {
		format: formatPower,
		range: createRangeFromZero(ChartConst.WATTS_TOP_MIN),
		axisSize: ChartConst.AXIS_SIZE_WIDE,
	},
	[ChartScale.Speed]: {
		format: formatSpeed,
		range: createRangeFromZero(ChartConst.BYTES_TOP_MIN),
		axisSize: ChartConst.AXIS_SIZE_WIDE,
		steps: BYTE_STEPS,
	},
};

export const LOAD_GROUP: ChartGroup = {
	title: 'Загрузка и температура',
	lines: [
		{
			label: 'Загрузка процессора',
			scale: ChartScale.Percent,
			read: (sample) => sample.metrics.cpu.load_percent,
		},
		{
			label: 'Загрузка графики',
			scale: ChartScale.Percent,
			read: (sample) => sample.metrics.gpu.load_percent,
		},
		{
			label: 'Температура процессора',
			scale: ChartScale.Temperature,
			read: (sample) => sample.metrics.cpu.temperature_celsius,
		},
	],
};

const MEMORY_GROUP: ChartGroup = {
	title: 'Память',
	lines: [
		{
			label: 'Занято',
			scale: ChartScale.Memory,
			read: (sample) => sample.metrics.memory.used_bytes,
		},
		{
			label: 'Подкачка',
			scale: ChartScale.Memory,
			read: (sample) => sample.metrics.memory.swap_used_bytes,
		},
		{
			label: 'Память графики',
			scale: ChartScale.Memory,
			read: (sample) => sample.metrics.gpu.memory_bytes,
		},
	],
};

const POWER_GROUP: ChartGroup = {
	title: 'Мощность',
	lines: [
		{
			label: 'Процессор',
			scale: ChartScale.Power,
			read: (sample) => sample.metrics.cpu.power_watts,
		},
		{
			label: 'Графика',
			scale: ChartScale.Power,
			read: (sample) => sample.metrics.gpu.power_watts,
		},
		{
			label: 'Чип',
			scale: ChartScale.Power,
			read: (sample) => sample.metrics.power.chip_watts,
		},
		{
			label: 'Вся система',
			scale: ChartScale.Power,
			read: (sample) => sample.metrics.power.system_watts,
		},
	],
};

const TRAFFIC_GROUP: ChartGroup = {
	title: 'Диск и сеть',
	lines: [
		{
			label: 'Чтение с диска',
			scale: ChartScale.Speed,
			read: (sample) => sample.metrics.traffic.disk_read_bytes,
		},
		{
			label: 'Запись на диск',
			scale: ChartScale.Speed,
			read: (sample) => sample.metrics.traffic.disk_written_bytes,
		},
		{
			label: 'Приём по сети',
			scale: ChartScale.Speed,
			read: (sample) => sample.metrics.traffic.network_received_bytes,
		},
		{
			label: 'Отдача по сети',
			scale: ChartScale.Speed,
			read: (sample) => sample.metrics.traffic.network_sent_bytes,
		},
	],
};

const BATTERY_GROUP: ChartGroup = {
	title: 'Батарея',
	lines: [
		{
			label: 'Заряд',
			scale: ChartScale.Percent,
			read: (sample) => sample.metrics.battery.charge_percent,
		},
	],
};

const CHART_GROUPS = [LOAD_GROUP, MEMORY_GROUP, POWER_GROUP, TRAFFIC_GROUP, BATTERY_GROUP];

// FUNCTIONS:

export function listPresentGroups(samples: Sample[]): ChartGroup[] {
	return CHART_GROUPS.filter((group) =>
		group.lines.some((line) => samples.some((sample) => line.read(sample) !== null)),
	);
}

function createRangeFromZero(topMin: number): uPlot.Range.Function {
	return (_plot, dataMin, dataMax) =>
		dataMin === null ? [null, null] : [0, Math.max(dataMax * ChartConst.AXIS_HEADROOM, topMin)];
}
