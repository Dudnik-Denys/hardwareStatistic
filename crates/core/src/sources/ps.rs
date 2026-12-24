#[cfg(test)]
mod tests;

use std::io;
use std::process::{Command, Output, Stdio};
use std::time::Duration;

use crate::process::{ProcessReading, ProcessSource};
use crate::source::SourceError;

// CONSTANTS:

const PS_PATH: &str = "/bin/ps";
const PS_ARGUMENTS: [&str; 4] = ["-A", "-c", "-o", "pid=,time=,rss=,comm="];
const PS_LOCALE: &str = "en_US.UTF-8";
const SECONDS_PER_MINUTE: u64 = 60;
const SECONDS_PER_HOUR: u64 = 60 * SECONDS_PER_MINUTE;
const SECONDS_PER_DAY: u64 = 24 * SECONDS_PER_HOUR;
const HUNDREDTH_DIGITS: usize = 2;
const MILLIS_PER_HUNDREDTH: u64 = 10;
const BYTES_PER_KIB: u64 = 1024;

// STRUCTS:

#[derive(Default)]
pub struct PsSource;

impl PsSource {
    pub fn new() -> Self {
        Self
    }
}

impl ProcessSource for PsSource {
    fn read_processes(&mut self) -> Result<Vec<ProcessReading>, SourceError> {
        let (ps_pid, output) = run_ps().map_err(describe_failure)?;
        if !output.status.success() {
            return Err(SourceError::Unavailable(output.status.to_string()));
        }

        let mut readings = parse_processes(&String::from_utf8_lossy(&output.stdout));
        readings.retain(|reading| reading.pid != ps_pid);
        Ok(readings)
    }
}

// FUNCTIONS:

fn run_ps() -> io::Result<(u32, Output)> {
    let child = Command::new(PS_PATH)
        .args(PS_ARGUMENTS)
        .env("LC_ALL", PS_LOCALE)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let pid = child.id();
    Ok((pid, child.wait_with_output()?))
}

fn describe_failure(error: io::Error) -> SourceError {
    SourceError::Unavailable(error.to_string())
}

fn parse_processes(output: &str) -> Vec<ProcessReading> {
    output.lines().filter_map(parse_process).collect()
}

fn parse_process(line: &str) -> Option<ProcessReading> {
    let (pid, rest) = split_field(line)?;
    let (cpu_time, rest) = split_field(rest)?;
    let (resident_kib, rest) = split_field(rest)?;
    let name = rest.trim();

    if name.is_empty() {
        return None;
    }

    Some(ProcessReading {
        pid: pid.parse().ok()?,
        name: name.to_owned(),
        cpu_time: parse_cpu_time(cpu_time)?,
        memory_bytes: resident_kib
            .parse::<u64>()
            .ok()?
            .checked_mul(BYTES_PER_KIB)?,
    })
}

fn split_field(text: &str) -> Option<(&str, &str)> {
    text.trim_start().split_once(char::is_whitespace)
}

fn parse_cpu_time(text: &str) -> Option<Duration> {
    let (days, clock) = match text.split_once('-') {
        Some((days, clock)) => (parse_number(days)?, clock),
        None => (0, text),
    };
    let (clock, hundredths) = clock.split_once('.')?;

    if hundredths.len() != HUNDREDTH_DIGITS {
        return None;
    }

    let seconds = days * SECONDS_PER_DAY + parse_clock_seconds(clock)?;
    let fraction_ms = parse_number(hundredths)? * MILLIS_PER_HUNDREDTH;
    Some(Duration::from_secs(seconds) + Duration::from_millis(fraction_ms))
}

fn parse_clock_seconds(clock: &str) -> Option<u64> {
    let parts: Vec<u64> = clock.split(':').map(parse_number).collect::<Option<_>>()?;
    match parts[..] {
        [minutes, seconds] => Some(minutes * SECONDS_PER_MINUTE + seconds),
        [hours, minutes, seconds] => {
            Some(hours * SECONDS_PER_HOUR + minutes * SECONDS_PER_MINUTE + seconds)
        }
        _ => None,
    }
}

fn parse_number(text: &str) -> Option<u64> {
    text.parse::<u32>().ok().map(u64::from)
}
