# Спек: каркас проекта

## Цель

Работающая основа `hwstat`: приложение в строке меню замеряет показатели и пишет их в SQLite, окно показывает текущие значения и живой график, команда `hwstat` печатает текущие значения в терминале. Манифесты, линтеры, заготовки и зависимости уже созданы — нужен код.

Работа идёт тремя этапами, каждый — отдельный запуск: **этап 1** — ядро без сокета, **этап 2** — сокет и CLI, **этап 3** — приложение и окно. Выполняй только этап, названный в задании.

## Вне задачи

Запись сеанса, экран истории, процессы, поминутные средние, удаление старых данных, автозапуск, `hwstat top` / `start` / `stop` / `report`, `thermalState`, вентиляторы, отдельные ядра процессора, e2e-тесты, журналирование в файл, сборка для Windows и Linux.

## Правила, которые прочитать

`code.md` — всегда. Этапы 1–2: `rust.md`, `sensors.md`, `tests.md`. Этап 3: `rust.md`, `typescript.md`.

## Решения

### Общее

- Новых зависимостей нет: всё нужное — в манифестах. Манифесты и настройки линтеров не меняются.
- Время — целые миллисекунды UTC, `i64`, имя поля `taken_at_ms`.
- «Нет данных» — `Option::None`, в базе `NULL`, в TypeScript `null`.
- Тексты для пользователя — по-русски.
- Код macOS — за `cfg(target_os = "macos")` только в `sources/macos.rs` и в объявлении этого модуля.

### Этап 1. Ядро (`crates/core`)

**Модель** (`sample.rs`). Все типы — `Debug, Clone, PartialEq, Serialize, Deserialize, TS` с `#[ts(export)]`; `Metrics` и группы — ещё `Default`.

| Тип | Поля (все, кроме `Sample`, — `Option`) |
|---|---|
| `Sample` | `taken_at_ms: i64`, `metrics: Metrics` |
| `Metrics` | группы без `Option`: `cpu`, `gpu`, `memory`, `power`, `traffic`, `battery` |
| `CpuMetrics` | `load_percent: f32`, `frequency_mhz: u32`, `power_watts: f32`, `temperature_celsius: f32` |
| `GpuMetrics` | те же четыре и `memory_bytes: u64` |
| `MemoryMetrics` | `used_bytes: u64`, `total_bytes: u64`, `swap_used_bytes: u64`, `pressure_percent: u8` |
| `PowerMetrics` | `neural_engine_watts: f32`, `chip_watts: f32`, `system_watts: f32` |
| `TrafficMetrics` | `disk_read_bytes`, `disk_written_bytes`, `network_received_bytes`, `network_sent_bytes` — `u64`, в секунду |
| `BatteryMetrics` | `charge_percent: u8`, `is_charging: bool`, `is_plugged: bool` |

**Источник** (`source.rs`): `trait MetricSource { fn read_metrics(&mut self) -> Result<Metrics, SourceError>; }`; `SourceError` — `Unavailable(String)` и `Panicked`.

**`sources/macos.rs`**: `MacmonSource` хранит `Option<macmon::Sampler>`; `new()` ничего не читает, `Sampler::new()` вызывается при первом чтении; после создания — пауза `WARM_UP` (500 мс, константа модуля), иначе первый замер измеряет почти нулевой промежуток. Чтение — `get_metrics_now()` внутри `catch_unwind(AssertUnwindSafe(…))`; при панике сэмплер сбрасывается в `None` и создаётся заново при следующем чтении, возвращается `Panicked`. Преобразование — чистая функция `convert_metrics(&macmon::Metrics) -> Metrics`, по функции на группу:

- доли (`*_active_ratio`, 0–1) → проценты; не конечное или вне 0–100 → `None` (допуск: до 100,5 обрезается до 100);
- частота процессора — `freq_mhz` последнего (самого быстрого) элемента `cpu_tiers`; частота 0 у процессора и графики → `None`;
- `cpu_power`, `chip_power`, `sys_power`: ноль, отрицательное или не конечное → `None`; `gpu_power`, `ane_power`: ноль — настоящее значение, отрицательное или не конечное → `None`;
- температура вне диапазона «больше 0 и не больше 130 °C» → `None`;
- память: `total == 0` → `used` и `total` — `None`; `swap_usage` — как есть; `pressure_percent` — как есть; память графики — `gpu_mem_in_use`;
- диск, сеть, батарея — готовые `Option` из `macmon`.

Поля `macmon`, помеченные `deprecated`, не используются.

**Хранилище** (`storage.rs`, `storage/schema.rs`, `migrations/001_create_sample.sql`):

