//! Cat Cursor in Rust. This is only the frame: the cat itself still lives in `windows/` and `Sources/`.

use std::process::ExitCode;

fn main() -> ExitCode {
    match std::env::args().nth(1).as_deref() {
        Some("--version") => {
            println!("Cat Cursor {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        _ => {
            eprintln!("The Rust version has no cat yet. Use the released app for now.");
            ExitCode::FAILURE
        }
    }
}
