//! Writes down how the tests on a real computer went.

use std::fmt::Display;
use std::path::Path;
use std::process::ExitCode;

pub struct Log {
    text: String,
    ok: bool,
}

impl Log {
    pub const fn new() -> Self {
        Self { text: String::new(), ok: true }
    }
    pub fn check(&mut self, what: &str, ok: bool, more: impl Display) {
        self.line(if ok { "ok  " } else { "FAIL" }, what, &more);
        self.ok &= ok;
    }
    /// Something to know that can't be wrong.
    pub fn say(&mut self, what: &str, more: impl Display) {
        self.line("    ", what, &more);
    }
    fn line(&mut self, how: &str, what: &str, more: &dyn Display) {
        let line = format!("{how} {what} {more}\n");
        print!("{line}");
        self.text += &line;
    }
    /// Leaves everything in the folder with the pictures.
    pub fn end(self, folder: &Path) -> ExitCode {
        _ = std::fs::write(folder.join("screen.txt"), &self.text);
        if self.ok { ExitCode::SUCCESS } else { ExitCode::FAILURE }
    }
}
