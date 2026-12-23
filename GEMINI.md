# Инструкции по проекту для Gemini / Antigravity

Сначала прочитай [`AGENTS.md`](AGENTS.md): там режимы работы, договор исполнителя, какие правила читать под задачу и шпаргалка по коду. Источник правды — [`.claude/CLAUDE.md`](.claude/CLAUDE.md) и [`.claude/rules/`](.claude/rules/).

Не обновляй инструкции в `.claude/`, `AGENTS.md` и этот файл.

## Исполнитель (задание начинается с `[delegate:…]`)

Работай строго по разделу «Исполнитель» в `AGENTS.md`: модель и усилия уже выбрал основной агент, таблица ниже не применяется, субагентов не запускай, `.claude/CLAUDE.md` целиком не читай.

## Самостоятельная сессия (без метки)

- Прочитай `.claude/CLAUDE.md`. Для подходящей задачи открывай `SKILL.md` из [`.claude/skills/`](.claude/skills/) или инструкцию из [`.claude/commands/`](.claude/commands/); шаги, описанные через инструменты Claude Code, выполняй доступными инструментами Antigravity.
- Решения и спеки сверяй с [`.claude/designs/`](.claude/designs/), при разборе ошибок — с [известными проблемами](.claude/knownIssue.md).
- Код из самостоятельной сессии ревьюит и коммитит Claude Code: сам не коммить.

### Модели Gemini для ролей

Соответствие ролям из раздела «Распределение работы» в [`.claude/CLAUDE.md`](.claude/CLAUDE.md#распределение-работы). Уровни с одинаковыми названиями у разных моделей расходуют разные бюджеты рассуждений.

| Claude Code | Gemini | Запасной вариант | Применение в проекте |
|---|---|---|---|
| Opus · `xhigh` | Gemini 4 Carbon · `xhigh` | Carbon · `high` | Проектирование модулей, архитектуры и рефакторинга |
| Opus · `medium` | Gemini 4 Neon · `high` | Carbon · `medium` | Основная сессия, небольшие правки, разбор ошибок |
| Sonnet · `high` | Gemini 4 Neon · `high` | Neon · `medium` | Реализация по спеку, исправление ошибок, ревью |
| Sonnet · `medium` | Gemini 4 Neon · `medium` | Helium · `high` | Обычный аудит `research-*` |
| Haiku · `medium` | Gemini Helium · `medium` | Helium · `low` | Прогоны линтера, типов и тестов с кратким отчётом |

Neon и Helium расходуют общий лимит моделей Gemini (`agy usage`): на рутину без нужды Neon не тратить.
