<script lang="ts">
import type { MetricRow } from '../lib/format';

interface Props {
	title: string;
	rows: MetricRow[];
}

let { title, rows }: Props = $props();
</script>

<section class="card">
	<h2>{title}</h2>
	<dl>
		{#each rows as row (row.name)}
			<div class="row">
				<dt>{row.name}</dt>
				<dd>{row.value}</dd>
			</div>
		{/each}
	</dl>
</section>

<style>
.card {
	padding: 0.75rem;
	background: var(--color-surface);
	border: 1px solid var(--color-border);
	border-radius: 0.5rem;
}

h2 {
	margin: 0 0 0.5rem;
	font-size: 1rem;
}

dl {
	margin: 0;
}

.row {
	display: flex;
	justify-content: space-between;
	gap: 0.75rem;
	line-height: 1.6;
}

dt {
	color: var(--color-text-muted);
}

dd {
	margin: 0;
	font-variant-numeric: tabular-nums;
	white-space: nowrap;
}
</style>
