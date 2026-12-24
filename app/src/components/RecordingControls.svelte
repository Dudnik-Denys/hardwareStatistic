<script lang="ts">
import { tick } from 'svelte';

import { formatDuration, nameRecording } from '../lib/format';
import type { RecordingControl } from '../lib/recordings.svelte';

interface Props {
	control: RecordingControl;
	onStopped: (recordingId: number) => void;
}

const TICK_MS = 1000;

let { control, onStopped }: Props = $props();
let draftName = $state('');
let nowMs = $state(Date.now());
let startButton: HTMLButtonElement | undefined = $state();
let stopButton: HTMLButtonElement | undefined = $state();

$effect(() => {
	if (control.active) {
		nowMs = Date.now();
		const timer = setInterval(() => {
			nowMs = Date.now();
		}, TICK_MS);
		return () => clearInterval(timer);
	}
});

async function startRecordingFromForm(event: SubmitEvent): Promise<void> {
	event.preventDefault();
	if (await control.start(draftName)) {
		draftName = '';
	}
	await focusAction();
}

async function stopActiveRecording(): Promise<void> {
	const stopped = await control.stop();

	if (stopped) {
		onStopped(stopped.id);
	}
	await focusAction();
}

async function focusAction(): Promise<void> {
	await tick();
	(stopButton ?? startButton)?.focus();
}
</script>

<section class="controls">
	{#if control.active}
		<div class="line">
			<span class="mark" aria-hidden="true">●</span>
			<span class="name">{nameRecording(control.active)}</span>
			<span class="elapsed">{formatDuration(nowMs - control.active.started_at_ms)}</span>
			<button
				type="button"
				bind:this={stopButton}
				disabled={control.isPending}
				onclick={stopActiveRecording}
			>
				Остановить запись
			</button>
		</div>
	{:else}
		<form class="line" onsubmit={startRecordingFromForm}>
			<label class="field">
				<span>Название записи</span>
				<input type="text" placeholder="необязательно" bind:value={draftName}>
			</label>
			<button type="submit" bind:this={startButton} disabled={control.isPending}>
				Начать запись
			</button>
		</form>
	{/if}

	{#if control.errorText}
		<p class="error" role="alert">{control.errorText}</p>
	{/if}
</section>

<style>
.controls {
	padding: 0.75rem;
	background: var(--color-surface);
	border: 1px solid var(--color-border);
	border-radius: 0.5rem;
}

.line {
	display: flex;
	align-items: center;
	gap: 0.75rem;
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

.mark {
	color: var(--color-recording);
}

.name {
	flex: 1;
	min-width: 0;
	overflow-wrap: anywhere;
}

.elapsed {
	font-variant-numeric: tabular-nums;
}

.error {
	margin: 0.5rem 0 0;
	color: var(--color-error);
}
</style>
