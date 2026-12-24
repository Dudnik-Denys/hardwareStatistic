# Спек: запись сеанса

## Цель

Пользователь запускает запись (терминал, строка меню или окно), работает в тяжёлом приложении, останавливает её и смотрит отчёт: график, минимум, среднее и максимум показателей, самые прожорливые процессы. Во время записи показатели и процессы снимаются раз в секунду. Забытая запись останавливается сама; срок настраивается, автоостановку можно отключить.

Работа идёт тремя этапами, каждый — отдельный запуск: **этап 1** — ядро, **этап 2** — сокет и CLI, **этап 3** — приложение и окно. Выполняй только этап, названный в задании.

## Вне задачи

`hwstat top`, снимки процессов в фоне, экран истории, поминутные средние, удаление старых данных, сравнение и экспорт записей, удаление и переименование из терминала, настройки из терминала, автозапуск при входе, запрет сна во время записи, уведомления, загрузка графики по процессам, e2e-тесты.

## Правила, которые прочитать

`code.md` — всегда. Этап 1: `rust.md`, `sensors.md`, `tests.md`. Этап 2: `rust.md`, `ipc.md`, `tests.md`. Этап 3: `rust.md`, `app.md`, `typescript.md`.

## Решения

### Общее

- В коде и командах — `recording`, в текстах — «запись».
- Новая зависимость одна, на этапе 2: `chrono = { version = "0.4", default-features = false, features = ["clock"] }` в `crates/cli/Cargo.toml` (местное время). Другие зависимости и настройки линтеров не меняются.
- Время — `i64`, миллисекунды UTC. «Нет данных» — `None` / `NULL` / `null`.
- Новые типы ядра, которые видит окно, — `Debug, Clone, PartialEq, Serialize, Deserialize, TS` с `#[ts(export)]`; перечисления — `rename_all = "snake_case"`.
- Показатели не дублируются: запись — отрезок времени в общей таблице `sample`.
- Загрузка процесса — проценты **одного ядра**, бывает больше 100; загрузка процессора в `Sample` — доля всей машины. В текстах это различие подписано.
- Дата и время в текстах: «24 декабря 2026, 14:30», местный часовой пояс. Запись без имени называется датой и временем начала.

### Этап 1. Ядро (`crates/core`)

**Схема.** `migrations/002_create_recording.sql` уже создан и проверен — не менять, только подключить в `storage/schema.rs`. Таблицы `recording`, `process`, `process_sample`, `settings`.

**Модель** (`recording.rs`):

| Тип | Содержимое |
|---|---|
| `Recording` | `id: i64`, `name: Option<String>`, `started_at_ms: i64`, `ended_at_ms: Option<i64>`, `end_reason: Option<EndReason>` |
| `EndReason` | `Stopped`, `TimeLimit`, `AppQuit`, `Interrupted`; в базе — те же слова в `snake_case` |
| `RecordingName` | обёртка над `String`; `RecordingName::parse(&str) -> Result<Option<RecordingName>, RecordingError>`: обрезает пробелы по краям; пусто → `None`; длиннее `RECORDING_NAME_CHARS_MAX` (100 символов, не байт) или есть управляющий символ → `InvalidName` |
| `RecordingError` | `AlreadyActive`, `NotActive`, `NotFound`, `InvalidName`, `InvalidSettings`, `NoReply`, `Storage(String)`; `thiserror` с русскими сообщениями, `Serialize`/`Deserialize` c `#[serde(tag = "kind", content = "detail", rename_all = "snake_case")]`; `From<StorageError>` — через `to_string()`. Удаление идущей записи → `AlreadyActive` |

**Настройки** (`settings.rs`): `Settings { auto_stop: AutoStop }`, `AutoStop { is_enabled: bool, hours: u32 }`. По умолчанию включено, 12 часов; допустимо от 1 до 168 (константы в `constants.rs`, проверка — метод `Settings::validate() -> Result<(), RecordingError>`). Строки в таблице нет → значения по умолчанию.

