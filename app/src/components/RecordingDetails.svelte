<script lang="ts">
import { tick } from 'svelte';

import type { RecordingDetails } from '../bindings/RecordingDetails';
import {
	describeEndReason,
	formatDuration,
	formatMoment,
	listLoadLeaderRows,
	listMemoryLeaderRows,
	nameRecording,
} from '../lib/format';
import type { RecordingLibrary } from '../lib/recordings.svelte';
import MetricChart from './MetricChart.svelte';
import ProcessTable from './ProcessTable.svelte';
import SummaryTable from './SummaryTable.svelte';

interface Props {
	details: RecordingDetails;
	isActive: boolean;
	library: RecordingLibrary;
}

let { details, isActive, library }: Props = $props();
const report = $derived(details.report);
const recording = $derived(report.recording);
const endReasonText = $derived(describeEndReason(recording.end_reason));
const savedName = $derived(recording.name ?? '');
let draftName = $derived(savedName);
let isConfirmingDelete = $state(false);
let askButton: HTMLButtonElement | undefined = $state();
let cancelButton: HTMLButtonElement | undefined = $state();

function renameRecordingFromForm(event: SubmitEvent): void {
	event.preventDefault();
	void library.rename(recording.id, draftName);
}

async function askDeleteConfirmation(): Promise<void> {
	isConfirmingDelete = true;
	await tick();
	cancelButton?.focus();
}

async function cancelDelete(): Promise<void> {
	isConfirmingDelete = false;
	await tick();
	askButton?.focus();
}
</script>

<article>
	<header>
		<h2>{nameRecording(recording)}</h2>
		<p class="muted">
			{formatMoment(recording.started_at_ms)} · {formatDuration(report.duration_ms)}
		</p>
		<form class="line" onsubmit={renameRecordingFromForm}>
			<label class="field">
				<span>Название</span>
				<input type="text" bind:value={draftName}>
			</label>
			<button type="submit">Переименовать</button>
		</form>
		<div class="line">
			{#if recording.ended_at_ms === null}
				<button type="button" onclick={() => library.select(recording.id)}>Обновить</button>
			{/if}
			{#if !isActive && isConfirmingDelete}
				<button type="button" class="danger" onclick={() => library.delete(recording.id)}>
					Удалить навсегда
				</button>
				<button type="button" bind:this={cancelButton} onclick={cancelDelete}>Отмена</button>
			{:else if !isActive}
				<button type="button" bind:this={askButton} onclick={askDeleteConfirmation}>Удалить</button>
			{/if}
		</div>
		{#if endReasonText}
			<p>Завершение: {endReasonText}</p>
		{/if}
		{#if report.missed_ms > 0}
			<p>Без замеров: {formatDuration(report.missed_ms)}</p>
		{/if}
	</header>

	<MetricChart samples={details.chart.samples} gapMs={details.chart.gap_ms} />

	{#if report.summary}
		<SummaryTable summary={report.summary} />
	{/if}

	{#if report.processes.by_load.length > 0}
		<ProcessTable
			title="Процессы по загрузке, % одного ядра"
			columns={['средняя', 'пик']}
			rows={listLoadLeaderRows(report.processes.by_load)}
		/>
	{/if}

	{#if report.processes.by_memory.length > 0}
		<ProcessTable
			title="Процессы по памяти"
			columns={['пик']}
			rows={listMemoryLeaderRows(report.processes.by_memory)}
		/>
	{/if}
</article>

<style>
article,
header {
	display: flex;
	flex-direction: column;
	gap: 0.75rem;
}

h2 {
	margin: 0;
	font-size: 1.15rem;
	overflow-wrap: anywhere;
}

p {
	margin: 0;
}

.line {
	display: flex;
	flex-wrap: wrap;
	align-items: center;
	gap: 0.5rem;
}

.field {
	display: flex;
	flex: 1;
	align-items: center;
	gap: 0.5rem;
}

input {
	flex: 1;
	min-width: 0;
}

.muted {
	color: var(--color-text-muted);
}

.danger {
	color: var(--color-error);
}
</style>
