mod commands;
mod requests;
mod startup;
mod tray;
mod window;

use std::process::ExitCode;

// FUNCTIONS:

fn main() -> ExitCode {
    match startup::run_app() {
        Ok(exit_code) => exit_code,
        Err(error) => {
            startup::report_startup_failure(&error);
            ExitCode::FAILURE
        }
    }
}
