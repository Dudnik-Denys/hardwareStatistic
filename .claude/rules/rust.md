---
paths:
  - "**/*.rs"
  - "**/Cargo.toml"
---

# Rust

Форма правил `code.md` для ядра, CLI и приложения. Общие принципы здесь не повторяются.

## Имена

- Структуры, перечисления и их варианты, трейты — `PascalCase`; функции, методы, переменные, поля, файлы и модули — `snake_case`; константы — `UPPER_SNAKE_CASE`.
- «Глагол + сущность» сохраняется: `read_temperature`, `list_sensors`. Простое чтение — без `get_`: `battery_level()`; поиск по ключу — `device_by_id`.

## Порядок в файле

Импорты, затем блоки под маркерами; пустых маркеров нет:

| Маркер | Что под ним |
|---|---|
| `// TYPES:` | перечисления, трейты, структуры с данными; короткий `impl` — рядом со своим типом |
| `// CONSTANTS:` | константы модуля |
| `// STRUCTS:` | структуры с поведением, сразу за каждой её `impl` |
| `// FUNCTIONS:` | свободные функции |

```rust
// TYPES:

pub struct TemperatureReading {
    pub sensor_name: String,
    pub celsius: f32,
}

// CONSTANTS:

const MAX_VALID_CELSIUS: f32 = 120.0;

// STRUCTS:

pub struct TemperatureMonitor {
    readings: Vec<TemperatureReading>,
}

impl TemperatureMonitor {
    pub fn hottest_reading(&self) -> Option<&TemperatureReading> {
        self.readings
            .iter()
            .filter(|reading| is_valid(reading.celsius))
            .max_by(|left, right| left.celsius.total_cmp(&right.celsius))
    }
}

// FUNCTIONS:

fn is_valid(celsius: f32) -> bool {
    celsius > 0.0 && celsius <= MAX_VALID_CELSIUS
}
```

## Константы

- Общие настройки (частота замера, срок хранения, лимиты) — в одном `constants.rs`.
- Внутренние детали модуля (коды команд SMC) — в самом модуле под `// CONSTANTS:`.

## Устройство кода

- Состояние и зависимости — `struct` с `impl`, чистая логика — свободные функции. `struct` без полей ради группировки функций не заводится.
- Конструктор — `new`; зависимостей больше трёх — `struct` `<Тип>Deps`.
- `trait` — для заменяемой зависимости (датчики, хранилище, часы) и её подделки в тестах, а не для типа с одной реализацией.
- Всё закрыто по умолчанию: `pub(crate)` — для своего crate, `pub` — только публичный API.
- Код одной ОС — за `cfg(target_os = …)` в своём модуле; в общей логике `cfg` нет.
- Команды Tauri и CLI — тонкие: разобрать ввод, вызвать ядро, вернуть ответ.

## Ошибки

- Ошибки предметной области — `enum` своего crate; сообщение пользователю собирает CLI или приложение.
- `unwrap`, `expect` и `panic!` — только в тестах. Недоступный датчик — не ошибка, а отсутствующее значение (`sensors.md`).

## unsafe

- Только в модулях чтения системных API, за безопасной обёрткой. Комментарий `// SAFETY:` с причиной обязателен.
- Объекты CoreFoundation и IOKit освобождает `Drop` обёртки, а не ручной вызов.

## Тесты

- Unit-тесты — в отдельном файле внутри модуля: `src/sensors/smc.rs` объявляет `#[cfg(test)] mod tests;`, тесты — в `src/sensors/smc/tests.rs`. Так они видят закрытые функции, а код и тесты не смешаны.
- Интеграционные — в `tests/` своего crate, только через публичный API.
- Имя функции теста — по-английски, по ожидаемому поведению: `rejects_negative_temperature`.

## Форматирование и линтер

- Формат — `rustfmt` с настройками по умолчанию. Линтер — `clippy`, предупреждения — ошибки.
- Ошибкой включены `too_many_arguments`, `too_many_lines`, `unwrap_used`, `expect_used`, `panic`, `undocumented_unsafe_blocks` (`Cargo.toml`, `clippy.toml`). `self` в лимит аргументов не входит, но `clippy` его считает: у него лимит 4, а свободную функцию с 4 аргументами ловит ревью.
- Лимит импортов считается по именам в `use`, его смотрит ревью. `use …::*` — только в тестах (`use super::*`).
