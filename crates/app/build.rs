//! Gives the Windows app its icon, its name, and the note that it knows about zoomed screens.

fn main() {
    println!("cargo:rerun-if-changed=../../packaging/icon.ico");
    println!("cargo:rerun-if-changed=../../packaging/app.manifest");
    #[cfg(windows)]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        winresource::WindowsResource::new()
            .set_icon("../../packaging/icon.ico")
            .set_manifest_file("../../packaging/app.manifest")
            .set("ProductName", "Cat Cursor")
            .set("FileDescription", "Cat Cursor")
            .compile()
            .expect("the resource compiler comes with Visual Studio's build tools");
    }
}
