<script lang="ts">
import { SettingsConst } from '../lib/constants';
import { parseHours, SettingsStore } from '../lib/settings.svelte';

const store = new SettingsStore();

$effect(() => {
	void store.load();
});

function changeAutoStopEnabled(input: HTMLInputElement): void {
	const settings = store.current;

	if (settings) {
		const autoStop = { ...settings.auto_stop, is_enabled: input.checked };
		void store.save({ ...settings, auto_stop: autoStop });
	}
}

function changeAutoStopHours(input: HTMLInputElement): void {
	const settings = store.current;

	if (!settings) {
		return;
	}

	const hours = parseHours(input.value);

	if (hours === null) {
		store.rejectHours();
		input.value = String(settings.auto_stop.hours);
		return;
	}

	void store.save({ ...settings, auto_stop: { ...settings.auto_stop, hours } });
}
</script>

<section class="panel">
	{#if store.current}
		<label>
			<input
				type="checkbox"
				checked={store.current.auto_stop.is_enabled}
				onchange={(event) => changeAutoStopEnabled(event.currentTarget)}
			>
			Останавливать запись автоматически
		</label>
		<label>
			Через
			<input
				type="number"
				min={SettingsConst.AUTO_STOP_HOURS_MIN}
				max={SettingsConst.AUTO_STOP_HOURS_MAX}
				step="1"
				value={store.current.auto_stop.hours}
				disabled={!store.current.auto_stop.is_enabled}
				onchange={(event) => changeAutoStopHours(event.currentTarget)}
			>
			часов
		</label>
	{/if}

	{#if store.errorText}
		<p class="error" role="alert">{store.errorText}</p>
	{/if}
</section>

<style>
.panel {
	display: flex;
	flex-direction: column;
	align-items: flex-start;
	gap: 0.75rem;
	padding: 0.75rem;
	background: var(--color-surface);
	border: 1px solid var(--color-border);
	border-radius: 0.5rem;
}

label {
	display: flex;
	align-items: center;
	gap: 0.5rem;
}

input[type="number"] {
	width: 5rem;
}

.error {
	margin: 0;
	color: var(--color-error);
}
</style>