**Процессы** (`process.rs`, `sources/ps.rs`):

- `trait ProcessSource { fn read_processes(&mut self) -> Result<Vec<ProcessReading>, SourceError>; }`; `ProcessReading { pid: u32, name: String, cpu_time: Duration, memory_bytes: u64 }`; `ProcessUsage { name: String, load_percent: f32, memory_bytes: u64 }`.
- `PsSource` запускает `/bin/ps -A -c -o pid=,time=,rss=,comm=` с `LC_ALL=en_US.UTF-8`: без неё при запуске из Finder нелатинские имена приходят в виде `M-PM-…`. `stdin` и `stderr` — `null`. Не запустилась или код не 0 → `SourceError::Unavailable`. Сам процесс `ps` из результата исключается по pid.
- Разбор вывода — чистая функция `parse_processes(&str) -> Vec<ProcessReading>`: поля через пробелы, имя — весь остаток строки (бывает с пробелами); `time` — `[[дни-]часы:]минуты:секунды.сотые`, минут бывает больше 60 (`244:57.54`); `rss` — в КиБ. Неразобранная строка пропускается.
- `ProcessTracker` — чистая логика без запуска `ps`. `set_baseline(readings, now_ms)` запоминает счётчики. `measure_usage(readings, now_ms) -> Vec<ProcessUsage>` считает загрузку как прирост процессорного времени за прошедшее время и запоминает новые счётчики. Процесса не было, под этим pid другое имя или счётчик уменьшился → прирост равен всему его `cpu_time`. Нет опорного снимка или прошло ≤ 0 мс → пустой список.
- Одинаковые имена складываются (загрузка и память). Остаются `PROCESS_LEADERS` (10) первых по загрузке, из них только с ненулевой, и 10 первых по памяти, без повторов. При равенстве — по имени.

**Хранилище.** Новые методы `Database` — в подмодулях `storage/recording.rs`, `storage/report.rs`, `storage/settings.rs`:

- `insert_snapshot(&Sample, &[ProcessUsage])` — замер и процессы одной транзакцией. `insert_sample` остаётся. Имена процессов — `INSERT OR IGNORE` в `process`, номер берётся запросом по имени, в памяти не хранится: удаление записи может убрать имя.
- `insert_recording(name, started_at_ms) -> Recording`; `finish_recording(id, ended_at_ms, EndReason) -> Recording`; `rename_recording(id, name) -> Option<Recording>`; `find_recording(id) -> Option<Recording>`; `find_latest_recording()`; `list_recordings()` — новые сверху; `find_last_sample_time(TimeRange) -> Option<i64>`.
- `delete_recording(id)` — одной транзакцией: строка записи, `process_sample` её отрезка, имена в `process`, на которые больше никто не ссылается. Замеры `sample` остаются: это общая история со своим сроком хранения.
- `read_settings() -> Settings`, `save_settings(&Settings)`.
- `recording_details(id, now_ms) -> Option<RecordingDetails>`; для идущей записи конец отрезка — `now_ms`.

**Отчёт** (типы — `report.rs`, запросы — `storage/report.rs`):

| Тип | Поля |
|---|---|
| `RecordingDetails` | `report: RecordingReport`, `chart: RecordingChart` |
| `RecordingReport` | `recording`, `duration_ms`, `missed_ms`, `summary: Option<MetricsSummary>`, `processes: ProcessLeaders` |
| `MetricsSummary` | `minimum: Metrics`, `average: Metrics`, `maximum: Metrics`; нет замеров → `None` |
| `ProcessLeaders` | `by_load: Vec<ProcessSummary>`, `by_memory: Vec<ProcessSummary>` — до 10 в каждом |
| `ProcessSummary` | `name`, `average_load_percent: f32`, `peak_load_percent: f32`, `peak_memory_bytes: u64` |
| `RecordingChart` | `gap_ms: i64`, `samples: Vec<Sample>` |

