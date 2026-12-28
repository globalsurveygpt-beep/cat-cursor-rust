//! There is no app for other systems. This is only here so that the shared parts can be tested there.

use std::path::Path;
use std::process::ExitCode;

use crate::sounds::Wave;

pub fn speak(_: &Wave) {}
pub fn console() {}
pub fn guard(_: &str) -> ExitCode {
    run(true)
}
pub fn settings() -> ExitCode {
    run(true)
}
pub fn self_test(_: &Path) -> ExitCode {
    run(true)
}
pub fn run(_: bool) -> ExitCode {
    eprintln!("Cat Cursor runs on Windows and on a Mac.");
    ExitCode::FAILURE
}
