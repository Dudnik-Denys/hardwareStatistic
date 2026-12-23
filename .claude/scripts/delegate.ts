// Служебный скрипт одним файлом: превышение лимита имён — файловые функции node:fs.
/**
 * Маршрутизатор внешних исполнителей (Antigravity, Codex) по цепочке с учётом остатка лимитов.
 * Код по спеку сначала пишет субагент `implementer` (Sonnet), `implement` — запасной путь, когда его
 * лимит исчерпан; прогоны `check` при исчерпанной цепочке возвращаются субагенту `checker`.
 * Схема и пороги — `.claude/CLAUDE.md`, «Распределение работы», и `.claude/delegation.md`.
 *
 * bun .claude/scripts/delegate.ts implement <спек.md> [--note "текст"] [--continue] [--first neon|sol] — код по спеку
 *   --continue — часть уже сделана (ответ на вопрос, замечания ревью): исполнитель начинает с git diff
 * bun .claude/scripts/delegate.ts check <static|unit|integration> [модуль] [-- флаги]  — прогоны
 *   команды режимов — CHECK_COMMANDS
 * bun .claude/scripts/delegate.ts limits                                 — остатки лимитов
 * bun .claude/scripts/delegate.ts allow-claude checker                   — разрешить субагента Claude
 *   на 30 минут в обход внешних исполнителей (только по прямой просьбе пользователя)
 *
 * Последняя строка вывода — `STATUS: done | question | failed | claude checker`.
 */
import { spawnSync } from 'node:child_process';
import {
	appendFileSync,
	existsSync,
	mkdirSync,
	readdirSync,
	readFileSync,
	rmSync,
	statSync,
	writeFileSync,
} from 'node:fs';
import { homedir, tmpdir } from 'node:os';
import { join, relative, resolve } from 'node:path';

import {
	GUARDED_AGENTS,
	type GuardedAgent,
	grantClaudeAgent,
	isGuardedAgent,
} from './delegate-permit.ts';

type Role = 'implement' | 'check';
type Pool = 'gemini' | 'codex';
type Cli = 'agy' | 'codex';
type Outcome = 'done' | 'question' | 'failed' | 'limit';

type ExecutorName = 'sol' | 'neon' | 'luna' | 'helium';

interface Executor {
	name: string;
	cli: Cli;
	model: string;
	effort?: string;
	pool: Pool;
	minFiveHour: number;
	minWeekly: number;
}

interface Remaining {
	fiveHour: number | null;
	weekly: number | null;
}

interface RunResult {
	outcome: Outcome;
	message: string;
	seconds: number;
}

interface StepLog {
	executor: string;
	before: string;
	after: string;
	spent: string;
	result: string;
}

const REPO = resolve(import.meta.dir, '..', '..');
const LOG_ROOT = join(tmpdir(), 'hardware-statistic-delegate');
const CODEX_SESSIONS = join(homedir(), '.codex', 'sessions');
const RESOURCE_LOCK = join(LOG_ROOT, 'shared-resource.lock');
const RESOURCE_LOCK_WAIT_MS = 30 * 60 * 1000;
const RESOURCE_LOCK_POLL_MS = 5000;
const MESSAGE_MAX_CHARS = 6000;
const FAILURE_LINES_MAX = 80;
const EXECUTOR_ENV = { ...process.env, BUN_OPTIONS: '--no-env-file' };
const USAGE_LOG = join(homedir(), 'Desktop', 'delegate-usage.csv');
const USAGE_LOG_HEADER = [
	'Время (UTC)',
	'Работа',
	'Что',
	'Исполнитель',
	'Модель',
	'5 ч до, %',
	'5 ч после, %',
	'Неделя до, %',
	'Неделя после, %',
	'Секунд',
	'Итог',
];

