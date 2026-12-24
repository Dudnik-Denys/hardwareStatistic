import type { HistoryDetails } from '../bindings/HistoryDetails';
import type { HistoryRange } from '../bindings/HistoryRange';
import { describeError, readHistoryDetails } from './api';
import { HistoryConst, HistoryPeriod } from './constants';

// TYPES:

export interface ShownHistory {
	details: HistoryDetails;
	period: HistoryPeriod | null;
	path: HistoryStep[];
}

export interface HistoryStep {
	range: HistoryRange;
	period: HistoryPeriod | null;
	isCurrent: boolean;
}

interface HistoryRequest {
	range: HistoryRange;
	period: HistoryPeriod | null;
	path: HistoryStep[];
}

// CLASSES:

export class HistoryStore {
	shown = $state.raw<ShownHistory | null>(null);
	errorText = $state<string | null>(null);
	private requestCount = 0;

	async openPeriod(period: HistoryPeriod): Promise<void> {
		const range = buildCurrentRange(HistoryConst.SPAN_MS[period]);
		await this.load({ range, period, path: [] });
	}

	async refresh(): Promise<void> {
		const shown = this.shown;

		if (shown === null) {
			await this.openPeriod(HistoryPeriod.Day);
		} else if (!shown.details.coverage.has_later) {
			const range = buildCurrentRange(measureSpan(shown.details.range));
			await this.load({ range, period: shown.period, path: shown.path });
		}
	}

	async showEarlier(): Promise<void> {
		await this.showShifted(buildEarlierRange);
	}

	async showLater(): Promise<void> {
		await this.showShifted(buildLaterRange);
	}

	async openSelection(range: HistoryRange): Promise<void> {
		const shown = this.shown;

		if (shown) {
			const path = [...shown.path, rememberStep(shown)];
			await this.load({ range, period: null, path });
		}
	}

	async goBack(): Promise<void> {
		const path = this.shown?.path ?? [];
		const step = path.at(-1);

		if (step) {
			const range = restoreRange(step);
			await this.load({ range, period: step.period, path: path.slice(0, -1) });
		}
	}

	private async showShifted(shift: (range: HistoryRange) => HistoryRange): Promise<void> {
		const shown = this.shown;

		if (shown) {
			const range = shift(shown.details.range);
			await this.load({ range, period: shown.period, path: [] });
		}
	}

	private async load({ range, period, path }: HistoryRequest): Promise<void> {
		this.requestCount += 1;
		const requestNumber = this.requestCount;
		this.errorText = null;

		try {
			const details = await readHistoryDetails(range);

			if (requestNumber === this.requestCount) {
				this.shown = { details, period, path };
			}
		} catch (error) {
			if (requestNumber === this.requestCount) {
				this.errorText = describeError(error);
			}
		}
	}
}

// FUNCTIONS:

function buildCurrentRange(spanMs: number): HistoryRange {
	const nowMs = Date.now();
	return { from_ms: nowMs - spanMs, to_ms: nowMs };
}

function measureSpan(range: HistoryRange): number {
	return range.to_ms - range.from_ms;
}

function buildEarlierRange(range: HistoryRange): HistoryRange {
	return { from_ms: range.from_ms - measureSpan(range), to_ms: range.from_ms };
}

function buildLaterRange(range: HistoryRange): HistoryRange {
	const spanMs = measureSpan(range);
	const toMs = Math.min(range.to_ms + spanMs, Date.now());
	return { from_ms: toMs - spanMs, to_ms: toMs };
}

function rememberStep({ details, period }: ShownHistory): HistoryStep {
	return { range: details.range, period, isCurrent: !details.coverage.has_later };
}

function restoreRange({ range, isCurrent }: HistoryStep): HistoryRange {
	return isCurrent ? buildCurrentRange(measureSpan(range)) : range;
}
