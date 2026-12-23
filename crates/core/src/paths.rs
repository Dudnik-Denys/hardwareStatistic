use std::env;
use std::fs;
use std::io;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

use thiserror::Error;

use crate::constants::APP_IDENTIFIER;

// TYPES:

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum PathError {
    #[error("не задана переменная окружения HOME")]
    HomeNotFound,
}

// CONSTANTS:

const DATA_DIR_VARIABLE: &str = "HWSTAT_DATA_DIR";
const HOME_VARIABLE: &str = "HOME";
const APP_SUPPORT_DIR: &str = "Library/Application Support";
const DATABASE_FILE: &str = "history.sqlite";
const SOCKET_FILE: &str = "hwstat.sock";
const DATA_DIR_MODE: u32 = 0o700;

// STRUCTS:

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppPaths {
    pub data_dir: PathBuf,
    pub database: PathBuf,
    pub socket: PathBuf,
}

impl AppPaths {
    pub fn in_directory(data_dir: PathBuf) -> Self {
        Self {
            database: data_dir.join(DATABASE_FILE),
            socket: data_dir.join(SOCKET_FILE),
            data_dir,
        }
    }

    pub fn from_environment() -> Result<Self, PathError> {
        let data_dir = match read_path_variable(DATA_DIR_VARIABLE) {
            Some(data_dir) => data_dir,
            None => default_data_dir()?,
        };
        Ok(Self::in_directory(data_dir))
    }

    pub fn create_data_dir(&self) -> io::Result<()> {
        fs::create_dir_all(&self.data_dir)?;
        fs::set_permissions(&self.data_dir, fs::Permissions::from_mode(DATA_DIR_MODE))
    }
}

// FUNCTIONS:

fn read_path_variable(name: &str) -> Option<PathBuf> {
    env::var_os(name)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
}

fn default_data_dir() -> Result<PathBuf, PathError> {
    let home = read_path_variable(HOME_VARIABLE).ok_or(PathError::HomeNotFound)?;
    Ok(home.join(APP_SUPPORT_DIR).join(APP_IDENTIFIER))
}