// Модели цепочек. Sol — high (решение пользователя 2026-12-21: low не справлялся).
// Запасной вариант шага кода на Codex — Terra xhigh:
// { name: 'terra', cli: 'codex', model: 'gpt-6.1-terra', effort: 'xhigh', … }.
// Luna не справляется на high — поднять до 'xhigh'.
// Порядок кода (решение пользователя 2026-12-23): субагент implementer (Sonnet) → Gemini → Codex.
const IMPLEMENT_ORDER: ExecutorName[] = ['neon', 'sol'];

const EXECUTORS: Record<ExecutorName, Executor> = {
	neon: {
		name: 'neon',
		cli: 'agy',
		model: 'gemini-4-neon-high',
		pool: 'gemini',
		minFiveHour: 30,
		minWeekly: 15,
	},
	sol: {
		name: 'sol',
		cli: 'codex',
		model: 'gpt-6.2-sol',
		effort: 'high',
		pool: 'codex',
		minFiveHour: 30,
		minWeekly: 15,
	},
	luna: {
		name: 'luna',
		cli: 'codex',
		model: 'gpt-6-luna',
		effort: 'high',
		pool: 'codex',
		minFiveHour: 20,
		minWeekly: 40,
	},
	helium: {
		name: 'helium',
		cli: 'agy',
		model: 'gemini-helium-medium',
		pool: 'gemini',
		minFiveHour: 20,
		minWeekly: 50,
	},
};

const CHAINS: Record<Role, { executors: ExecutorName[]; claudeAgent?: GuardedAgent }> = {
	implement: { executors: IMPLEMENT_ORDER },
	check: { executors: ['luna', 'helium'], claudeAgent: 'checker' },
};

// Те же команды — в CLAUDE.md, «Commands».
const CHECK_COMMANDS: Record<string, (args: string) => string[]> = {
	static: () => [
		'cargo fmt --check',
		'cargo clippy --workspace --all-targets -- -D warnings',
		'bun run --cwd app check',
	],
	unit: (args) => [`cargo test --workspace --lib --bins ${args}`.trim()],
	integration: (args) => [`cargo test --workspace --test '*' ${args}`.trim()],
};

const MODEL_SUMMARY_MODES = new Set(['integration']);
const SHARED_RESOURCE_MODES = new Set(['integration']);

const STATUS_LINE = /^\s*STATUS:\s*(done|question|failed)\s*$/im;
const LIMIT_PATTERN =
	/rate.?limit|usage.?limit|quota|exhausted|resource_exhausted|\b429\b|limit (?:reached|exceeded)/i;
const FAILURE_MARKERS =
	/error TS\d+|✘|✖|×|\bFAIL\b|\(fail\)|\bfailed\b|^\s*\d+ fail|Error:|error:|\[warn\]|:\d+:\d+\s+(?:lint|format|assist)\/|panicked/;

await main(process.argv.slice(2));

async function main(argv: string[]): Promise<void> {
	const [command, ...rest] = argv;

	switch (command) {
		case 'implement':
			return runImplement(rest);
		case 'check':
			return runCheck(rest);
		case 'limits':
			return printLimits();
		case 'allow-claude':
			return allowClaude(rest[0] ?? '');
		default:
			console.error(
				'Использование: delegate.ts implement <спек.md> [--note "…"] [--continue] [--first <исполнитель>] | check <режим> [модуль] [-- флаги] | limits | allow-claude <агент>',
			);
			process.exit(2);
	}
}

function allowClaude(agent: string): void {
	if (!isGuardedAgent(agent)) {
		console.error(`Агент — один из: ${GUARDED_AGENTS.join(', ')}`);
		process.exit(2);
	}

	grantClaudeAgent(agent);
	console.log(`Субагент ${agent} разрешён на 30 минут.`);
}

