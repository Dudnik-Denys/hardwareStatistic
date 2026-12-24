import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';

import type { HistoryDetails } from '../bindings/HistoryDetails';
import type { HistoryRange } from '../bindings/HistoryRange';
import type { Recording } from '../bindings/Recording';
import type { RecordingDetails } from '../bindings/RecordingDetails';
import type { Sample } from '../bindings/Sample';
import type { Settings } from '../bindings/Settings';

// CONSTANTS:

const CommandName = {
	LIST_RECENT_SAMPLES: 'list_recent_samples',
	HISTORY_DETAILS: 'history_details',
	LIST_RECORDINGS: 'list_recordings',
	RECORDING_DETAILS: 'recording_details',
	ACTIVE_RECORDING: 'active_recording',
	START_RECORDING: 'start_recording',
	STOP_RECORDING: 'stop_recording',
	RENAME_RECORDING: 'rename_recording',
	DELETE_RECORDING: 'delete_recording',
	READ_SETTINGS: 'read_settings',
	SAVE_SETTINGS: 'save_settings',
	TAKE_REQUESTED_RECORDING: 'take_requested_recording',
} as const;

const EventName = {
	SAMPLE: 'sample',
	RECORDING_CHANGED: 'recording_changed',
	RECORDING_REQUESTED: 'recording_requested',
} as const;

// FUNCTIONS:

export function listRecentSamples(): Promise<Sample[]> {
	return invoke<Sample[]>(CommandName.LIST_RECENT_SAMPLES);
}

export function readHistoryDetails(range: HistoryRange): Promise<HistoryDetails> {
	return invoke<HistoryDetails>(CommandName.HISTORY_DETAILS, { range });
}

export function listRecordings(): Promise<Recording[]> {
	return invoke<Recording[]>(CommandName.LIST_RECORDINGS);
}

export function readRecordingDetails(recordingId: number): Promise<RecordingDetails> {
	return invoke<RecordingDetails>(CommandName.RECORDING_DETAILS, { id: recordingId });
}

export function readActiveRecording(): Promise<Recording | null> {
	return invoke<Recording | null>(CommandName.ACTIVE_RECORDING);
}

export function startRecording(name: string): Promise<Recording> {
	return invoke<Recording>(CommandName.START_RECORDING, { name });
}

export function stopRecording(): Promise<Recording> {
	return invoke<Recording>(CommandName.STOP_RECORDING);
}

export function renameRecording(recordingId: number, name: string): Promise<Recording> {
	return invoke<Recording>(CommandName.RENAME_RECORDING, { id: recordingId, name });
}

export function deleteRecording(recordingId: number): Promise<void> {
	return invoke<void>(CommandName.DELETE_RECORDING, { id: recordingId });
}

export function readSettings(): Promise<Settings> {
	return invoke<Settings>(CommandName.READ_SETTINGS);
}

export function saveSettings(settings: Settings): Promise<void> {
	return invoke<void>(CommandName.SAVE_SETTINGS, { settings });
}

export function takeRequestedRecording(): Promise<number | null> {
	return invoke<number | null>(CommandName.TAKE_REQUESTED_RECORDING);
}

export function subscribeSamples(onSample: (sample: Sample) => void): Promise<UnlistenFn> {
	return listen<Sample>(EventName.SAMPLE, (event) => onSample(event.payload));
}

export function subscribeRecordingChanges(
	onChange: (active: Recording | null) => void,
): Promise<UnlistenFn> {
	return listen<Recording | null>(EventName.RECORDING_CHANGED, (event) => onChange(event.payload));
}

export function subscribeRecordingRequests(onRequest: () => void): Promise<UnlistenFn> {
	return listen(EventName.RECORDING_REQUESTED, () => onRequest());
}

export function releaseSubscription(subscription: Promise<UnlistenFn>): void {
	void subscription.then(
		(unsubscribe) => unsubscribe(),
		() => undefined,
	);
}

export function describeError(error: unknown): string {
	const hasMessage =
		typeof error === 'object' &&
		error !== null &&
		'message' in error &&
		typeof error.message === 'string';
	return hasMessage ? String(error.message) : String(error);
}
