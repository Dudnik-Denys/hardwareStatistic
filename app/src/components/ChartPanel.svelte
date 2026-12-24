<script lang="ts">
import type { HistoryRange } from '../bindings/HistoryRange';
import type { Sample } from '../bindings/Sample';
import { type ChartGroup, LOAD_GROUP, listPresentGroups } from '../lib/chartLines';
import MetricChart from './MetricChart.svelte';

interface Props {
	samples: Sample[];
	gapMs: number;
	timeRange?: HistoryRange;
	onSelect?: (range: HistoryRange) => void;
}

let { samples, gapMs, timeRange, onSelect }: Props = $props();
let chosenGroup = $state.raw<ChartGroup>(LOAD_GROUP);
const presentGroups = $derived(listPresentGroups(samples));
const shownGroup = $derived(
	presentGroups.includes(chosenGroup) ? chosenGroup : (presentGroups[0] ?? LOAD_GROUP),
);
</script>

<div class="chart-panel">
	<div class="groups">
		{#each presentGroups as group (group.title)}
			<button
				type="button"
				aria-pressed={group === shownGroup}
				onclick={() => (chosenGroup = group)}
			>
				{group.title}
			</button>
		{/each}
	</div>
	<MetricChart {samples} {gapMs} {timeRange} {onSelect} lines={shownGroup.lines} />
</div>

<style>
.chart-panel {
	display: flex;
	flex: 1;
	flex-direction: column;
	gap: 0.5rem;
}

.groups {
	display: flex;
	flex-wrap: wrap;
	gap: 0.25rem;
}
</style>