async function runImplement(args: string[]): Promise<void> {
	const specArg = args[0];
	const noteIndex = args.indexOf('--note');
	const note = noteIndex >= 0 ? (args[noteIndex + 1] ?? '') : '';
	const resumed = args.includes('--continue');
	const firstIndex = args.indexOf('--first');
	const firstArg = firstIndex >= 0 ? args[firstIndex + 1] : undefined;
	const first = CHAINS.implement.executors.find((name) => name === firstArg);

	if (firstArg && !first) {
		console.error(`--first: исполнитель не из цепочки кода: ${firstArg}`);
		process.exit(2);
	}

	if (!specArg || !existsSync(resolve(REPO, specArg))) {
		console.error(`Спек не найден: ${specArg ?? '(не указан)'}`);
		process.exit(2);
	}

	const specPath = resolve(REPO, specArg);
	const spec = specPath.startsWith(`${REPO}/`) ? relative(REPO, specPath) : specPath;
	const runDir = createRunDir('implement');
	const startState = snapshotWorktree();
	const steps: StepLog[] = [];
	const task = buildImplementTask(spec, note);

	for (const name of orderImplementChain(first)) {
		const executor = EXECUTORS[name];
		const continuation = resumed || listChangedSince(startState).length > 0;
		const prompt = buildPrompt('implement', task, continuation);
		const result = await tryExecutor(executor, {
			role: 'implement',
			subject: spec,
			prompt,
			runDir,
			steps,
		});

		if (result && (result.outcome === 'done' || result.outcome === 'question')) {
			return finishReport({
				role: 'implement',
				subject: `Спек: ${spec}`,
				runDir,
				steps,
				executor: name,
				result,
				changedFiles: listChangedSince(startState),
			});
		}
	}

	const changedFiles = listChangedSince(startState);
	finishWithClaude({ role: 'implement', subject: `Спек: ${spec}`, runDir, steps, changedFiles });
}

async function runCheck(args: string[]): Promise<void> {
	const separator = args.indexOf('--');
	const positional = separator >= 0 ? args.slice(0, separator) : args;
	const flags = separator >= 0 ? args.slice(separator + 1) : [];
	const [mode = 'static', module = ''] = positional;
	const buildCommands = CHECK_COMMANDS[mode];

	if (!buildCommands) {
		console.error(`Неизвестный режим: ${mode}. Есть: ${Object.keys(CHECK_COMMANDS).join(', ')}`);
		process.exit(2);
	}

	const runDir = createRunDir(`check-${mode}`);
	const commandArgs = [module, ...flags].filter(Boolean).map(quoteShellArgument).join(' ');
	const runs = await runChecksWithLock(mode, buildCommands(commandArgs), runDir);
	const failed = runs.filter((run) => run.exitCode !== 0);

	printCheckTable(mode, runs, runDir);

	if (failed.length === 0) {
		console.log('\nИтог: всё прошло.\n\nSTATUS: done');
		return;
	}

	const failureLines = collectFailureLines(failed);

	if (!MODEL_SUMMARY_MODES.has(mode)) {
		console.log(
			`\n### Найденные ошибки (до ${FAILURE_LINES_MAX} строк)\n\n${failureLines || '(маркеров не найдено — смотри журнал)'}`,
		);
		console.log('\nSTATUS: failed');
		return;
	}

	await summarizeFailures({ mode, runs: failed, failureLines, runDir });
}

interface CheckRun {
	command: string;
	exitCode: number;
	seconds: number;
	logPath: string;
}

async function runChecksWithLock(
	mode: string,
	commands: string[],
	runDir: string,
): Promise<CheckRun[]> {
	const needsLock = SHARED_RESOURCE_MODES.has(mode);

	if (needsLock) await acquireResourceLock();

	try {
		return commands.map((command, index) =>
			runShellCommand(command, join(runDir, `command-${index + 1}.log`)),
		);
	} finally {
		if (needsLock) releaseResourceLock();
	}
}

