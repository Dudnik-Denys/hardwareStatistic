use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use super::{IpcError, apply_timeouts};
use crate::recording::{Recording, RecordingError};
use crate::sample::Sample;

// TYPES:

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Request {
    LatestSample,
    StartRecording { name: Option<String> },
    StopRecording,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
// Ответ живёт одно соединение: выделять память ради размера варианта незачем.
#[allow(clippy::large_enum_variant)]
pub enum Response {
    LatestSample { sample: Option<Sample> },
    RecordingStarted { recording: Recording },
    RecordingStopped { recording: Recording },
    RecordingRejected { error: RecordingError },
    Unsupported,
}

pub type RequestHandler = Box<dyn Fn(Request) -> Response + Send>;

// CONSTANTS:

const MAX_LINE_BYTES: u64 = 64 * 1024;
const LINE_END: u8 = b'\n';

// FUNCTIONS:

pub(super) fn answer_request(
    mut stream: &UnixStream,
    handler: &RequestHandler,
) -> Result<(), IpcError> {
    apply_timeouts(stream)?;
    let response = match read_message(stream) {
        Ok(request) => handler(request),
        Err(IpcError::InvalidMessage) => Response::Unsupported,
        Err(error) => return Err(error),
    };
    write_message(&mut stream, &response)
}

pub(super) fn write_message(
    writer: &mut impl Write,
    message: &impl Serialize,
) -> Result<(), IpcError> {
    let mut line = serde_json::to_vec(message).map_err(|_| IpcError::InvalidMessage)?;
    line.push(LINE_END);
    writer.write_all(&line)?;
    Ok(())
}

pub(super) fn read_message<T: DeserializeOwned>(reader: impl Read) -> Result<T, IpcError> {
    let line = read_line(reader)?;
    serde_json::from_slice(&line).map_err(|_| IpcError::InvalidMessage)
}

fn read_line(reader: impl Read) -> Result<Vec<u8>, IpcError> {
    let mut line = Vec::new();
    let limited = reader.take(MAX_LINE_BYTES + 1);
    BufReader::new(limited).read_until(LINE_END, &mut line)?;
    if line.pop() != Some(LINE_END) {
        return Err(IpcError::InvalidMessage);
    }
    Ok(line)
}