- CLI график не нужен: отдельно доступен `recording_report(id, now_ms) -> Option<RecordingReport>`.
- Замеры записи — `taken_at_ms` больше начала и не больше конца.
- Минимум, среднее, максимум считает SQL по всем замерам отрезка, столбцы — из `COLUMNS` в `storage/row.rs`, второй их список не заводится. Среднее — `CAST(ROUND(AVG(…)) AS INTEGER)`.
- `missed_ms` — сумма промежутков длиннее 3 × `LIVE_INTERVAL` между соседними замерами, включая от начала до первого и от последнего до конца (проверенный приём — `LAG`). Это сон и отказы датчиков.
- График: отрезок до `CHART_POINTS_MAX` (1200) интервалов `LIVE_INTERVAL` — замеры как есть; длиннее — средние по равным отрезкам, не больше 1200 точек, время точки — среднее время её замеров, пустые отрезки не возвращаются. `gap_ms` — три шага: соседние точки дальше друг от друга линией не соединяются.
- Средняя загрузка процесса — сумма его загрузок, делённая на число снимков процессов в записи (не вошёл в первые 10 — считается нулём).

**Цикл замера** (`monitor.rs`, `monitor/recorder.rs`, `monitor/client.rs`):

- В базу пишет только поток замера. `MonitorDeps` получает `process_source: Box<dyn ProcessSource + Send>`.
- `MonitorClient` (`Clone`) заменяет `LatestSampleReader`, `Monitor::client()` — `latest_reader()`. Методы: `latest_sample()`, `active_recording()`, `start_recording(Option<RecordingName>) -> Result<Recording, RecordingError>`, `stop_recording()`, `rename_recording(id, Option<RecordingName>)` — тот же результат; `delete_recording(id)`, `save_settings(Settings)` — `Result<(), RecordingError>`. Команда идёт в канал потока вместе с каналом ответа; ответа нет `REPLY_TIMEOUT` (1,5 с — меньше тайм-аута сокета) или поток завершён → `NoReply`.
- **Старт:** если запись идёт → `AlreadyActive`. Показатели читаются и отбрасываются, снимок процессов становится опорным: нагрузка до начала в запись не попадает. `now_ms` берётся до чтения — это и начало записи, и `mark_read`. Ошибка датчика старту не мешает, ошибка базы — мешает.
- **Во время записи** интервал — `LIVE_INTERVAL` независимо от зрителей (`SampleSchedule::set_recording(bool)`); на каждом замере читаются и процессы. Ошибка процессов → новое событие `MonitorEvent::ProcessesFailed(SourceError)`, показатели сохраняются. Вне записи `ps` не запускается.
- **После разрыва** (сон) отбрасываются и показатели, и загрузка процессов: снимок становится новым опорным.
- **Завершение:** `stop_recording` → `Stopped`, конец — «сейчас». Срок вышел (`now − начало ≥ часы`, автоостановка включена, проверка перед каждым замером и после смены настроек) → `TimeLimit`. Остановка `Monitor` → `AppQuit`, конец — «сейчас».
- **Сбой:** при запуске потока запись без конца закрывается с `Interrupted`. Для `TimeLimit` и `Interrupted` конец — время последнего замера записи, а без замеров — её начало: часы сна после последнего замера в запись не входят.
- Часы ушли назад: конец не раньше начала.
- `MonitorEvent::RecordingChanged(Option<Recording>)` — после старта, завершения и переименования идущей записи. Общее состояние обновляется до ответа и события.
- `Monitor::shutdown(&self)` останавливает поток и дожидается его, повторный вызов безопасен; `Drop` вызывает его же. Нужен отдельно, потому что `Drop` состояния Tauri при выходе не гарантирован.

### Этап 2. Сокет и CLI

**Протокол:** `Request::StartRecording { name: Option<String> }`, `Request::StopRecording`; `Response::RecordingStarted { recording }`, `RecordingStopped { recording }`, `RecordingRejected { error: RecordingError }`. Имя проверяет приложение через `RecordingName::parse`. Обработчик запросов в `app/src-tauri/src/startup.rs` на этом этапе переводится на `MonitorClient` и новые запросы; клиент ещё не готов → `RecordingRejected { NoReply }`.