function quoteShellArgument(argument: string): string {
	return `'${argument.replaceAll("'", `'\\''`)}'`;
}

function runShellCommand(command: string, logPath: string): CheckRun {
	const startedAt = Date.now();
	const result = spawnSync('bash', ['-lc', command], {
		cwd: REPO,
		encoding: 'utf8',
		maxBuffer: 512 * 1024 * 1024,
	});
	writeFileSync(logPath, `${result.stdout ?? ''}${result.stderr ?? ''}`);
	return { command, exitCode: result.status ?? 1, seconds: secondsSince(startedAt), logPath };
}

function printCheckTable(mode: string, runs: CheckRun[], runDir: string): void {
	console.log(`## delegate check ${mode}\n`);
	console.log('| Команда | Итог | Время | Последняя строка |');
	console.log('|---|---|---|---|');

	for (const run of runs) {
		const verdict = run.exitCode === 0 ? '✅' : `❌ (код ${run.exitCode})`;
		console.log(
			`| \`${run.command}\` | ${verdict} | ${run.seconds} с | ${readLastLine(run.logPath)} |`,
		);
	}

	console.log(`\nЖурналы: ${runDir}`);
}

function collectFailureLines(runs: CheckRun[]): string {
	const lines = runs.flatMap((run) =>
		readFileSync(run.logPath, 'utf8')
			.split('\n')
			.filter((line) => FAILURE_MARKERS.test(line))
			.map((line) => line.trimEnd()),
	);
	return [...new Set(lines)].slice(0, FAILURE_LINES_MAX).join('\n');
}

interface FailureSummary {
	mode: string;
	runs: CheckRun[];
	failureLines: string;
	runDir: string;
}

async function summarizeFailures({
	mode,
	runs,
	failureLines,
	runDir,
}: FailureSummary): Promise<void> {
	const steps: StepLog[] = [];
	const task = buildCheckSummaryTask({ mode, runs, failureLines, runDir });

	for (const name of CHAINS.check.executors) {
		const prompt = buildPrompt('check', task, false);
		const result = await tryExecutor(EXECUTORS[name], {
			role: 'check',
			subject: `${mode}: разбор падений`,
			prompt,
			runDir,
			steps,
		});

		if (result && result.outcome !== 'limit' && result.outcome !== 'failed') {
			return finishReport({
				role: 'check',
				subject: `Режим: ${mode}`,
				runDir,
				steps,
				executor: name,
				result,
				status: 'failed',
			});
		}
	}

	console.log(`\n### Найденные строки\n\n${failureLines}`);
	finishWithClaude({
		role: 'check',
		subject: `Режим: ${mode} (журналы — ${runDir})`,
		runDir,
		steps,
		changedFiles: [],
	});
}

interface Attempt {
	role: Role;
	subject: string;
	prompt: string;
	runDir: string;
	steps: StepLog[];
}

interface UsageRecord {
	role: Role;
	subject: string;
	executor: Executor;
	before: Remaining;
	after: Remaining;
	result: RunResult;
}

async function tryExecutor(
	executor: Executor,
	{ role, subject, prompt, runDir, steps }: Attempt,
): Promise<RunResult | null> {
	const before = readRemaining(executor.pool);
	const shortage = findShortage(executor, before);

	if (shortage) {
		steps.push({
			executor: describeExecutor(executor),
			before: formatRemaining(before),
			after: '—',
			spent: '—',
			result: `пропущен: ${shortage}`,
		});
		return null;
	}

	const result =
		executor.cli === 'agy' ? runAgy(executor, prompt, runDir) : runCodex(executor, prompt, runDir);
	const after = readRemaining(executor.pool);
	steps.push({
		executor: describeExecutor(executor),
		before: formatRemaining(before),
		after: formatRemaining(after),
		spent: formatSpent(before, after),
		result: `${result.outcome}, ${result.seconds} с`,
	});
	appendUsageRecord({ role, subject, executor, before, after, result });
	return result;
}

function formatSpent(before: Remaining, after: Remaining): string {
	const spent = (from: number | null, to: number | null) =>
		from === null || to === null || to > from ? '?' : `${from - to} п. п.`;
	return `${spent(before.fiveHour, after.fiveHour)} / ${spent(before.weekly, after.weekly)}`;
}

