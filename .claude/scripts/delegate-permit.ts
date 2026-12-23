/**
 * Разрешение на субагентов Claude `implementer` и `checker`: их запуск пропускает хук
 * `.claude/hooks/require-delegate.ts`, только если за последние 30 минут `delegate.ts` вернул
 * `STATUS: claude <агент>` или пользователь разрешил его явно (`delegate.ts allow-claude <агент>`).
 */
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { homedir } from 'node:os';
import { join } from 'node:path';

export const GUARDED_AGENTS = ['implementer', 'checker'] as const;
export type GuardedAgent = (typeof GUARDED_AGENTS)[number];

const PERMIT_DIR = join(homedir(), '.cache', 'hardware-statistic-delegate');
const PERMIT_TTL_MS = 30 * 60 * 1000;

export function isGuardedAgent(agent: string): agent is GuardedAgent {
	return (GUARDED_AGENTS as readonly string[]).includes(agent);
}

export function grantClaudeAgent(agent: GuardedAgent): void {
	mkdirSync(PERMIT_DIR, { recursive: true });
	writeFileSync(permitPath(agent), String(Date.now()));
}

export function isClaudeAgentGranted(agent: GuardedAgent): boolean {
	const path = permitPath(agent);

	if (!existsSync(path)) return false;

	const grantedAt = Number(readFileSync(path, 'utf8'));
	return Number.isFinite(grantedAt) && Date.now() - grantedAt < PERMIT_TTL_MS;
}

function permitPath(agent: GuardedAgent): string {
	return join(PERMIT_DIR, `allow-${agent}`);
}
