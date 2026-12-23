/**
 * Расход токенов и примерная стоимость по журналам сессий Claude Code — для скилла /usage-track.
 *
 * bun .claude/skills/usage-track/usage.ts sessions
 *   последние сессии проекта: id, время последней записи, первый запрос пользователя.
 * bun .claude/skills/usage-track/usage.ts report <сессия | current> <от ISO> <до ISO | now> [граница ISO=метка …]
 *   таблица Markdown: этапы (между границами) × роль (основной агент, тип субагента) × модель.
 *
 * Журналы: ~/.claude/projects/<путь проекта через «-»>/<сессия>.jsonl, субагенты — <сессия>/subagents/.
 * Подсчёт по журналам примерно на 5% ниже оценки /usage: часть служебных запросов в журнал не пишется.
 */
import { existsSync, readdirSync, readFileSync, statSync } from 'node:fs';
import { homedir } from 'node:os';
import { join } from 'node:path';

/** Цены API, $ за 1 млн токенов: вход, выход (на 2026-11; источник — страница цен Anthropic). */
const PRICES = {
	opus: { input: 4, output: 20 },
	sonnet: { input: 2, output: 10 },
	haiku: { input: 0.1, output: 0.5 },
} as const;
/** Чтение из кеша — в 20 раз дешевле входа; запись — 1.25× входа (кеш на 5 минут) или 2× (на час). */
const CACHE_READ_FACTOR = 0.05;
const CACHE_WRITE_5M_FACTOR = 1.25;
const CACHE_WRITE_1H_FACTOR = 2;
const TOKENS_PER_PRICE_UNIT = 1_000_000;
/** Сколько сессий показывать в `sessions` и сколько символов первого запроса. */
const SESSIONS_SHOWN = 8;
const PROMPT_PREVIEW_LENGTH = 80;
const MAIN_ROLE = 'основной агент';

type ModelFamily = keyof typeof PRICES;

interface UsageRecord {
	timestamp: string;
	role: string;
	model: ModelFamily;
	input: number;
	output: number;
	cacheRead: number;
	cacheWrite5m: number;
	cacheWrite1h: number;
}

interface Totals {
	requests: number;
	output: number;
	cacheRead: number;
	cacheWrite: number;
	cost: number;
}

const projectDir = join(
	homedir(),
	'.claude',
	'projects',
	process.cwd().replace(/[^A-Za-z0-9]/g, '-'),
);

function modelFamily(model: string): ModelFamily | undefined {
	return (Object.keys(PRICES) as ModelFamily[]).find((family) => model.includes(family));
}

function readJsonLines(file: string): Record<string, unknown>[] {
	return readFileSync(file, 'utf8')
		.split('\n')
		.filter(Boolean)
		.flatMap((line) => {
			try {
				return [JSON.parse(line) as Record<string, unknown>];
			} catch {
				return [];
			}
		});
}

function numberField(source: Record<string, unknown> | undefined, key: string): number {
	const value = source?.[key];
	return typeof value === 'number' ? value : 0;
}

function agentRole(agentFile: string): string {
	const metaFile = agentFile.replace(/\.jsonl$/, '.meta.json');
	if (!existsSync(metaFile)) return 'субагент';
	let type = 'субагент';
	try {
		const meta = JSON.parse(readFileSync(metaFile, 'utf8')) as { agentType?: unknown };
		if (typeof meta.agentType === 'string') type = meta.agentType;
	} catch {
		// Повреждённый .meta.json — роль неизвестна, считаем просто субагентом.
	}
	return type.startsWith('research-') ? 'research-*' : type;
}

function sessionFiles(session: string): { file: string; role: string }[] {
	const files = [{ file: join(projectDir, `${session}.jsonl`), role: MAIN_ROLE }];
	const agentsDir = join(projectDir, session, 'subagents');
	if (existsSync(agentsDir)) {
		for (const name of readdirSync(agentsDir)) {
			if (!name.endsWith('.jsonl')) continue;
			const file = join(agentsDir, name);
			files.push({ file, role: agentRole(file) });
		}
	}
	return files;
}

/** Записи с usage; одно сообщение API пишется в журнал по разу на блок ответа — считаем его один раз. */
function usageRecords(session: string): UsageRecord[] {
	const records: UsageRecord[] = [];
	for (const { file, role } of sessionFiles(session)) {
		const seen = new Set<string>();
		for (const entry of readJsonLines(file)) {
			const id = readMessageId(entry);
			if (!id || seen.has(id)) continue;

			seen.add(id);
			const record = toUsageRecord(entry, role);
			if (record) records.push(record);
		}
	}
	return records;
}

function readMessageId(entry: Record<string, unknown>): string | null {
	const message = entry.message as Record<string, unknown> | undefined;
	if (entry.type !== 'assistant' || !message?.usage) return null;

	return String(message.id ?? entry.requestId);
}

function toUsageRecord(entry: Record<string, unknown>, role: string): UsageRecord | null {
	const message = entry.message as Record<string, unknown>;
	const usage = message.usage as Record<string, unknown>;
	const model = modelFamily(String(message.model ?? ''));
	if (!model) return null;

	const cacheCreation = usage.cache_creation as Record<string, unknown> | undefined;
	const cacheWrite = numberField(usage, 'cache_creation_input_tokens');
	return {
		timestamp: String(entry.timestamp),
		role,
		model,
		input: numberField(usage, 'input_tokens'),
		output: numberField(usage, 'output_tokens'),
		cacheRead: numberField(usage, 'cache_read_input_tokens'),
		cacheWrite5m: cacheCreation
			? numberField(cacheCreation, 'ephemeral_5m_input_tokens')
			: cacheWrite,
		cacheWrite1h: cacheCreation ? numberField(cacheCreation, 'ephemeral_1h_input_tokens') : 0,
	};
}

