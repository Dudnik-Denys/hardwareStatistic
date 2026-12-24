<script lang="ts">
import uPlot from 'uplot';
import 'uplot/dist/uPlot.min.css';

import type { Sample } from '../bindings/Sample';
import { ChartConst, MS_PER_SECOND } from '../lib/constants';
import { formatClockTime, formatOptional, formatPercent, formatTemperature } from '../lib/format';

interface Props {
	samples: Sample[];
	gapMs: number;
}

type ChartPoint = [timeMs: number, sample: Sample | null];

interface LineStyle {
	label: string;
	scale: string;
	colorName: string;
	format: (value: number) => string;
	read: (sample: Sample) => number | null;
}

const PERCENT_SCALE = 'percent';
const TEMPERATURE_SCALE = 'celsius';
const RIGHT_SIDE = 1;
const NO_VALUE = '–';
const LINES: LineStyle[] = [
	{
		label: 'Загрузка процессора',
		scale: PERCENT_SCALE,
		colorName: '--color-cpu-load',
		format: formatPercent,
		read: (sample) => sample.metrics.cpu.load_percent,
	},
	{
		label: 'Загрузка графики',
		scale: PERCENT_SCALE,
		colorName: '--color-gpu-load',
		format: formatPercent,
		read: (sample) => sample.metrics.gpu.load_percent,
	},
	{
		label: 'Температура процессора',
		scale: TEMPERATURE_SCALE,
		colorName: '--color-cpu-temperature',
		format: formatTemperature,
		read: (sample) => sample.metrics.cpu.temperature_celsius,
	},
];

let { samples, gapMs }: Props = $props();
let container: HTMLDivElement | undefined = $state();
let chart: uPlot | undefined = $state.raw();

$effect(() => {
	if (container) {
		return mountChart(container);
	}
});

$effect(() => {
	chart?.setData(buildData(insertGaps(samples, gapMs)));
	chart?.setLegend({}, false);
});

function mountChart(element: HTMLElement): () => void {
	const plot = new uPlot(buildOptions(element), buildData([]), element);
	const observer = new ResizeObserver(() => plot.setSize(measureSize(element, plot)));
	observer.observe(element);
	chart = plot;
	return () => {
		observer.disconnect();
		plot.destroy();
		chart = undefined;
	};
}

function insertGaps(points: Sample[], longestStepMs: number): ChartPoint[] {
	return points.flatMap((sample, index): ChartPoint[] => {
		const point: ChartPoint = [sample.taken_at_ms, sample];
		const previousMs = points[index - 1]?.taken_at_ms;
		const isAfterGap = previousMs !== undefined && sample.taken_at_ms - previousMs > longestStepMs;
		return isAfterGap ? [[(previousMs + sample.taken_at_ms) / 2, null], point] : [point];
	});
}

function buildData(points: ChartPoint[]): uPlot.AlignedData {
	const times = points.map(([timeMs]) => timeMs / MS_PER_SECOND);
	const lines = LINES.map((line) =>
		points.map(([, sample]) => (sample === null ? null : line.read(sample))),
	);
	return [times, ...lines];
}

function buildOptions(element: HTMLElement): uPlot.Options {
	const timeSeries: uPlot.Series = {
		label: 'Время',
		value: (plot, seconds: number | null, seriesIndex) =>
			formatOptional(pickShownValue(plot, seconds, seriesIndex), formatSeconds) ?? NO_VALUE,
	};
	return {
		...measureSize(element),
		scales: { [PERCENT_SCALE]: { range: [ChartConst.PERCENT_MIN, ChartConst.PERCENT_MAX] } },
		series: [timeSeries, ...LINES.map((line) => buildSeries(element, line))],
		axes: buildAxes(element),
	};
}

function measureSize(element: HTMLElement, plot?: uPlot): { width: number; height: number } {
	const legendHeight = plot?.root.querySelector<HTMLElement>('.u-legend')?.offsetHeight ?? 0;
	return {
		width: element.clientWidth,
		height: Math.max(element.clientHeight - legendHeight, ChartConst.HEIGHT_MIN),
	};
}

function buildSeries(element: HTMLElement, line: LineStyle): uPlot.Series {
	return {
		label: line.label,
		scale: line.scale,
		width: ChartConst.LINE_WIDTH,
		points: { show: false, filter: listIsolatedPoints },
		stroke: () => readColor(element, line.colorName),
		value: (plot, value: number | null, seriesIndex) =>
			formatOptional(pickShownValue(plot, value, seriesIndex), line.format) ?? NO_VALUE,
	};
}

function listIsolatedPoints(plot: uPlot, seriesIndex: number): number[] {
	const values = plot.data[seriesIndex] ?? [];
	return Array.from(values.keys()).filter(
		(index) =>
			isPresent(values[index]) && !isPresent(values[index - 1]) && !isPresent(values[index + 1]),
	);
}

function isPresent(value: number | null | undefined): boolean {
	return typeof value === 'number';
}

function pickShownValue(plot: uPlot, hovered: number | null, seriesIndex: number): number | null {
	const isHovering = typeof plot.legend.idx === 'number';
	return isHovering ? hovered : (plot.data[seriesIndex]?.at(-1) ?? null);
}

function buildAxes(element: HTMLElement): uPlot.Axis[] {
	const stroke = () => readColor(element, '--color-text-muted');
	const grid = { stroke: () => readColor(element, '--color-border') };
	const shared = { stroke, grid, ticks: grid };
	return [
		{
			...shared,
			space: ChartConst.TIME_LABEL_SPACE,
			values: (_plot, splits) => splits.map((seconds) => formatSeconds(seconds)),
		},
		{
			...shared,
			scale: PERCENT_SCALE,
			values: (_plot, splits) => splits.map((percent) => formatPercent(percent)),
		},
		{
			...shared,
			scale: TEMPERATURE_SCALE,
			side: RIGHT_SIDE,
			grid: { show: false },
			values: (_plot, splits) => splits.map((celsius) => formatTemperature(celsius)),
		},
	];
}

function formatSeconds(seconds: number): string {
	return formatClockTime(seconds * MS_PER_SECOND);
}

function readColor(element: HTMLElement, colorName: string): string {
	return getComputedStyle(element).getPropertyValue(colorName).trim();
}
</script>

<section class="panel">
	<div class="chart" bind:this={container}></div>
</section>

<style>
.panel {
	display: flex;
	flex: 1;
	flex-direction: column;
	padding: 0.75rem;
	background: var(--color-surface);
	border: 1px solid var(--color-border);
	border-radius: 0.5rem;
}

.chart {
	flex: 1 1 0;
	min-height: 16rem;
	overflow: hidden;
}
</style>
