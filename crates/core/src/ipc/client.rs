use std::io;
use std::os::unix::net::UnixStream;
use std::path::Path;

use super::protocol::{Request, Response, read_message, write_message};
use super::{IpcError, apply_timeouts};

// FUNCTIONS:

pub fn send_request(path: &Path, request: &Request) -> Result<Response, IpcError> {
    let mut stream = connect_to_app(path)?;
    apply_timeouts(&stream)?;
    write_message(&mut stream, request)?;
    read_message(&stream)
}

fn connect_to_app(path: &Path) -> Result<UnixStream, IpcError> {
    UnixStream::connect(path).map_err(|error| match error.kind() {
        io::ErrorKind::NotFound | io::ErrorKind::ConnectionRefused => IpcError::AppNotRunning,
        _ => IpcError::Io(error),
    })
}
