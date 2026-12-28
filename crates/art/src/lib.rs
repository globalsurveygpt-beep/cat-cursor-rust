//! Everything that is drawn without the graphics card: the extras around the cat, stills, icons, and the small
//! drawings of the settings. Only `native` asks the system for something: fonts, emoji and picture files.

pub mod bits;
pub mod canvas;
pub mod cat;
pub mod effects;
mod native;
pub mod sheets;
pub mod spark;
pub mod sticker;
pub mod still;
pub mod symbols;
pub mod text;
pub mod toys;

pub use tiny_skia::{Pixmap, PixmapMut, PixmapRef, PremultipliedColorU8};
