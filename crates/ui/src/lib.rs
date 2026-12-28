//! Everything that people click on: the settings, and the menu of the Mac. It only needs somebody who gives it the
//! mouse and keyboard, and who paints the triangles that come out.

pub mod fonts;
pub mod forms;
pub mod kit;
pub mod menu;
pub mod model;
pub mod paper;
pub mod pics;
pub mod skin;
pub mod stage;
pub mod studio;
pub mod talk;

pub use egui;

use cat_core::pose::Act;

/// What only the program around the window can do. It is collected while drawing, and done afterwards.
#[derive(Clone, Debug, PartialEq)]
pub enum Ask {
    /// Let people hear this.
    Sound(Act),
    /// Open a picture file for the character.
    Picture,
    /// Open the system's list of emoji. Only Macs have one that an app can open.
    EmojiList,
    AddLanguage,
    CreateLanguage,
    RemoveLanguage,
    /// Ask whether to delete the style with this id.
    Delete(String),
    /// Start together with the computer, or not.
    AtLogin(bool),
}

/// The kinds of picture files that a character can be made of.
pub const PICTURES: &[&str] = if cfg!(windows) {
    &["png", "jpg", "jpeg", "gif", "bmp", "tif", "tiff"]
} else {
    &["png", "jpg", "jpeg", "gif", "webp", "heic", "tif", "tiff"]
};
