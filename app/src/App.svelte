<script lang="ts">
import LiveChart from './components/LiveChart.svelte';
import MetricCard from './components/MetricCard.svelte';
import { listMetricCards } from './lib/format';
import { LiveSamples } from './lib/liveSamples.svelte';

const WAITING_TEXT = 'Жду первый замер…';

const liveSamples = new LiveSamples();
const latestSample = $derived(liveSamples.samples.at(-1));
const cards = $derived(latestSample ? listMetricCards(latestSample.metrics) : []);

$effect(() => liveSamples.connect());
</script>

<main>
	{#if liveSamples.errorText}
		<p class="error">{liveSamples.errorText}</p>
	{/if}

	{#if latestSample}
		<div class="cards">
			{#each cards as card (card.title)}
				<MetricCard title={card.title} rows={card.rows} />
			{/each}
		</div>
		<LiveChart samples={liveSamples.samples} />
	{:else if !liveSamples.errorText}
		<p class="waiting">{WAITING_TEXT}</p>
	{/if}
</main>

<style>
main {
	display: flex;
	flex-direction: column;
	gap: 0.75rem;
	box-sizing: border-box;
	min-height: 100vh;
	padding: 0.75rem;
}

p {
	margin: 0;
}

.cards {
	display: grid;
	grid-template-columns: repeat(auto-fill, minmax(14rem, 1fr));
	gap: 0.75rem;
}

.error {
	color: var(--color-error);
}

.waiting {
	color: var(--color-text-muted);
}
</style>
