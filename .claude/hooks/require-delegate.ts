/**
 * Хук PreToolUse: субагенты `implementer` и `checker` — только последний шаг цепочки исполнителей.
 * Без свежего разрешения от `delegate.ts` (.claude/delegation.md) запуск отклоняется.
 * Остальные субагенты и инструменты не затрагиваются.
 */
import { isClaudeAgentGranted, isGuardedAgent } from '../scripts/delegate-permit.ts';

interface HookInput {
	tool_name?: string;
	tool_input?: { subagent_type?: unknown };
}

const DELEGATE_COMMAND: Record<string, string> = {
	implementer: 'bun .claude/scripts/delegate.ts implement <спек.md>',
	checker: 'bun .claude/scripts/delegate.ts check <режим> [модуль]',
};

const input = parseInput(await Bun.stdin.text());
const agent = input.tool_input?.subagent_type;

if (typeof agent === 'string' && isGuardedAgent(agent) && !isClaudeAgentGranted(agent)) {
	const reason = [
		`Субагент \`${agent}\` — только последний шаг цепочки исполнителей (.claude/delegation.md).`,
		`Сначала: \`${DELEGATE_COMMAND[agent]}\`; запуск \`${agent}\` разрешается на 30 минут после \`STATUS: claude ${agent}\`.`,
		`Если пользователь прямо просит Claude-субагента в обход внешних исполнителей — \`bun .claude/scripts/delegate.ts allow-claude ${agent}\`.`,
	].join(' ');
	console.log(
		JSON.stringify({
			hookSpecificOutput: {
				hookEventName: 'PreToolUse',
				permissionDecision: 'deny',
				permissionDecisionReason: reason,
			},
		}),
	);
}

function parseInput(raw: string): HookInput {
	try {
		return raw.trim() ? (JSON.parse(raw) as HookInput) : {};
	} catch {
		return {};
	}
}
