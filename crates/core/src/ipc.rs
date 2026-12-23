pub mod client;
pub mod protocol;
pub mod server;

use std::io;
use std::os::unix::net::UnixStream;
use std::time::Duration;

use thiserror::Error;

// TYPES:

#[derive(Debug, Error)]
pub enum IpcError {
    #[error("приложение hwstat уже запущено")]
    AlreadyRunning,
    #[error("приложение hwstat не запущено")]
    AppNotRunning,
    #[error("ошибка сокета: {0}")]
    Io(#[from] io::Error),
    #[error("неверное сообщение в сокете")]
    InvalidMessage,
}

// CONSTANTS:

const IO_TIMEOUT: Duration = Duration::from_secs(2);

// FUNCTIONS:

fn apply_timeouts(stream: &UnixStream) -> io::Result<()> {
    stream.set_read_timeout(Some(IO_TIMEOUT))?;
    stream.set_write_timeout(Some(IO_TIMEOUT))
}