**Команды:**

| Команда | Поведение |
|---|---|
| `hwstat` | как сейчас |
| `hwstat rec start [имя]` | «Запись № 5 началась: Рендер видео» |
| `hwstat rec stop` | останавливает и печатает отчёт |
| `hwstat rec list` | номер, имя, начало, длительность; идущая — «идёт»; пусто — «Записей ещё нет» |
| `hwstat rec report [номер]` | отчёт; без номера — по последней записи, в том числе идущей |

- `list` и `report` читают базу напрямую и работают без приложения; файла базы нет → «Записей ещё нет». Номер не найден → «Запись № 9 не найдена», код 1. Коды выхода прежние (`ipc.md`).
- Отчёт: заголовок (номер и имя), начало, длительность («2 ч 10 мин», «45 с»), причина завершения, если она не `Stopped`; «Без замеров: …», если `missed_ms > 0`; таблица «показатель — минимум — среднее — максимум»; процессы по загрузке (средняя и пик, подпись «% одного ядра») и по памяти (пик).
- Причины: `TimeLimit` — «остановлена автоматически», `AppQuit` — «завершена при выходе из приложения», `Interrupted` — «прервана: приложение закрылось неожиданно».
- В таблице — все показатели, кроме объёма памяти «Всего» и признаков батареи. Показатель без данных не печатается. Форматирование чисел — готовое из `output.rs`; отчёт — в `output/report.rs`, даты — в `output/time.rs`, часовой пояс передаётся параметром.

### Этап 3. Приложение и окно

**Название:** `productName` в `tauri.conf.json`, заголовок окна и `<title>` — `Hardware Statistic`, пункт меню — «Открыть Hardware Statistic». Идентификатор `app.hwstat`, папка данных, команда `hwstat` и имя программы `hwstat-app` не меняются.

**Строка меню:** «Открыть Hardware Statistic», «Начать запись» / «Остановить запись», «Выйти».

- Текст пункта меняется по `RecordingChanged`; пока запись идёт, перед показателями — «● ».
- «Начать запись» запускает её сразу, без имени и без окна. «Остановить запись» останавливает и открывает окно с отчётом.
- Действие выбирается по `active_recording()` в момент щелчка. Вызовы `MonitorClient` — вне главного потока (`tauri::async_runtime::spawn_blocking`), меню и окно — на главном.
- Открыть отчёт: `AppState` хранит номер запрошенной записи, окно забирает его командой `take_requested_recording` при загрузке и по событию `recording_requested`.
- `RunEvent::Exit` → `Monitor::shutdown()`.

**Команды Tauri** — все `(async)`, тонкие: `list_recordings`, `recording_details(id)`, `active_recording`, `start_recording(name)`, `stop_recording`, `rename_recording(id, name)`, `delete_recording(id)`, `read_settings`, `save_settings(settings)`, `take_requested_recording`. `CommandErrorKind` получает `Recording`, `CommandError` — `From<RecordingError>`. Событие `recording_changed` — `Option<Recording>`. Чтение — `Database::open_reader`, изменения — `MonitorClient`.

**Окно:** вкладки «Сейчас», «Записи», «Настройки».

