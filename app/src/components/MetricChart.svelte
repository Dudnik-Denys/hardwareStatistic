<script lang="ts">
import { untrack } from 'svelte';
import uPlot from 'uplot';
import 'uplot/dist/uPlot.min.css';

import type { HistoryRange } from '../bindings/HistoryRange';
import type { Sample } from '../bindings/Sample';
import { type ChartLine, type ChartScale, SCALE_STYLES } from '../lib/chartLines';
import { ChartConst, MS_PER_SECOND } from '../lib/constants';
import { formatChartTime, formatOptional, formatTimeTick } from '../lib/format';

interface Props {
	samples: Sample[];
	gapMs: number;
	lines: ChartLine[];
	timeRange?: HistoryRange;
	onSelect?: (range: HistoryRange) => void;
}

type ChartPoint = [timeMs: number, sample: Sample | null];

const TIME_SCALE = 'x';
const RIGHT_SIDE = 1;
const NO_VALUE = '–';
const NO_SELECTION = { left: 0, top: 0, width: 0, height: 0 };
const LINE_COLORS = [
	'--color-line-first',
	'--color-line-second',
	'--color-line-third',
	'--color-line-fourth',
] as const;

let { samples, gapMs, lines, timeRange, onSelect }: Props = $props();
let container: HTMLDivElement | undefined = $state();
let chart: uPlot | undefined = $state.raw();

$effect(() => {
	const element = container;
	const hasLines = lines.length > 0;

	if (element && hasLines) {
		return untrack(() => mountChart(element));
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
	const values = lines.map((line) =>
		points.map(([, sample]) => (sample === null ? null : line.read(sample))),
	);
	return [times, ...values];
}

function buildOptions(element: HTMLElement): uPlot.Options {
	return {
		...measureSize(element),
		...(onSelect ? buildSelectionOptions(onSelect) : {}),
		scales: buildScales(),
		series: [buildTimeSeries(), ...lines.map((line, index) => buildSeries(element, line, index))],
		axes: buildAxes(element),
	};
}

function buildSelectionOptions(
	passRange: (range: HistoryRange) => void,
): Pick<uPlot.Options, 'cursor' | 'hooks'> {
	return {
		cursor: { drag: { setScale: false } },
		hooks: { setSelect: [(plot) => takeSelection(plot, passRange)] },
	};
}

function takeSelection(plot: uPlot, passRange: (range: HistoryRange) => void): void {
	const { left, width } = plot.select;
	const hasSelection = width > 0 && plot.data[0].length > 0;

	if (hasSelection) {
		const range = { from_ms: readTimeMs(plot, left), to_ms: readTimeMs(plot, left + width) };
		plot.setSelect(NO_SELECTION, false);
		passRange(range);
	}
}

function readTimeMs(plot: uPlot, position: number): number {
	return Math.round(plot.posToVal(position, TIME_SCALE) * MS_PER_SECOND);
}

function listScales(): ChartScale[] {
	return [...new Set(lines.map((line) => line.scale))];
}

function buildScales(): uPlot.Scales {
	const valueScales = listScales().map((scale) => [scale, { range: SCALE_STYLES[scale].range }]);
	return {
		...Object.fromEntries(valueScales),
		...(timeRange ? { [TIME_SCALE]: { range: findTimeBounds } } : {}),
	};
}

function findTimeBounds(
	_plot: uPlot,
	firstSeconds: number,
	lastSeconds: number,
): uPlot.Range.MinMax {
	return timeRange
		? [timeRange.from_ms / MS_PER_SECOND, timeRange.to_ms / MS_PER_SECOND]
		: [firstSeconds, lastSeconds];
}

function buildTimeSeries(): uPlot.Series {
	return {
		label: 'Время',
		value: (plot, seconds: number | null, seriesIndex) =>
			formatOptional(pickShownValue(plot, seconds, seriesIndex), (shown) =>
				formatLegendTime(plot, shown),
			) ?? NO_VALUE,
	};
}

function formatLegendTime(plot: uPlot, seconds: number): string {
	const times = plot.data[0];
	const [fromSeconds, toSeconds] = findTimeBounds(plot, times[0] ?? 0, times.at(-1) ?? 0);
	const spanMs = ((toSeconds ?? 0) - (fromSeconds ?? 0)) * MS_PER_SECOND;
	return formatChartTime(seconds * MS_PER_SECOND, spanMs);
}

function measureSize(element: HTMLElement, plot?: uPlot): { width: number; height: number } {
	const legendHeight = plot?.root.querySelector<HTMLElement>('.u-legend')?.offsetHeight ?? 0;
	return {
		width: element.clientWidth,
		height: Math.max(element.clientHeight - legendHeight, ChartConst.HEIGHT_MIN),
	};
}

function buildSeries(element: HTMLElement, line: ChartLine, index: number): uPlot.Series {
	const colorName = LINE_COLORS[index] ?? LINE_COLORS[0];
	return {
		label: line.label,
		scale: line.scale,
		width: ChartConst.LINE_WIDTH,
		points: { show: false, filter: listIsolatedPoints },
		stroke: () => readColor(element, colorName),
		value: (plot, value: number | null, seriesIndex) =>
			formatOptional(pickShownValue(plot, value, seriesIndex), SCALE_STYLES[line.scale].format) ??
			NO_VALUE,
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
	const valueAxes = listScales().map((scale, index) => {
		const axis = { ...shared, ...buildValueAxis(scale) };
		return index === 0 ? axis : { ...axis, side: RIGHT_SIDE, grid: { show: false } };
	});
	return [{ ...shared, ...buildTimeAxis() }, ...valueAxes];
}

function buildTimeAxis(): uPlot.Axis {
	return {
		space: ChartConst.TIME_LABEL_SPACE,
		// biome-ignore lint/complexity/useMaxParams: сигнатуру подписей оси задаёт uPlot, шаг делений — пятый аргумент.
		values: (_plot, splits, _axisIndex, _space, stepSeconds) =>
			splits.map((seconds) => formatTimeTick(seconds * MS_PER_SECOND, stepSeconds * MS_PER_SECOND)),
	};
}

function buildValueAxis(scale: ChartScale): uPlot.Axis {
	const style = SCALE_STYLES[scale];
	return {
		scale,
		size: style.axisSize,
		incrs: style.steps,
		values: (_plot, splits) => splits.map((value) => style.format(value)),
	};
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

.chart :global(.u-select) {
	background: color-mix(in srgb, var(--color-accent) 25%, transparent);
}
</style>