- `Database::open_writer(&Path)` — создаёт файл, режим WAL, `synchronous = NORMAL`, применяет обновления схемы; `Database::open_reader(&Path)` — только чтение; версия схемы не равна ожидаемой → `StorageError::SchemaMismatch { found, expected }`.
- Обновления — список SQL-файлов через `include_str!`; номер версии — `PRAGMA user_version`; каждое обновление вместе со сменой версии — в одной транзакции. База новее программы → `SchemaMismatch`.
- `insert_sample(&Sample)` — `INSERT OR IGNORE`; `list_samples(TimeRange { from_ms, to_ms }) -> Vec<Sample>` — границы включительно, по возрастанию времени.
- `StorageError`: `SchemaMismatch`, `Sqlite(#[from] rusqlite::Error)`.

Таблица `sample` — `STRICT`, `taken_at_ms INTEGER PRIMARY KEY`, остальные столбцы — `INTEGER` с `NULL`. Дробные значения хранятся целыми, перевод — только внутри `storage`: проценты и градусы × 100, ватты × 1000 (округление до ближайшего). Имена: `cpu_load_centipercent`, `cpu_frequency_mhz`, `cpu_power_milliwatts`, `cpu_temperature_centicelsius`, `gpu_…` — те же четыре, `gpu_memory_bytes`, `memory_used_bytes`, `memory_total_bytes`, `swap_used_bytes`, `memory_pressure_percent`, `neural_engine_milliwatts`, `chip_milliwatts`, `system_milliwatts`, `disk_read_bytes`, `disk_written_bytes`, `network_received_bytes`, `network_sent_bytes`, `battery_charge_percent`, `battery_is_charging`, `battery_is_plugged`.

**Цикл замера** (`monitor.rs`, `monitor/schedule.rs`, `clock.rs`):

- `trait Clock: Send { fn now_ms(&self) -> i64; }`, реализация `SystemClock`. Часы — системные, а не `Instant`: `Instant` на macOS не идёт во время сна.
- `SampleSchedule` — чистая логика без потоков: `interval()` (`LIVE_INTERVAL`, если есть хотя бы один живой зритель, иначе `BACKGROUND_INTERVAL`), `add_viewer()`, `remove_viewer()` (не меньше нуля), `is_after_gap(now_ms)` — с прошлого чтения прошло больше трёх интервалов, где интервал — больший из действовавшего при прошлом чтении и текущего (иначе открытие окна через 4 с после фонового замера выглядит как сон); `mark_read(now_ms)` запоминает время и действующий интервал; `wait_from(now_ms)` — сколько ждать до следующего чтения (ноль, если пора; часы ушли назад — полный интервал).
- `Monitor::start(MonitorDeps { source_factory, database, clock, listener }) -> Monitor` запускает один поток. `source_factory: Box<dyn FnOnce() -> Box<dyn MetricSource> + Send>` вызывается внутри потока: `macmon::Sampler` нельзя передавать между потоками. `listener: Box<dyn Fn(MonitorEvent) + Send>`; `MonitorEvent` — `Sampled(Sample)`, `SourceFailed(SourceError)`, `StorageFailed(StorageError)`.
- Ожидание — `recv_timeout` на канале команд (`ViewerAdded`, `ViewerRemoved`, `Stopped`), отдельных таймеров и пробуждений нет.
- Шаг: прочитать источник → если перед чтением был разрыв, результат отбросить (усреднён за время сна) → записать в базу → обновить последнее значение → сообщить `listener`. Ошибка источника: последнее значение — `None`, цикл продолжается. Ошибка базы: значение всё равно показывается, цикл продолжается.
- `Monitor::latest_sample() -> Option<Sample>`; `Monitor::latest_reader() -> LatestSampleReader` — клонируемый доступ к последнему значению для сокета; `Monitor::watch_live() -> LiveViewer` — пока значение живо, замер раз в секунду, `Drop` снимает зрителя. `Drop` у `Monitor` останавливает поток и дожидается его.
- Отравленный `Mutex` — не паника: `unwrap_or_else(PoisonError::into_inner)`.

**Пути** (`paths.rs`): `AppPaths { data_dir, database, socket }`; `AppPaths::in_directory(PathBuf)`; `AppPaths::from_environment()` — переменная `HWSTAT_DATA_DIR`, иначе `$HOME/Library/Application Support/app.hwstat`; нет `HOME` → `PathError::HomeNotFound`; `create_data_dir()` — права `0700`. Имена файлов — `history.sqlite`, `hwstat.sock`.

