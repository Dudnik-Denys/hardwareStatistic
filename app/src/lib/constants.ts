// TYPES:

export enum AppTab {
	Live = 'live',
	Recordings = 'recordings',
	Settings = 'settings',
}

// CONSTANTS:

export const MS_PER_SECOND = 1000;

export const ChartConst = {
	POINTS_MAX: 300,
	// Пиксели.
	HEIGHT_MIN: 160,
	// Пиксели: подпись времени с секундами шире стандартного шага uPlot.
	TIME_LABEL_SPACE: 80,
	// Пиксели.
	LINE_WIDTH: 1.5,
	PERCENT_MIN: 0,
	PERCENT_MAX: 100,
	// Миллисекунды: три фоновых интервала замера, BACKGROUND_INTERVAL в ядре.
	LIVE_GAP_MS: 15_000,
} as const;

export const SettingsConst = {
	// Часы: те же границы проверяет ядро (constants.rs).
	AUTO_STOP_HOURS_MIN: 1,
	AUTO_STOP_HOURS_MAX: 168,
} as const;