function appendUsageRecord({ role, subject, executor, before, after, result }: UsageRecord): void {
	const isNew = !existsSync(USAGE_LOG);
	const cell = (value: string | number | null) => `"${String(value ?? '').replace(/"/g, '""')}"`;
	const row = [
		new Date().toISOString(),
		role,
		subject,
		executor.name,
		`${executor.model}${executor.effort ? ` ${executor.effort}` : ''}`,
		before.fiveHour,
		after.fiveHour,
		before.weekly,
		after.weekly,
		result.seconds,
		result.outcome,
	].map(cell);
	const header = USAGE_LOG_HEADER.map(cell).join(';');
	appendFileSync(USAGE_LOG, `${isNew ? `\uFEFF${header}\n` : ''}${row.join(';')}\n`);
}

function runAgy(executor: Executor, prompt: string, runDir: string): RunResult {
	const startedAt = Date.now();
	const args = [
		'-p',
		prompt,
		'--model',
		executor.model,
		'--output-format',
		'json',
		'--mode',
		'auto',
		'--sandbox',
	];
	const result = spawnSync('agy', args, {
		cwd: REPO,
		env: EXECUTOR_ENV,
		encoding: 'utf8',
		maxBuffer: 256 * 1024 * 1024,
	});
	const raw = `${result.stdout ?? ''}`;
	writeFileSync(join(runDir, `${executor.name}.json`), raw);
	writeFileSync(join(runDir, `${executor.name}.stderr.txt`), result.stderr ?? '');
	const response = parseAgyResponse(raw);
	return classify({ message: response, diagnostics: `${raw}\n${result.stderr ?? ''}`, startedAt });
}

function parseAgyResponse(raw: string): string {
	try {
		const parsed: unknown = JSON.parse(raw);
		if (
			parsed &&
			typeof parsed === 'object' &&
			'response' in parsed &&
			typeof parsed.response === 'string'
		) {
			return parsed.response;
		}
	} catch {
		return raw;
	}
	return raw;
}

function runCodex(executor: Executor, prompt: string, runDir: string): RunResult {
	const startedAt = Date.now();
	const lastMessagePath = join(runDir, `${executor.name}.last.txt`);
	const args = ['exec', '-m', executor.model, '--json', '-o', lastMessagePath, '-C', REPO, '-'];
	if (executor.effort) args.splice(3, 0, '-c', `model_reasoning_effort=${executor.effort}`);
	const result = spawnSync('codex', args, {
		cwd: REPO,
		env: EXECUTOR_ENV,
		input: prompt,
		encoding: 'utf8',
		maxBuffer: 256 * 1024 * 1024,
	});
	writeFileSync(join(runDir, `${executor.name}.events.jsonl`), result.stdout ?? '');
	writeFileSync(join(runDir, `${executor.name}.stderr.txt`), result.stderr ?? '');
	const message = existsSync(lastMessagePath) ? readFileSync(lastMessagePath, 'utf8') : '';
	return classify({
		message,
		diagnostics: `${result.stdout ?? ''}\n${result.stderr ?? ''}`,
		startedAt,
	});
}

interface ClassifyInput {
	message: string;
	diagnostics: string;
	startedAt: number;
}

function classify({ message, diagnostics, startedAt }: ClassifyInput): RunResult {
	const seconds = secondsSince(startedAt);
	const status = STATUS_LINE.exec(message)?.[1] as Outcome | undefined;

	if (status) return { outcome: status, message, seconds };

	const outcome: Outcome = LIMIT_PATTERN.test(diagnostics) ? 'limit' : 'failed';
	return { outcome, message: message || diagnostics.slice(-2000), seconds };
}

