<script lang="ts">
import { onMount } from 'svelte';

import { HistoryPeriod } from '../lib/constants';
import { formatDuration, formatRange } from '../lib/format';
import type { HistoryStore } from '../lib/history.svelte';
import ChartPanel from './ChartPanel.svelte';
import ProcessLeadersTables from './ProcessLeadersTables.svelte';
import SummaryTable from './SummaryTable.svelte';

interface Props {
	store: HistoryStore;
}

const PERIODS = [
	{ period: HistoryPeriod.Hour, title: 'Час' },
	{ period: HistoryPeriod.Day, title: 'Сутки' },
	{ period: HistoryPeriod.Week, title: 'Неделя' },
	{ period: HistoryPeriod.Month, title: 'Месяц' },
];
const EMPTY_TEXT = 'Нет данных за этот период';

let { store }: Props = $props();
const details = $derived(store.shown?.details);
const hasData = $derived(
	details !== undefined && (details.chart.samples.length > 0 || details.summary !== null),
);
const canGoBack = $derived((store.shown?.path.length ?? 0) > 0);

onMount(() => {
	void store.refresh();
});
</script>

<div class="toolbar">
	<div class="buttons">
		{#each PERIODS as item (item.period)}
			<button
				type="button"
				aria-pressed={store.shown?.period === item.period}
				onclick={() => store.openPeriod(item.period)}
			>
				{item.title}
			</button>
		{/each}
	</div>
	<div class="buttons">
		<button
			type="button"
			disabled={!details?.coverage.has_earlier}
			onclick={() => store.showEarlier()}
		>
			Раньше
		</button>
		<button type="button" disabled={!details?.coverage.has_later} onclick={() => store.showLater()}>
			Позже
		</button>
		{#if canGoBack}
			<button type="button" onclick={() => store.goBack()}>Назад к прежнему участку</button>
		{/if}
	</div>
</div>

{#if store.errorText}
	<p class="error" role="alert">{store.errorText}</p>
{/if}

{#if details}
	<div>
		<p>{formatRange(details.range)}</p>
		<p class="muted">
			Данные есть за {formatDuration(details.coverage.measured_ms)} из
			{formatDuration(details.range.to_ms - details.range.from_ms)}
		</p>
	</div>

	{#if hasData}
		<ChartPanel
			samples={details.chart.samples}
			gapMs={details.chart.gap_ms}
			timeRange={details.range}
			onSelect={(range) => store.openSelection(range)}
		/>

		{#if details.summary}
			<SummaryTable summary={details.summary} />
		{/if}

		<ProcessLeadersTables processes={details.processes} loadPeakTitle="пик за минуту" />
	{:else}
		<p class="muted">{EMPTY_TEXT}</p>
	{/if}
{/if}

<style>
p {
	margin: 0;
}

.toolbar,
.buttons {
	display: flex;
	flex-wrap: wrap;
	align-items: center;
	gap: 0.25rem;
}

.toolbar {
	justify-content: space-between;
	gap: 0.75rem;
}

.muted {
	color: var(--color-text-muted);
}

.error {
	color: var(--color-error);
}
</style>
