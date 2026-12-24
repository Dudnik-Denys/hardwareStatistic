<script lang="ts">
import type { MetricsSummary } from '../bindings/MetricsSummary';
import { listSummaryGroups } from '../lib/format';

interface Props {
	summary: MetricsSummary;
}

const COLUMNS = ['минимум', 'среднее', 'максимум'];

let { summary }: Props = $props();
const groups = $derived(listSummaryGroups(summary));
</script>

<section class="panel">
	<table>
		<thead>
			<tr>
				<th scope="col" class="label">Показатель</th>
				{#each COLUMNS as column (column)}
					<th scope="col" class="value">{column}</th>
				{/each}
			</tr>
		</thead>
		{#each groups as group (group.title)}
			<tbody>
				<tr>
					<th scope="rowgroup" colspan={COLUMNS.length + 1} class="group">{group.title}</th>
				</tr>
				{#each group.rows as row (row.name)}
					<tr>
						<th scope="row" class="label">{row.name}</th>
						{#each row.values as value, index (index)}
							<td class="value">{value}</td>
						{/each}
					</tr>
				{/each}
			</tbody>
		{/each}
	</table>
</section>

<style>
.panel {
	padding: 0.75rem;
	background: var(--color-surface);
	border: 1px solid var(--color-border);
	border-radius: 0.5rem;
}

table {
	width: 100%;
	border-collapse: collapse;
	line-height: 1.6;
}

th {
	font-weight: normal;
}

.group {
	padding-top: 0.5rem;
	font-weight: 600;
	text-align: left;
}

.label {
	color: var(--color-text-muted);
	text-align: left;
}

.value {
	text-align: right;
	font-variant-numeric: tabular-nums;
	white-space: nowrap;
}

thead .value {
	color: var(--color-text-muted);
}
</style>