- **Над вкладками** — `RecordingControls.svelte`: поле имени (необязательное, «Название записи»), кнопка «Начать запись»; пока идёт — имя, время с начала и «Остановить запись». После остановки открывается отчёт этой записи.
- **«Сейчас»** — нынешний экран. Живые значения собираются независимо от открытой вкладки.
- **«Записи»** — список (имя, начало, длительность) и рядом выбранная запись: заголовок с переименованием, строка «Без замеров», график, таблица «минимум, среднее, максимум», две таблицы процессов. Удаление — в два шага внутри страницы («Удалить» → «Удалить навсегда» / «Отмена»), системного `confirm` нет; у идущей записи кнопки удаления нет. Отчёт идущей записи сам не обновляется, есть «Обновить». Пусто — «Записей ещё нет».
- **«Настройки»** — чекбокс «Останавливать запись автоматически» и числовое поле «Через … часов» (1–168); без чекбокса поле неактивно. Сохраняется сразу при изменении; ошибка показывается рядом, прежнее значение возвращается.
- `LiveChart.svelte` переименовывается в `MetricChart.svelte` (`git mv`) и получает `gapMs`: между точками, которые дальше друг от друга, линия рвётся (в данные uPlot вставляется точка с `null`). Живой экран передаёт `ChartConst.LIVE_GAP_MS` = 15 000 (три фоновых интервала), отчёт — `gap_ms` из ядра.
- Состояние записей и настроек — модули `.svelte.ts`, вызовы — только в `lib/api.ts`. Список обновляется по `recording_changed` и после своих действий.
- Управление доступно с клавиатуры, у полей есть подписи; цвета — переменные CSS по роли, обе темы.

## Образцы

- `crates/core/src/storage.rs`, `storage/row.rs` — запросы и перевод столбцов.
- `crates/core/src/monitor.rs`, `monitor/schedule.rs` — канал команд, общее состояние, чистое расписание.
- `crates/core/src/sources/macos.rs` — адаптер источника и чистые преобразования.
- `crates/core/tests/monitor.rs`, `tests/common/mod.rs` — поддельные источник и часы, фабрики.
- `crates/cli/src/output.rs`, `crates/cli/tests/status.rs` — вывод и проверка настоящей команды.
- `app/src-tauri/src/{startup,tray,window,commands}.rs`, `app/src/lib/{api,format}.ts`, `lib/liveSamples.svelte.ts`, `components/MetricCard.svelte` — приложение и окно.

## Файлы

| Этап | Файл | Создать / изменить | Что в нём |
|---|---|---|---|
| 1 | `crates/core/src/lib.rs`, `constants.rs`, `sources.rs` | изменить | модули и константы |
| 1 | `crates/core/src/{recording,settings,process,report}.rs`, `recording/tests.rs`, `settings/tests.rs`, `process/tests.rs` | создать | типы, проверка имени и настроек, `ProcessTracker` |
| 1 | `crates/core/src/sources/ps.rs`, `sources/ps/tests.rs` | создать | `PsSource` и разбор вывода |
| 1 | `crates/core/src/storage.rs`, `storage/{schema,row}.rs`, `storage/tests.rs` | изменить | схема 2, `insert_snapshot`, столбцы для отчёта |
| 1 | `crates/core/src/storage/{recording,report,settings}.rs` | создать | методы `Database` |
| 1 | `crates/core/src/monitor.rs`, `monitor/schedule.rs`, `monitor/schedule/tests.rs` | изменить | команды записи |
| 1 | `crates/core/src/monitor/{recorder,client}.rs` | создать | ход записи, `MonitorClient` |
| 1 | `crates/core/tests/{monitor,storage}.rs`, `tests/common/mod.rs` | изменить | версия схемы 2, общие фабрики и подделки |
| 1 | `crates/core/tests/{recording,report}.rs` | создать | запись и отчёт |
| 1 | `app/src-tauri/src/startup.rs` | изменить | только чтобы собиралось: `process_source`, `client()`, новые события |
| 2 | `crates/core/src/ipc/protocol.rs`, `crates/core/tests/ipc.rs`, `app/src-tauri/src/startup.rs` | изменить | запросы записи |
| 2 | `crates/cli/Cargo.toml`, `crates/cli/src/main.rs`, `src/output.rs` | изменить | подкоманды |
| 2 | `crates/cli/src/recording.rs`, `src/output/{report,time}.rs` и их `tests.rs`, `crates/cli/tests/recording.rs` | создать | команды `rec`, отчёт, даты |
| 3 | `app/src-tauri/tauri.conf.json`, `app/index.html`, `app/src-tauri/src/{main,startup,tray,window,commands}.rs`, `tray/tests.rs` | изменить | название, меню, события, выход |
| 3 | `app/src-tauri/src/commands/recordings.rs` | создать | команды записей и настроек |
| 3 | `app/src/App.svelte`, `app.css`, `lib/{api,format,constants}.ts` | изменить | вкладки, вызовы, даты и длительности |
| 3 | `app/src/components/LiveChart.svelte` → `MetricChart.svelte` | переименовать, изменить | общий график с разрывами |
| 3 | `app/src/components/{LiveView,RecordingControls,RecordingsView,RecordingDetails,SummaryTable,ProcessTable,SettingsView}.svelte`, `lib/{recordings,settings}.svelte.ts` | создать | экраны и состояние |

