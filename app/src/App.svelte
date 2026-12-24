<script lang="ts">
import HistoryView from './components/HistoryView.svelte';
import LiveView from './components/LiveView.svelte';
import RecordingControls from './components/RecordingControls.svelte';
import RecordingsView from './components/RecordingsView.svelte';
import SettingsView from './components/SettingsView.svelte';
import { AppTab } from './lib/constants';
import { HistoryStore } from './lib/history.svelte';
import { LiveSamples } from './lib/liveSamples.svelte';
import { connectRecordings, RecordingControl, RecordingLibrary } from './lib/recordings.svelte';

const TABS = [
	{ tab: AppTab.Live, title: 'Сейчас' },
	{ tab: AppTab.History, title: 'История' },
	{ tab: AppTab.Recordings, title: 'Записи' },
	{ tab: AppTab.Settings, title: 'Настройки' },
];

const liveSamples = new LiveSamples();
const historyStore = new HistoryStore();
const library = new RecordingLibrary();
const control = new RecordingControl(library);
let activeTab = $state<AppTab>(AppTab.Live);

$effect(() => liveSamples.connect());
$effect(() => connectRecordings({ control, library, openReport }));

function openReport(recordingId: number): void {
	activeTab = AppTab.Recordings;
	void library.select(recordingId);
}
</script>

<main>
	<RecordingControls {control} onStopped={openReport} />

	<nav>
		{#each TABS as item (item.tab)}
			<button
				type="button"
				aria-current={item.tab === activeTab ? 'page' : undefined}
				onclick={() => (activeTab = item.tab)}
			>
				{item.title}
			</button>
		{/each}
	</nav>

	{#if activeTab === AppTab.Live}
		<LiveView samples={liveSamples.samples} errorText={liveSamples.errorText} />
	{:else if activeTab === AppTab.History}
		<HistoryView store={historyStore} />
	{:else if activeTab === AppTab.Recordings}
		<RecordingsView {library} {control} />
	{:else}
		<SettingsView />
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

nav {
	display: flex;
	gap: 0.25rem;
	border-bottom: 1px solid var(--color-border);
}

button {
	padding: 0.25rem 0.75rem;
	font: inherit;
	color: var(--color-text-muted);
	background: none;
	border: none;
	border-bottom: 2px solid transparent;
}

button[aria-current="page"] {
	color: var(--color-text);
	border-bottom-color: var(--color-accent);
}
</style>
