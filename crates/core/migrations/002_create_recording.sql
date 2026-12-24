-- Номера записей не используются повторно после удаления, поэтому AUTOINCREMENT.
CREATE TABLE recording (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT,
    started_at_ms INTEGER NOT NULL,
    ended_at_ms INTEGER,
    end_reason TEXT CHECK (end_reason IN ('stopped', 'time_limit', 'app_quit', 'interrupted')),
    CHECK ((ended_at_ms IS NULL) = (end_reason IS NULL)),
    CHECK (ended_at_ms >= started_at_ms)
) STRICT;

-- Идти может только одна запись.
CREATE UNIQUE INDEX recording_single_active ON recording ((ended_at_ms IS NULL))
WHERE ended_at_ms IS NULL;

CREATE TABLE process (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL UNIQUE
) STRICT;

-- Загрузка — проценты одного ядра, умноженные на 100: у многопоточного процесса больше 10000.
CREATE TABLE process_sample (
    taken_at_ms INTEGER NOT NULL,
    process_id INTEGER NOT NULL REFERENCES process (id),
    cpu_load_centipercent INTEGER NOT NULL,
    memory_bytes INTEGER NOT NULL,
    PRIMARY KEY (taken_at_ms, process_id)
) STRICT, WITHOUT ROWID;

-- Строка одна; пока её нет, действуют значения по умолчанию из программы.
CREATE TABLE settings (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    auto_stop_enabled INTEGER NOT NULL CHECK (auto_stop_enabled IN (0, 1)),
    auto_stop_hours INTEGER NOT NULL CHECK (auto_stop_hours BETWEEN 1 AND 168)
) STRICT;