## Тесты

Пишутся, но не запускаются исполнителем. Без пауз по времени: ожидание — на канале с тайм-аутом, часы подменяются.

- **unit, разбор `ps`:** имя с пробелами и кириллицей; `0:00.47`, `244:57.54`, `1:02:03.00`, `2-01:02:03.00`; повреждённая строка пропускается; КиБ → байты.
- **unit, `ProcessTracker`:** без опорного снимка — пусто; прирост 0,5 с за 1 с → 50 %; больше 100 %; новый процесс; тот же pid с другим именем; уменьшившийся счётчик; сложение одинаковых имён; 11-й по загрузке, но первый по памяти остаётся; часы назад.
- **unit, имя и настройки:** пустое и из пробелов → `None`; 100 и 101 символ кириллицей; управляющий символ; часы 0, 1, 168, 169.
- **unit, расписание:** интервал при записи без зрителей, со зрителем и после завершения.
- **unit, CLI:** дата в заданном поясе, длительности (45 с, 1 мин, 2 ч 10 мин), отчёт без показателей, причины завершения.
- **integration, схема:** база версии 1 с замерами обновляется до 2 без потерь (версия 1 создаётся прямым SQL — с комментарием-причиной).
- **integration, запись:** старт и остановка; первое чтение не попало в базу; второй старт → `AlreadyActive`; остановка без записи → `NotActive`; процессы читаются только при записи; ошибка процессов не теряет показатели; автоостановка по сроку, при отключённой настройке её нет, уменьшение срока закрывает идущую запись; сон — разрыв и `missed_ms`; срок вышел во сне — конец равен последнему замеру; `shutdown` → `AppQuit`; незакрытая запись после перезапуска → `Interrupted`; переименование; удаление идущей → `AlreadyActive`.
- **integration, отчёт:** минимум, среднее, максимум; отсутствующий показатель; запись без замеров; замер ровно в начале не входит, ровно в конце — входит; 1200 интервалов — точки как есть, больше — не более 1200; средняя загрузка процесса, которого нет в части снимков; удаление убирает процессы только своей записи и сохраняет замеры.
- **integration, сокет и CLI:** `rec start` с именем и без, `rec stop` с отчётом, отказ → код 1, без приложения → код 3; `rec list` и `rec report` без приложения, без базы, с неизвестным номером.

## Готово, когда

- все файлы этапа сделаны, команда `format` прошла;
- линтер и типы без ошибок, новых предупреждений нет;
- новые и изменённые файлы — в пределах `code.md`: ≤ 15 имён импорта, функции ≤ 40 строк и ≤ 3 позиционных аргументов, имена «глагол + сущность»; в отчёте — таблица «файл — имён импорта — строк»;
- комментариев нет, кроме закрытого списка `code.md`; блоки файла под маркерами, порядок «публичное сверху»;
- вне записи не запускается ни одного нового процесса и таймера: фон остаётся прежним.

Проверяет основной агент: прогоны, после этапа 1 — обновление `app/src/bindings/` (`cargo test`), после этапа 3 — цена записи и память фона на готовой сборке, ручная проверка окна и строки меню.

## Если неясно

Исполнитель останавливается и возвращает вопрос, а не выбирает сам, если: решения нет в спеке и его нельзя однозначно вывести из правил; спек противоречит правилам или коду; задача требует изменить файл вне таблицы, кроме очевидных мелочей (импорт, объявление модуля).