**`constants.rs`**: `APP_IDENTIFIER`, `BACKGROUND_INTERVAL` (5 с), `LIVE_INTERVAL` (1 с), `RECENT_PERIOD` (5 минут).

### Этап 2. Сокет и CLI

**Протокол** (`ipc/protocol.rs`): одно соединение — один запрос и один ответ, каждый — одна строка JSON с `\n`. `Request::LatestSample`; `Response::LatestSample { sample: Option<Sample> }`, `Response::Unsupported`. Перечисления — `#[serde(tag = "kind", rename_all = "snake_case")]`. Строка длиннее 64 КиБ, неверный JSON или неизвестный запрос → `Unsupported`.

**Сервер** (`ipc/server.rs`): `IpcServer::start(&Path, handler)`, `handler: Box<dyn Fn(Request) -> Response + Send>`. Единственность экземпляра — файл-замок рядом с сокетом (`hwstat.lock`, `Path::with_extension("lock")`): `File::try_lock` из стандартной библиотеки; занят → `IpcError::AlreadyRunning`; `File` хранится в `IpcServer`, сам файл замка не удаляется. Замок взят — оставшийся файл сокета брошен: удаляется и создаётся заново, проверки подключением нет. Права файла — `0600`. Один поток, соединения по очереди, тайм-аут чтения и записи — 2 с; ошибка соединения сервер не останавливает. `Drop` останавливает поток (флаг и подключение к самому себе) и удаляет файл.

**Клиент** (`ipc/client.rs`): `send_request(&Path, &Request) -> Result<Response, IpcError>`; файла нет или соединение отклонено → `IpcError::AppNotRunning`; остальное — `Io`, `InvalidMessage`.

**CLI** (`crates/cli`): `hwstat` без аргументов, `--help` и `--version` — из `clap`. Печатает таблицу «показатель — значение» по группам; показатель без данных и группа без единого значения не печатаются. Числа: проценты и мегагерцы — целые, ватты — 1 знак, градусы — целые, байты — в ГБ / МБ / КБ с одним знаком (делитель 1024), скорость — с «/с»; десятичный разделитель — запятая. Значений ещё нет — строка «Замеров ещё нет, повторите через несколько секунд». Приложение не запущено — в stderr «Приложение hwstat не запущено», код выхода 3; другая ошибка — код 1.

### Этап 3. Приложение и окно

**Приложение** (`app/src-tauri`): `ActivationPolicy::Accessory`, окна при старте нет.

- Запуск: пути → папка → сокет (`AlreadyRunning` → тихий выход с кодом 0) → база → `Monitor`. Ошибка запуска — в stderr, код 1. Порядок важен: второй экземпляр не должен открыть базу на запись.
- Сокету нужен `LatestSampleReader`, который появляется позже: `handler` читает его из `OnceLock`; пока он пуст — `sample: None`.
- Строка меню (`tray.rs`): текст `<загрузка>% <температура>°` целыми числами; нет значения — «–» вместо числа. Меню: «Открыть hwstat», «Выйти».
- Окно (`window.rs`): метка `main`, заголовок `hwstat`, 960×640, минимум 720×480. Уже открыто — показать и сфокусировать. При создании берётся `LiveViewer`, при `WindowEvent::Destroyed` отпускается. Последнее окно закрыто → `prevent_exit()`; «Выйти» → `exit(0)`.
- События: `sample` с `Sample` — только пока окно открыто.
- Команды (`commands.rs`): `list_recent_samples() -> Vec<Sample>` за `RECENT_PERIOD`, `latest_sample() -> Option<Sample>`. База для чтения открывается на вызов. Ошибка команды — сериализуемый `CommandError` с `kind` и русским `message`.

**Окно** (`app/src`): типы — из `bindings/` (генерирует `cargo test`, не править; к началу этапа 3 они есть).

- `lib/api.ts` — единственное место с `invoke` и `listen`; `lib/liveSamples.svelte.ts` — загружает последние 5 минут, подписывается на `sample`, держит не больше 300 точек, снимает подписку; порядок: сначала подписка, потом загрузка, повторы по `taken_at_ms` отбрасываются.
- Имена полей в TypeScript — как в Rust (`taken_at_ms`): переименования нет.
- `App.svelte` — сетка карточек групп и график; `MetricCard.svelte` — заголовок и строки «имя — значение»; `LiveChart.svelte` — uPlot, две шкалы: загрузка процессора и графики (0–100 %) и температура процессора; размер следует за контейнером через `ResizeObserver`, всё снимается при уничтожении. `lib/format.ts` — форматирование через `Intl.NumberFormat('ru')` по правилам CLI.
- Карточка без единого значения не показывается; отдельное отсутствующее значение не показывается. До первого замера — «Жду первый замер…», при ошибке загрузки — её текст.
- Цвета — переменные CSS по роли, светлая и тёмная тема через `prefers-color-scheme`; системный шрифт.