function buildPrompt(role: Role, task: string, continuation: boolean): string {
	const roleFile = role === 'implement' ? 'implementer' : 'checker';
	const roleText = readRoleText(roleFile);
	const continuationNote = continuation
		? '\n\n**Продолжение.** Предыдущий исполнитель остановился на середине (лимит или сбой): часть работы уже в рабочем дереве. Сначала посмотри `git status` и `git diff`, затем доделай по спеку, не переписывая готовое без причины.'
		: '';
	return `[delegate:${role}]\n\nПрочитай AGENTS.md (раздел «Исполнитель») и следуй ему.\n\n## Роль\n\n${roleText}\n\n## Задание\n\n${task}${continuationNote}\n\nПоследняя строка ответа — \`STATUS: done\`, \`STATUS: question\` или \`STATUS: failed\`.`;
}

function readRoleText(agent: string): string {
	const source = readFileSync(join(REPO, '.claude', 'agents', `${agent}.md`), 'utf8');
	return source
		.replace(/^---[\s\S]*?---\s*/, '')
		.replace(/<!--[\s\S]*?-->\s*/g, '')
		.trim();
}

function buildImplementTask(spec: string, note: string): string {
	const extra = note ? `\n\nУточнение основного агента: ${note}` : '';
	return `Спек: \`${spec}\`. Тесты не запускай.${extra}`;
}

function buildCheckSummaryTask({ mode, runs, failureLines, runDir }: FailureSummary): string {
	const commands = runs
		.map((run) => `- \`${run.command}\` — код ${run.exitCode}, журнал \`${run.logPath}\``)
		.join('\n');
	return [
		`Режим \`${mode}\`. Команды **уже выполнены** скриптом — не запускай их снова и ничего не меняй.`,
		`Упавшие команды:\n${commands}`,
		`Строки с маркерами ошибок:\n\`\`\`text\n${failureLines}\n\`\`\``,
		`Дополни факты из журналов и составь отчёт по формату роли. Папка прогона: \`${runDir}\`.`,
		'Статус в последней строке: `STATUS: done`, если отчёт составлен (даже когда тесты упали).',
	].join('\n\n');
}

interface ReportInput {
	role: Role;
	subject: string;
	runDir: string;
	steps: StepLog[];
	executor: string;
	result: RunResult;
	status?: string;
	changedFiles?: string[];
}

function finishReport({
	role,
	subject,
	runDir,
	steps,
	executor,
	result,
	status,
	changedFiles,
}: ReportInput): void {
	console.log(`\n## delegate ${role}\n\n${subject}\n`);
	printSteps(steps);
	console.log(`\n### Ответ исполнителя (${executor})\n\n${truncate(stripStatus(result.message))}`);
	if (changedFiles) printChangedFiles(changedFiles);
	console.log(`\nЖурналы: ${runDir}\n\nSTATUS: ${status ?? result.outcome}`);
}

interface ClaudeFallbackInput {
	role: Role;
	subject: string;
	runDir: string;
	steps: StepLog[];
	changedFiles: string[];
}

function finishWithClaude({
	role,
	subject,
	runDir,
	steps,
	changedFiles,
}: ClaudeFallbackInput): void {
	console.log(`\n## delegate ${role}\n\n${subject}\n`);
	printSteps(steps);
	if (changedFiles.length > 0) {
		console.log(
			'\nВнешний исполнитель оставил изменения — субагенту передать «продолжи по спеку, часть сделана: git diff».',
		);
		printChangedFiles(changedFiles);
	}
	const agent = CHAINS[role].claudeAgent;

	if (!agent) {
		console.log(`\nВнешняя цепочка исчерпана. Журналы: ${runDir}\n\nSTATUS: failed`);
		return;
	}

	grantClaudeAgent(agent);
	console.log(
		`\nВнешняя цепочка исчерпана, субагент ${agent} разрешён на 30 минут. Журналы: ${runDir}\n\nSTATUS: claude ${agent}`,
	);
}

