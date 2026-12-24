-- Сводка завершённой минуты: kind 0 — минимум, 1 — среднее, 2 — максимум; taken_at_ms — начало минуты.
-- Единицы — как в sample.
CREATE TABLE sample_minute (
    kind INTEGER NOT NULL CHECK (kind IN (0, 1, 2)),
    taken_at_ms INTEGER NOT NULL,
    cpu_load_centipercent INTEGER,
    cpu_frequency_mhz INTEGER,
    cpu_power_milliwatts INTEGER,
    cpu_temperature_centicelsius INTEGER,
    gpu_load_centipercent INTEGER,
    gpu_frequency_mhz INTEGER,
    gpu_power_milliwatts INTEGER,
    gpu_temperature_centicelsius INTEGER,
    gpu_memory_bytes INTEGER,
    memory_used_bytes INTEGER,
    memory_total_bytes INTEGER,
    swap_used_bytes INTEGER,
    memory_pressure_percent INTEGER,
    neural_engine_milliwatts INTEGER,
    chip_milliwatts INTEGER,
    system_milliwatts INTEGER,
    disk_read_bytes INTEGER,
    disk_written_bytes INTEGER,
    network_received_bytes INTEGER,
    network_sent_bytes INTEGER,
    battery_charge_percent INTEGER,
    battery_is_charging INTEGER,
    battery_is_plugged INTEGER,
    PRIMARY KEY (kind, taken_at_ms)
) STRICT, WITHOUT ROWID;

-- Самые прожорливые процессы минуты; taken_at_ms — начало минуты, единицы — как в process_sample.
CREATE TABLE process_minute (
    taken_at_ms INTEGER NOT NULL,
    process_id INTEGER NOT NULL REFERENCES process (id),
    cpu_load_centipercent INTEGER NOT NULL,
    memory_bytes INTEGER NOT NULL,
    PRIMARY KEY (taken_at_ms, process_id)
) STRICT, WITHOUT ROWID;

-- Последняя минута, в которой имя есть в process_minute; NULL — его там нет.
-- Без столбца поиск неиспользуемых имён просматривал бы всю process_minute: 1,1 с на данных за год.
ALTER TABLE process ADD COLUMN last_minute_ms INTEGER;
