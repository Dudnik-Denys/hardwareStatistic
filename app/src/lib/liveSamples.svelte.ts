import type { Sample } from '../bindings/Sample';
import { describeError, listRecentSamples, subscribeSamples } from './api';
import { ChartConst } from './constants';

// CLASSES:

export class LiveSamples {
	samples = $state.raw<Sample[]>([]);
	errorText = $state<string | null>(null);

	connect(): () => void {
		const subscription = subscribeSamples((sample) => this.addSamples([sample]));
		void this.loadRecentAfter(subscription);
		return () => {
			void subscription.then(
				(unsubscribe) => unsubscribe(),
				() => undefined,
			);
		};
	}

	private async loadRecentAfter(subscription: Promise<unknown>): Promise<void> {
		try {
			await subscription;
			this.addSamples(await listRecentSamples());
		} catch (error) {
			this.errorText = describeError(error);
		}
	}

	private addSamples(incoming: Sample[]): void {
		this.samples = mergeSamples(this.samples, incoming);
	}
}

// FUNCTIONS:

function mergeSamples(current: Sample[], incoming: Sample[]): Sample[] {
	const byTime = new Map([...current, ...incoming].map((sample) => [sample.taken_at_ms, sample]));
	const ordered = [...byTime.values()].sort((left, right) => left.taken_at_ms - right.taken_at_ms);
	return ordered.slice(-ChartConst.POINTS_MAX);
}