## Файлы

| Этап | Файл | Создать / изменить | Что в нём |
|---|---|---|---|
| 1 | `crates/core/src/lib.rs` | изменить | объявления модулей |
| 1 | `crates/core/src/{constants,sample,source,clock,paths}.rs` | создать | см. выше |
| 1 | `crates/core/src/sources.rs`, `sources/macos.rs`, `sources/macos/tests.rs` | создать | источник `macmon` |
| 1 | `crates/core/src/storage.rs`, `storage/schema.rs`, `storage/row.rs`, `storage/tests.rs` | создать | база; `row.rs` — перевод `Sample` ↔ столбцы |
| 1 | `crates/core/migrations/001_create_sample.sql` | создать | таблица |
| 1 | `crates/core/src/monitor.rs`, `monitor/schedule.rs`, `monitor/schedule/tests.rs` | создать | цикл замера |
| 1 | `crates/core/tests/{storage,monitor}.rs`, `tests/common/mod.rs` | создать | интеграционные тесты и фабрики |
| 2 | `crates/core/src/ipc.rs`, `ipc/{protocol,server,client}.rs`, `lib.rs` | создать / изменить | сокет |
| 2 | `crates/core/tests/ipc.rs` | создать | сокет |
| 2 | `crates/cli/src/{main,output,output/tests}.rs`, `crates/cli/tests/status.rs` | создать / изменить | команда |
| 3 | `crates/core/src/ipc/server.rs`, `crates/core/tests/ipc.rs` | изменить | файл-замок вместо проверки подключением |
| 3 | `app/src-tauri/src/{main,startup,tray,window,commands}.rs` | создать / изменить | приложение |
| 3 | `app/src/App.svelte`, `main.ts`, `app.css`, `components/{MetricCard,LiveChart}.svelte`, `lib/{api,format,constants}.ts`, `lib/liveSamples.svelte.ts` | создать / изменить | окно |

## Тесты

Пишутся, но не запускаются исполнителем. Помощники в `tests/` возвращают `Result` или вызываются из `#[test]`: `unwrap` вне функций тестов линтер не пропустит.

- **unit, источник:** ноль мощности процессора → `None`, ноль графики → `0.0`; температуры 0, 130, 130,1 и `NaN`; доли 0, 1, 1,004 и 1,2; пустой `cpu_tiers`; нет батареи.
- **unit, расписание:** интервал без зрителей, с одним, после ухода последнего; лишний `remove_viewer`; разрыв ровно 3 интервала и на 1 мс больше; зритель появился через 4 с после фонового чтения — не разрыв; часы ушли назад.
- **unit, база:** перевод дробных в целые и обратно, все поля `None`. **unit, CLI:** форматирование чисел, скрытие пустых групп.
- **integration, база:** создание схемы, повторное открытие, запись и чтение, границы диапазона, повтор того же времени, база новее программы, чтение во время записи.
- **integration, цикл:** поддельный источник и часы: замер попадает в базу и в `listener`; ошибка источника сбрасывает последнее значение, цикл идёт дальше; `Drop` завершает поток. Без пауз по времени: ожидание — на канале с тайм-аутом.
- **integration, сокет:** ответ со значением и без; `AlreadyRunning`, пока сервер жив, и успешный запуск после его остановки; брошенный файл сокета; неверный JSON; приложение не запущено.
- **integration, CLI:** настоящий `hwstat` с `HWSTAT_DATA_DIR` и `IpcServer`: вывод, код 3 без приложения.

Путь к сокету на macOS — не длиннее 103 байт: временные папки тестов сокета создаются в `/tmp`.

## Готово, когда

- все файлы этапа сделаны, команда `format` прошла;
- линтер и типы без ошибок и предупреждений (`static`);
- новые файлы — в пределах `code.md`: ≤ 15 имён импорта, функции ≤ 40 строк и ≤ 3 позиционных аргументов; в отчёте — таблица «файл — имён импорта — строк»;
- комментариев нет, кроме закрытого списка `code.md`; блоки под маркерами, публичное сверху.

## Если неясно

Остановись и верни вопрос, если решения нет в спеке и его нельзя вывести из правил, спек противоречит правилам или коду, нужен файл вне таблицы (кроме импорта и объявления модуля).
