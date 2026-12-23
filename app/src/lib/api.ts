import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';

import type { Sample } from '../bindings/Sample';

// CONSTANTS:

const LIST_RECENT_SAMPLES_COMMAND = 'list_recent_samples';
const SAMPLE_EVENT = 'sample';

// FUNCTIONS:

export function listRecentSamples(): Promise<Sample[]> {
	return invoke<Sample[]>(LIST_RECENT_SAMPLES_COMMAND);
}

export function subscribeSamples(onSample: (sample: Sample) => void): Promise<UnlistenFn> {
	return listen<Sample>(SAMPLE_EVENT, (event) => onSample(event.payload));
}

export function describeError(error: unknown): string {
	const hasMessage =
		typeof error === 'object' &&
		error !== null &&
		'message' in error &&
		typeof error.message === 'string';
	return hasMessage ? String(error.message) : String(error);
}
