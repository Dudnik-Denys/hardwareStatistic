use super::*;

// CONSTANTS:

const DAY_MS: u64 = 1000 * SECONDS_PER_DAY;
const HOUR_MS: u64 = 1000 * SECONDS_PER_HOUR;

// FUNCTIONS:

fn create_reading(pid: u32, name: &str, cpu_ms: u64) -> ProcessReading {
    ProcessReading {
        pid,
        name: name.to_owned(),
        cpu_time: Duration::from_millis(cpu_ms),
        memory_bytes: 2048 * BYTES_PER_KIB,
    }
}

#[test]
fn keeps_spaces_and_cyrillic_in_the_name() {
    let output = "  501   0:00.47   2048 Помощник рендера (GPU)\n";

    assert_eq!(
        parse_processes(output),
        [create_reading(501, "Помощник рендера (GPU)", 470)]
    );
}

#[test]
fn reads_every_processor_time_shape() {
    let cases = [
        ("0:00.47", 470),
        ("244:57.54", 244 * 60_000 + 57_540),
        ("1:02:03.00", HOUR_MS + 123_000),
        ("2-01:02:03.00", 2 * DAY_MS + HOUR_MS + 123_000),
    ];

    for (text, expected_ms) in cases {
        assert_eq!(
            parse_cpu_time(text),
            Some(Duration::from_millis(expected_ms)),
            "{text}"
        );
    }
}

#[test]
fn skips_damaged_lines() {
    let output = concat!(
        "  1 0:00.47 2048 launchd\n",
        "  2 oops 2048 broken\n",
        "  3 0:00.47\n",
        "\n",
        "  4 0:00.47 2048 \n",
        "  5 0:00.47 2048 finder\n",
    );

    assert_eq!(
        parse_processes(output),
        [
            create_reading(1, "launchd", 470),
            create_reading(5, "finder", 470),
        ]
    );
}

#[test]
fn converts_resident_kibibytes_to_bytes() {
    let readings = parse_processes("7 0:00.00 3 tiny\n");

    assert_eq!(readings[0].memory_bytes, 3 * BYTES_PER_KIB);
}
