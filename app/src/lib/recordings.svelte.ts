import type { Recording } from '../bindings/Recording';
import type { RecordingDetails } from '../bindings/RecordingDetails';
import {
	deleteRecording,
	describeError,
	listRecordings,
	readActiveRecording,
	readRecordingDetails,
	releaseSubscription,
	renameRecording,
	startRecording,
	stopRecording,
	subscribeRecordingChanges,
	subscribeRecordingRequests,
	takeRequestedRecording,
} from './api';

// TYPES:

export interface RecordingScope {
	control: RecordingControl;
	library: RecordingLibrary;
	openReport: (recordingId: number) => void;
}

// CLASSES:

export class RecordingLibrary {
	recordings = $state.raw<Recording[]>([]);
	selectedId = $state<number | null>(null);
	details = $state.raw<RecordingDetails | null>(null);
	errorText = $state<string | null>(null);
	private listRequestCount = 0;

	async loadList(): Promise<void> {
		this.listRequestCount += 1;
		const requestNumber = this.listRequestCount;

		try {
			const recordings = await listRecordings();

			if (requestNumber === this.listRequestCount) {
				this.recordings = recordings;
			}
		} catch (error) {
			this.errorText = describeError(error);
		}
	}

	async select(recordingId: number): Promise<void> {
		if (this.details?.report.recording.id !== recordingId) {
			this.details = null;
		}
		this.selectedId = recordingId;
		this.errorText = null;
		await this.loadDetails();
	}

	async rename(recordingId: number, name: string): Promise<void> {
		this.errorText = null;
		try {
			await renameRecording(recordingId, name);
		} catch (error) {
			this.errorText = describeError(error);
		}
		await this.loadList();
		await this.loadDetails();
	}

	async delete(recordingId: number): Promise<void> {
		this.errorText = null;
		try {
			await deleteRecording(recordingId);
			this.clearSelection(recordingId);
		} catch (error) {
			this.errorText = describeError(error);
		}
		await this.loadList();
	}

	private async loadDetails(): Promise<void> {
		const recordingId = this.selectedId;
		if (recordingId === null) {
			return;
		}

		try {
			const details = await readRecordingDetails(recordingId);

			if (this.selectedId === recordingId) {
				this.details = details;
			}
		} catch (error) {
			if (this.selectedId === recordingId) {
				this.errorText = describeError(error);
			}
		}
	}

	private clearSelection(recordingId: number): void {
		if (this.selectedId === recordingId) {
			this.selectedId = null;
			this.details = null;
		}
	}
}

export class RecordingControl {
	active = $state.raw<Recording | null>(null);
	errorText = $state<string | null>(null);
	isPending = $state(false);
	private changeCount = 0;

	constructor(private readonly library: RecordingLibrary) {}

	applyChange(active: Recording | null): void {
		this.changeCount += 1;
		this.active = active;
		this.errorText = null;
	}

	async loadActive(): Promise<void> {
		const seenChanges = this.changeCount;

		try {
			const active = await readActiveRecording();

			if (seenChanges === this.changeCount) {
				this.active = active;
			}
		} catch (error) {
			this.errorText = describeError(error);
		}
	}

	start(name: string): Promise<Recording | null> {
		return this.runAction(() => startRecording(name));
	}

	stop(): Promise<Recording | null> {
		return this.runAction(() => stopRecording());
	}

	private async runAction(action: () => Promise<Recording>): Promise<Recording | null> {
		this.isPending = true;
		this.errorText = null;
		try {
			return await action();
		} catch (error) {
			this.errorText = describeError(error);
			return null;
		} finally {
			await this.loadActive();
			await this.library.loadList();
			this.isPending = false;
		}
	}
}

// FUNCTIONS:

export function connectRecordings(scope: RecordingScope): () => void {
	const subscriptions = [
		subscribeRecordingChanges((active) => {
			scope.control.applyChange(active);
			void scope.library.loadList();
		}),
		subscribeRecordingRequests(() => void openRequestedReport(scope)),
	];
	void loadRecordingsAfter(subscriptions, scope);
	return () => {
		for (const subscription of subscriptions) {
			releaseSubscription(subscription);
		}
	};
}

async function loadRecordingsAfter(
	subscriptions: Promise<unknown>[],
	scope: RecordingScope,
): Promise<void> {
	try {
		await Promise.all(subscriptions);
		await scope.control.loadActive();
		await scope.library.loadList();
		await openRequestedReport(scope);
	} catch (error) {
		scope.control.errorText = describeError(error);
	}
}

async function openRequestedReport(scope: RecordingScope): Promise<void> {
	try {
		const recordingId = await takeRequestedRecording();

		if (recordingId !== null) {
			scope.openReport(recordingId);
		}
	} catch (error) {
		scope.control.errorText = describeError(error);
	}
}
