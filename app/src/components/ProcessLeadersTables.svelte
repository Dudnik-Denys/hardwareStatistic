<script lang="ts">
import type { ProcessLeaders } from '../bindings/ProcessLeaders';
import { listLoadLeaderRows, listMemoryLeaderRows } from '../lib/format';
import ProcessTable from './ProcessTable.svelte';

interface Props {
	processes: ProcessLeaders;
	loadPeakTitle: string;
}

let { processes, loadPeakTitle }: Props = $props();
</script>

{#if processes.by_load.length > 0}
	<ProcessTable
		title="Процессы по загрузке, % одного ядра"
		columns={['средняя', loadPeakTitle]}
		rows={listLoadLeaderRows(processes.by_load)}
	/>
{/if}

{#if processes.by_memory.length > 0}
	<ProcessTable
		title="Процессы по памяти"
		columns={['пик']}
		rows={listMemoryLeaderRows(processes.by_memory)}
	/>
{/if}
