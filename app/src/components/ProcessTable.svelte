<script lang="ts">
import type { TableRow } from '../lib/format';

interface Props {
	title: string;
	columns: string[];
	rows: TableRow[];
}

let { title, columns, rows }: Props = $props();
</script>

<section class="panel">
	<table>
		<caption>
			{title}
		</caption>
		<thead>
			<tr>
				<th scope="col" class="label">Процесс</th>
				{#each columns as column (column)}
					<th scope="col" class="value">{column}</th>
				{/each}
			</tr>
		</thead>
		<tbody>
			{#each rows as row (row.name)}
				<tr>
					<th scope="row" class="label">{row.name}</th>
					{#each row.values as value, index (index)}
						<td class="value">{value}</td>
					{/each}
				</tr>
			{/each}
		</tbody>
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
	table-layout: fixed;
	border-collapse: collapse;
	line-height: 1.6;
}

caption {
	margin-bottom: 0.5rem;
	font-weight: 600;
	text-align: left;
}

th {
	font-weight: normal;
}

thead th {
	color: var(--color-text-muted);
}

.label {
	text-align: left;
	overflow-wrap: anywhere;
}

.value {
	width: 7rem;
	text-align: right;
	vertical-align: top;
	font-variant-numeric: tabular-nums;
	white-space: nowrap;
}
</style>
