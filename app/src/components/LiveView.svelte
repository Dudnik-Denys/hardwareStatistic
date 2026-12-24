<script lang="ts">
import type { Sample } from '../bindings/Sample';
import { LOAD_GROUP } from '../lib/chartLines';
import { ChartConst } from '../lib/constants';
import { listMetricCards } from '../lib/format';
import MetricCard from './MetricCard.svelte';
import MetricChart from './MetricChart.svelte';

interface Props {
	samples: Sample[];
	errorText: string | null;
}

const WAITING_TEXT = 'Жду первый замер…';

let { samples, errorText }: Props = $props();
const latestSample = $derived(samples.at(-1));
const cards = $derived(latestSample ? listMetricCards(latestSample.metrics) : []);
</script>

{#if errorText}
	<p class="error">{errorText}</p>
{/if}

{#if latestSample}
	<div class="cards">
		{#each cards as card (card.title)}
			<MetricCard title={card.title} rows={card.rows} />
		{/each}
	</div>
	<MetricChart {samples} gapMs={ChartConst.LIVE_GAP_MS} lines={LOAD_GROUP.lines} />
{:else if !errorText}
	<p class="waiting">{WAITING_TEXT}</p>
{/if}

<style>
p {
	margin: 0;
}

.cards {
	display: grid;
	grid-template-columns: repeat(3, minmax(0, 1fr));
	gap: 0.75rem;
}

.error {
	color: var(--color-error);
}

.waiting {
	color: var(--color-text-muted);
}
</style>
