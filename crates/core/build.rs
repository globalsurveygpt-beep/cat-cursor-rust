//! Puts every file of `Languages/` into the app, so that a new language is only one more file.

use std::fmt::Write as _;
use std::path::Path;
use std::{env, fs};

fn main() {
    let folder = Path::new(&env::var_os("CARGO_MANIFEST_DIR").unwrap()).join("../../Languages");
    println!("cargo:rerun-if-changed={}", folder.display());
    let files = fs::read_dir(&folder).unwrap().map(|f| f.unwrap().path());
    let mut files: Vec<_> = files.filter(|f| f.extension().is_some_and(|e| e == "json")).collect();
    files.sort();
    let mut list = String::from("&[");
    for f in files.iter().filter(|f| f.file_stem().is_some_and(|n| n != "en")) {
        println!("cargo:rerun-if-changed={}", f.display());
        write!(list, "({:?}, include_str!({f:?})), ", f.file_stem().unwrap()).unwrap();
    }
    fs::write(Path::new(&env::var_os("OUT_DIR").unwrap()).join("languages.rs"), list + "]").unwrap();
}