function printSteps(steps: StepLog[]): void {
	console.log('| Исполнитель | Лимит до (5 ч / неделя) | После | Потрачено | Итог |');
	console.log('|---|---|---|---|---|');
	for (const step of steps) {
		console.log(
			`| ${step.executor} | ${step.before} | ${step.after} | ${step.spent} | ${step.result} |`,
		);
	}
	if (steps.some((step) => step.after !== '—')) console.log(`\nЗамер записан в ${USAGE_LOG}`);
}

function printChangedFiles(files: string[]): void {
	const list =
		files.length > 0 ? files.map((file) => `- ${file}`).join('\n') : '(файлы не менялись)';
	console.log(`\n### Изменено исполнителем\n\n${list}`);
	if (files.length > 0)
		console.log(
			'\nДифф — `git diff -- <файлы>` (у файлов с вашими прежними правками в нём и они).',
		);
}

function snapshotWorktree(): Map<string, string> {
	const status = spawnSync('git', ['status', '--porcelain', '-uall', '-z'], {
		cwd: REPO,
		encoding: 'utf8',
	}).stdout;
	const paths = status
		.split('\0')
		.filter(Boolean)
		.map((entry) => entry.slice(3));
	return new Map(paths.map((path) => [path, hashFile(path)]));
}

function listChangedSince(start: Map<string, string>): string[] {
	const current = snapshotWorktree();
	const changed = [...current]
		.filter(([path, hash]) => start.get(path) !== hash)
		.map(([path]) => path);
	const reverted = [...start.keys()].filter((path) => !current.has(path));
	return [...changed, ...reverted].sort();
}

function hashFile(path: string): string {
	const absolute = join(REPO, path);
	return existsSync(absolute) && statSync(absolute).isFile()
		? String(Bun.hash(readFileSync(absolute)))
		: 'missing';
}

function findShortage(executor: Executor, remaining: Remaining): string | null {
	if (remaining.fiveHour !== null && remaining.fiveHour < executor.minFiveHour) {
		return `5-часовой лимит ${remaining.fiveHour} % < ${executor.minFiveHour} %`;
	}

	if (remaining.weekly !== null && remaining.weekly < executor.minWeekly) {
		return `недельный лимит ${remaining.weekly} % < ${executor.minWeekly} %`;
	}

	return null;
}

function readRemaining(pool: Pool): Remaining {
	return pool === 'gemini' ? readGeminiRemaining() : readCodexRemaining();
}

function readGeminiRemaining(): Remaining {
	const output = spawnSync('agy', ['usage'], { encoding: 'utf8' }).stdout ?? '';
	const percentFor = (window: string): number | null => {
		const line = output
			.split('\n')
			.find((row) => row.startsWith('Gemini Models') && row.includes(window));
		const match = line ? /(\d+)%/.exec(line) : null;
		return match ? Number(match[1]) : null;
	};
	return { fiveHour: percentFor('Five Hour'), weekly: percentFor('Weekly') };
}

function readCodexRemaining(): Remaining {
	const latest = findLatestCodexSession();
	const unknown: Remaining = { fiveHour: null, weekly: null };

	if (!latest) return unknown;

	const source = readFileSync(latest, 'utf8');
	const start = source.lastIndexOf('"rate_limits":{"limit_id":"codex"');

	if (start < 0) return unknown;

	const block = source.slice(start, source.indexOf('\n', start));
	return {
		fiveHour: remainingPercent(readRateWindow(block, 'primary')),
		weekly: remainingPercent(readRateWindow(block, 'secondary')),
	};
}

function readRateWindow(block: string, name: string): RateWindow | undefined {
	const match = new RegExp(`"${name}":(\\{[^}]*\\})`).exec(block);

	if (!match?.[1]) return undefined;

	try {
		return JSON.parse(match[1]) as RateWindow;
	} catch {
		return undefined;
	}
}

interface RateWindow {
	used_percent?: number;
	resets_at?: number;
}

function remainingPercent(window: RateWindow | undefined): number | null {
	if (!window || typeof window.used_percent !== 'number') return null;
	if (typeof window.resets_at === 'number' && window.resets_at * 1000 < Date.now()) return 100;
	return Math.round(100 - window.used_percent);
}

