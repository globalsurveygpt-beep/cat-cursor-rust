//! Writes all sheets of pictures into a folder: `cargo run -p cat-art --example sheets -- /tmp/sheets`

use cat_art::{sheets, still};
use cat_core::{lang::Platform, library::Look, style::builtins};

fn main() {
    let folder = std::env::args().nth(1).expect("the folder to write to");
    let save = |name: &str, p: cat_art::Pixmap| p.save_png(format!("{folder}/{name}.png")).expect("writing");
    let t = std::time::Instant::now();
    save("moves", sheets::moves());
    save("play", sheets::play());
    save("heroes", sheets::heroes());
    save("drawings", sheets::drawings());
    for (name, p) in [("mac", Platform::Mac), ("windows", Platform::Windows)] {
        save(&format!("icon-{name}"), still::app_icon(&builtins()[0], 512, Look::Yarn, p));
    }
    println!("{:?}", t.elapsed());
}
