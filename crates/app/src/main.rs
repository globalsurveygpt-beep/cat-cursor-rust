//! Cat Cursor: your mouse pointer, replaced by a little cat.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![cfg_attr(not(any(windows, target_os = "macos")), allow(dead_code, reason = "there is no app for other systems"))]

use std::process::ExitCode;

#[cfg(any(windows, target_os = "macos"))]
mod cat;
#[cfg(any(windows, target_os = "macos"))]
mod checks;
mod link;
#[cfg(target_os = "macos")]
mod mac;
#[cfg(not(any(windows, target_os = "macos")))]
mod none;
#[cfg(any(windows, target_os = "macos"))]
mod painter;
mod sounds;
#[cfg(any(windows, target_os = "macos"))]
mod window;
#[cfg(windows)]
mod windows;

use cat_ui::model;

#[cfg(target_os = "macos")]
use mac as system;
#[cfg(not(any(windows, target_os = "macos")))]
use none as system;
#[cfg(windows)]
use windows as system;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let after = |i: usize| args.get(i).map_or("", String::as_str);
    match after(0) {
        "--version" => {
            system::console();
            println!("Cat Cursor {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        "--settings" => system::settings(),
        "--guard" => system::guard(after(1)),
        "--self-test" => system::self_test(after(1).as_ref()),
        _ => system::run(args.iter().any(|a| a == "--background")),
    }
}