function findLatestCodexSession(): string | null {
	if (!existsSync(CODEX_SESSIONS)) return null;

	const files = listFiles(CODEX_SESSIONS, 3).filter((path) => path.endsWith('.jsonl'));
	let latest: { path: string; time: number } | null = null;

	for (const path of files) {
		const time = statSync(path).mtimeMs;
		if (!latest || time > latest.time) latest = { path, time };
	}

	return latest?.path ?? null;
}

function listFiles(dir: string, depth: number): string[] {
	return readdirSync(dir, { withFileTypes: true }).flatMap((entry) => {
		const path = join(dir, entry.name);
		if (entry.isDirectory()) return depth > 0 ? listFiles(path, depth - 1) : [];
		return [path];
	});
}

function printLimits(): void {
	console.log('| Пул | Лимит 5 ч / неделя |');
	console.log('|---|---|');
	console.log(`| Gemini (agy) | ${formatRemaining(readGeminiRemaining())} |`);
	console.log(`| Codex | ${formatRemaining(readCodexRemaining())} |`);
	console.log('\nCodex — по последнему журналу сессии (обновляется после каждого запуска Codex).');
}

async function acquireResourceLock(): Promise<void> {
	const deadline = Date.now() + RESOURCE_LOCK_WAIT_MS;

	while (Date.now() < deadline) {
		if (tryCreateLock()) return;
		if (isLockStale()) rmSync(RESOURCE_LOCK, { recursive: true, force: true });
		else await Bun.sleep(RESOURCE_LOCK_POLL_MS);
	}

	console.error('Общий тестовый ресурс занят другим прогоном дольше 30 минут — прогон не запущен.');
	process.exit(1);
}

function tryCreateLock(): boolean {
	try {
		mkdirSync(RESOURCE_LOCK);
		writeFileSync(join(RESOURCE_LOCK, 'pid'), String(process.pid));
		return true;
	} catch {
		return false;
	}
}

function isLockStale(): boolean {
	try {
		const pid = Number(readFileSync(join(RESOURCE_LOCK, 'pid'), 'utf8'));
		process.kill(pid, 0);
		return false;
	} catch {
		return true;
	}
}

function releaseResourceLock(): void {
	rmSync(RESOURCE_LOCK, { recursive: true, force: true });
}

function createRunDir(label: string): string {
	const stamp = new Date().toISOString().replace(/[:.]/g, '-');
	const dir = join(LOG_ROOT, `${stamp}-${label}`);
	mkdirSync(dir, { recursive: true });
	return dir;
}

function describeExecutor(executor: Executor): string {
	return `${executor.name} (${executor.model}${executor.effort ? ` ${executor.effort}` : ''})`;
}

function formatRemaining({ fiveHour, weekly }: Remaining): string {
	const format = (value: number | null) => (value === null ? '?' : `${value} %`);
	return `${format(fiveHour)} / ${format(weekly)}`;
}

function readLastLine(path: string): string {
	const lines = readFileSync(path, 'utf8')
		.split('\n')
		.map((line) => line.trim())
		.filter(Boolean);
	return (lines.at(-1) ?? '').replace(/\|/g, '\\|').slice(0, 120);
}

function stripStatus(message: string): string {
	return message.replace(STATUS_LINE, '').trim();
}

function truncate(text: string): string {
	return text.length > MESSAGE_MAX_CHARS
		? `${text.slice(0, MESSAGE_MAX_CHARS)}\n…(обрезано, полный ответ — в журналах)`
		: text;
}

function secondsSince(startedAt: number): number {
	return Math.round((Date.now() - startedAt) / 1000);
}

function orderImplementChain(first: ExecutorName | undefined): ExecutorName[] {
	const chain = CHAINS.implement.executors;
	return first ? [first, ...chain.filter((name) => name !== first)] : chain;
}
