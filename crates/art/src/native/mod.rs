//! Fonts, emoji and picture files come from the system. Every system offers the same three functions:
//!
//! * `outline`: the outline of a short text in a hand-written font, y down, `text::SIZE` large
//! * `emoji`: an emoji in colour, in the middle of a square
//! * `picture`: a picture file, or `None` if it can't be opened

#[cfg(target_os = "macos")]
mod mac;
#[cfg(not(any(windows, target_os = "macos")))]
mod other;
#[cfg(windows)]
mod windows;

#[cfg(target_os = "macos")]
pub(crate) use mac::{emoji, outline, picture};
#[cfg(not(any(windows, target_os = "macos")))]
pub(crate) use other::{emoji, outline, picture};
#[cfg(windows)]
pub(crate) use windows::{emoji, outline, picture};
