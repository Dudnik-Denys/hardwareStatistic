// TYPES:

export enum AppTab {
	Live = 'live',
	History = 'history',
	Recordings = 'recordings',
	Settings = 'settings',
}

export enum HistoryPeriod {
	Hour = 'hour',
	Day = 'day',
	Week = 'week',
	Month = 'month',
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
	// Пиксели: в стандартные 50 не помещается «100 °C».
	AXIS_SIZE_NARROW: 60,
	// Пиксели: подписи вида «1023,0 МБ/с» в стандартную ширину оси не помещаются.
	AXIS_SIZE_WIDE: 95,
	// Во сколько раз верх оси, начинающейся с нуля, выше наибольшего значения.
	AXIS_HEADROOM: 1.1,
	// Байты: верх оси, когда все значения нулевые.
	BYTES_TOP_MIN: 1024,
	// Делений осей байт: степени двойки от 1 байта до 512 ГБ, с десятичными подписи некруглые.
	BYTE_STEP_COUNT: 40,
	// Ватты: верх оси, когда все значения нулевые.
	WATTS_TOP_MIN: 1,
} as const;

export const HistoryConst = {
	// Миллисекунды; месяц — 30 дней, самый длинный отрезок, HISTORY_SPAN_MAX в ядре.
	SPAN_MS: {
		[HistoryPeriod.Hour]: 3_600_000,
		[HistoryPeriod.Day]: 86_400_000,
		[HistoryPeriod.Week]: 604_800_000,
		[HistoryPeriod.Month]: 2_592_000_000,
	},
} as const;

export const SettingsConst = {
	// Часы: те же границы проверяет ядро (constants.rs).
	AUTO_STOP_HOURS_MIN: 1,
	AUTO_STOP_HOURS_MAX: 168,
} as const;
