import type { Settings } from '../bindings/Settings';
import { describeError, readSettings, saveSettings } from './api';
import { SettingsConst } from './constants';

// CONSTANTS:

const INVALID_HOURS_TEXT = `Срок — целое число часов от ${SettingsConst.AUTO_STOP_HOURS_MIN} до ${SettingsConst.AUTO_STOP_HOURS_MAX}`;

// CLASSES:

export class SettingsStore {
	current = $state.raw<Settings | null>(null);
	errorText = $state<string | null>(null);

	async load(): Promise<void> {
		try {
			this.current = await readSettings();
		} catch (error) {
			this.errorText = describeError(error);
		}
	}

	async save(settings: Settings): Promise<void> {
		const previous = this.current;
		this.current = settings;
		this.errorText = null;

		try {
			await saveSettings(settings);
		} catch (error) {
			this.errorText = describeError(error);
			this.current = previous;
			await this.load();
		}
	}

	rejectHours(): void {
		this.errorText = INVALID_HOURS_TEXT;
	}
}

// FUNCTIONS:

export function parseHours(text: string): number | null {
	const hours = Number(text);
	const isAllowed =
		Number.isInteger(hours) &&
		hours >= SettingsConst.AUTO_STOP_HOURS_MIN &&
		hours <= SettingsConst.AUTO_STOP_HOURS_MAX;
	return isAllowed ? hours : null;
}
