pub mod analyzer;
pub mod cargo;
pub mod cli;
pub mod model;
pub mod recommendations;
pub mod report;

use anyhow::Result;

/// Run the command-line application and return its process exit code.
///
/// # Errors
///
/// Returns an actionable error for invalid arguments, Cargo failures, or
/// unreadable reports.
pub fn run() -> Result<u8> {
    cli::run()
}