function cost(record: UsageRecord): number {
	const { input, output } = PRICES[record.model];
	const dollars =
		record.input * input +
		record.output * output +
		record.cacheRead * input * CACHE_READ_FACTOR +
		record.cacheWrite5m * input * CACHE_WRITE_5M_FACTOR +
		record.cacheWrite1h * input * CACHE_WRITE_1H_FACTOR;
	return dollars / TOKENS_PER_PRICE_UNIT;
}

/** Текущая сессия — из окружения Claude Code; без него — журнал, изменённый последним. */
function currentSession(): string {
	return process.env.CLAUDE_CODE_SESSION_ID ?? latestSession();
}

function latestSession(): string {
	const [latest] = listSessions();
	if (!latest) throw new Error(`Нет журналов в ${projectDir}`);
	return latest.id;
}

function listSessions(): { id: string; modified: Date }[] {
	return readdirSync(projectDir)
		.filter((name) => name.endsWith('.jsonl'))
		.map((name) => ({
			id: name.replace(/\.jsonl$/, ''),
			modified: statSync(join(projectDir, name)).mtime,
		}))
		.sort((left, right) => right.modified.getTime() - left.modified.getTime());
}

function firstPrompt(session: string): string {
	for (const entry of readJsonLines(join(projectDir, `${session}.jsonl`))) {
		const message = entry.message as { content?: unknown } | undefined;
		if (entry.type !== 'user' || entry.isMeta || typeof message?.content !== 'string') continue;
		if (message.content.startsWith('<')) continue;
		return message.content.replace(/\s+/g, ' ').slice(0, PROMPT_PREVIEW_LENGTH);
	}
	return '';
}

function formatTokens(value: number): string {
	return value >= TOKENS_PER_PRICE_UNIT
		? `${(value / TOKENS_PER_PRICE_UNIT).toFixed(2)}M`
		: `${(value / 1000).toFixed(1)}k`;
}

interface ReportParams {
	sessionArg: string;
	from: string;
	to: string;
	boundaries: string[];
}

function addTo(map: Map<string, Totals>, key: string, record: UsageRecord): void {
	const totals = map.get(key) ?? { requests: 0, output: 0, cacheRead: 0, cacheWrite: 0, cost: 0 };
	totals.requests += 1;
	totals.output += record.output;
	totals.cacheRead += record.cacheRead;
	totals.cacheWrite += record.cacheWrite5m + record.cacheWrite1h;
	totals.cost += cost(record);
	map.set(key, totals);
}

function report({ sessionArg, from, to, boundaries }: ReportParams): void {
	const session = sessionArg === 'current' ? currentSession() : sessionArg;
	const until = to === 'now' ? new Date().toISOString() : to;
	const stages = boundaries
		.map((boundary) => {
			const [time = '', label = time] = boundary.split('=');
			return { time: new Date(time).toISOString(), label };
		})
		.sort((left, right) => left.time.localeCompare(right.time));
	const fromIso = new Date(from).toISOString();
	const untilIso = new Date(until).toISOString();
	const stageOf = (timestamp: string) =>
		stages.filter((stage) => stage.time <= timestamp).at(-1)?.label ?? 'весь отрезок';

	const rows = new Map<string, Totals>();
	const stageTotals = new Map<string, Totals>();
	const all = new Map<string, Totals>();
	for (const record of usageRecords(session)) {
		if (record.timestamp < fromIso || record.timestamp >= untilIso) continue;
		const stage = stageOf(record.timestamp);
		addTo(rows, [stage, record.role, record.model].join('\t'), record);
		addTo(stageTotals, stage, record);
		addTo(all, 'всего', record);
	}

	const line = (cells: string[]) => `| ${cells.join(' | ')} |`;
	const numbers = (totals: Totals) => [
		String(totals.requests),
		formatTokens(totals.output),
		formatTokens(totals.cacheRead),
		formatTokens(totals.cacheWrite),
		`$${totals.cost.toFixed(2)}`,
	];
	console.log(`Сессия ${session}, ${fromIso} → ${untilIso}\n`);
	console.log(
		line(['Этап', 'Роль', 'Модель', 'Запросов', 'Выход', 'Чтение кеша', 'Запись кеша', '$']),
	);
	console.log(line(Array(8).fill('---')));
	for (const [key, totals] of [...rows].sort(([left], [right]) => left.localeCompare(right))) {
		console.log(line([...key.split('\t'), ...numbers(totals)]));
	}
	for (const [stage, totals] of stageTotals) {
		console.log(line([`**${stage}**`, '', '', ...numbers(totals)]));
	}
	const total = all.get('всего');
	if (total) console.log(line(['**всего**', '', '', ...numbers(total)]));
}

const [command, ...args] = process.argv.slice(2);
if (command === 'sessions') {
	for (const { id, modified } of listSessions().slice(0, SESSIONS_SHOWN)) {
		console.log(`${id}  ${modified.toISOString()}  ${firstPrompt(id)}`);
	}
} else if (command === 'report' && args.length >= 3) {
	const [session = '', from = '', to = '', ...boundaries] = args;
	report({ sessionArg: session, from, to, boundaries });
} else {
	console.error(
		'Использование: usage.ts sessions | usage.ts report <сессия|current> <от ISO> <до ISO|now> [ISO=метка …]',
	);
	process.exit(1);
}
