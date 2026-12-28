//! Writes the app's icons, after the first character has changed: `cargo run -p cat-art --example icons`

use cat_art::still;
use cat_core::{lang::Platform, library::Look, style::builtins};

fn main() {
    let cat = &builtins()[0];
    std::fs::write("packaging/icon.ico", still::ico(cat, Look::Yarn)).expect("writing");
    // `packaging/mac.sh` makes the other sizes out of this one.
    still::app_icon(cat, 1024, Look::Yarn, Platform::Mac).save_png("packaging/icon.png").expect("writing");
}
