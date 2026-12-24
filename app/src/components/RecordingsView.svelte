<script lang="ts">
import { formatDuration, formatMoment, nameRecording } from '../lib/format';
import type { RecordingControl, RecordingLibrary } from '../lib/recordings.svelte';
import RecordingDetails from './RecordingDetails.svelte';

interface Props {
	library: RecordingLibrary;
	control: RecordingControl;
}

const EMPTY_TEXT = 'Записей ещё нет';
const UNSELECTED_TEXT = 'Выберите запись в списке';
const ONGOING_DURATION = 'идёт';

let { library, control }: Props = $props();
</script>

{#if library.errorText}
	<p class="error" role="alert">{library.errorText}</p>
{/if}

{#if library.recordings.length > 0}
	<div class="layout">
		<ul>
			{#each library.recordings as recording (recording.id)}
				<li>
					<button
						type="button"
						aria-current={recording.id === library.selectedId}
						onclick={() => library.select(recording.id)}
					>
						<span class="name">{nameRecording(recording)}</span>
						<span class="muted">{formatMoment(recording.started_at_ms)}</span>
						<span class="muted">
							{recording.ended_at_ms === null
								? ONGOING_DURATION
								: formatDuration(recording.ended_at_ms - recording.started_at_ms)}
						</span>
					</button>
				</li>
			{/each}
		</ul>

		<div class="selected">
			{#if library.details}
				{#key library.details.report.recording.id}
					<RecordingDetails
						{library}
						details={library.details}
						isActive={control.active?.id === library.details.report.recording.id}
					/>
				{/key}
			{:else if library.selectedId === null}
				<p class="muted">{UNSELECTED_TEXT}</p>
			{/if}
		</div>
	</div>
{:else if !library.errorText}
	<p class="muted">{EMPTY_TEXT}</p>
{/if}

<style>
p {
	margin: 0;
}

.layout {
	display: grid;
	grid-template-columns: minmax(12rem, 16rem) minmax(0, 1fr);
	align-items: start;
	gap: 0.75rem;
}

ul {
	display: flex;
	flex-direction: column;
	gap: 0.5rem;
	margin: 0;
	padding: 0;
	list-style: none;
}

button {
	display: flex;
	flex-direction: column;
	gap: 0.25rem;
	width: 100%;
	padding: 0.5rem 0.75rem;
	font: inherit;
	text-align: left;
	color: var(--color-text);
	background: var(--color-surface);
	border: 1px solid var(--color-border);
	border-radius: 0.5rem;
}

button[aria-current="true"] {
	border-color: var(--color-accent);
	box-shadow: inset 0 0 0 1px var(--color-accent);
}

.name {
	overflow-wrap: anywhere;
}

.selected {
	min-width: 0;
}

.muted {
	color: var(--color-text-muted);
}

.error {
	color: var(--color-error);
}
</style>
