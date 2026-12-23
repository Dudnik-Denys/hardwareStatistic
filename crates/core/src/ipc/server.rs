use std::fs;
use std::io;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;

use super::IpcError;
use super::protocol::{RequestHandler, answer_request};

// CONSTANTS:

const SOCKET_MODE: u32 = 0o600;
const LOCK_EXTENSION: &str = "lock";

// STRUCTS:

pub struct IpcServer {
    path: PathBuf,
    is_stopping: Arc<AtomicBool>,
    worker: Option<thread::JoinHandle<()>>,
    _instance_lock: fs::File,
}

impl IpcServer {
    pub fn start(path: &Path, handler: RequestHandler) -> Result<Self, IpcError> {
        let instance_lock = acquire_instance_lock(path)?;
        let listener = bind_socket(path)?;
        let is_stopping = Arc::new(AtomicBool::new(false));
        let stop_flag = Arc::clone(&is_stopping);
        let worker = thread::spawn(move || serve_connections(&listener, &handler, &stop_flag));
        Ok(Self {
            path: path.to_path_buf(),
            is_stopping,
            worker: Some(worker),
            _instance_lock: instance_lock,
        })
    }
}

impl Drop for IpcServer {
    fn drop(&mut self) {
        self.is_stopping.store(true, Ordering::SeqCst);
        let is_woken = UnixStream::connect(&self.path).is_ok();
        if let Some(worker) = self.worker.take()
            && is_woken
        {
            let _ = worker.join();
        }
        let _ = fs::remove_file(&self.path);
    }
}

// FUNCTIONS:

fn acquire_instance_lock(socket_path: &Path) -> Result<fs::File, IpcError> {
    let lock_file = fs::File::options()
        .write(true)
        .create(true)
        .truncate(false)
        .open(socket_path.with_extension(LOCK_EXTENSION))?;
    match lock_file.try_lock() {
        Ok(()) => Ok(lock_file),
        Err(fs::TryLockError::WouldBlock) => Err(IpcError::AlreadyRunning),
        Err(fs::TryLockError::Error(error)) => Err(error.into()),
    }
}

fn bind_socket(path: &Path) -> Result<UnixListener, IpcError> {
    remove_abandoned_socket(path)?;
    let listener = UnixListener::bind(path)?;
    fs::set_permissions(path, fs::Permissions::from_mode(SOCKET_MODE))?;
    Ok(listener)
}

fn remove_abandoned_socket(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

fn serve_connections(listener: &UnixListener, handler: &RequestHandler, is_stopping: &AtomicBool) {
    for connection in listener.incoming() {
        if is_stopping.load(Ordering::SeqCst) {
            break;
        }

        if let Ok(stream) = connection {
            let _ = answer_request(&stream, handler);
        }
    }
}
