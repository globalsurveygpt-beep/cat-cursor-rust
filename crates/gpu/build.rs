//! Compiles the shaders for Windows. On a Mac, Metal does that when the app starts, and remembers the result.

use std::path::Path;

/// The parts of the source, in order.
const PARTS: [&str; 4] = ["hlsl.h", "cat.shader", "spark.shader", "entry.hlsl"];
const ENTRIES: [&str; 6] = ["cat_vs", "cat_fs", "spark_vs", "spark_fs", "mesh_vs", "mesh_fs"];

fn main() {
    let read = |part: &str| {
        let file = format!("src/shaders/{part}");
        println!("cargo:rerun-if-changed={file}");
        std::fs::read_to_string(&file).expect("the shaders are part of the source")
    };
    let source = PARTS.map(read).concat();
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    if !cfg!(windows) {
        println!("cargo:warning=the shaders are left out: build on Windows to get an app that works");
    }
    let out = std::env::var("OUT_DIR").expect("cargo sets this");
    for entry in ENTRIES {
        std::fs::write(Path::new(&out).join(entry), compile(&source, entry)).expect("the folder is there");
    }
}

#[cfg(windows)]
fn compile(source: &str, entry: &str) -> Vec<u8> {
    use std::ffi::CString;
    use windows::Win32::Graphics::Direct3D::Fxc::{D3DCOMPILE_OPTIMIZATION_LEVEL3, D3DCompile};
    use windows::core::PCSTR;

    // Every graphics card since 2007 understands version 4.
    let model = if entry.ends_with("_vs") { c"vs_4_0" } else { c"ps_4_0" };
    let name = CString::new(entry).expect("no zero inside");
    let (mut code, mut errors) = (None, None);
    // SAFETY: the source, the name and the model live until the call returns.
    let done = unsafe {
        let (name, model) = (PCSTR(name.as_ptr().cast()), PCSTR(model.as_ptr().cast()));
        let (text, how) = (source.as_ptr().cast(), D3DCOMPILE_OPTIMIZATION_LEVEL3);
        D3DCompile(text, source.len(), None, None, None, name, model, how, 0, &mut code, Some(&mut errors))
    };
    // SAFETY: a blob is as long as it says.
    let bytes = |b: windows::Win32::Graphics::Direct3D::ID3DBlob| unsafe {
        std::slice::from_raw_parts(b.GetBufferPointer().cast::<u8>(), b.GetBufferSize()).to_vec()
    };
    let errors = errors.map(bytes).unwrap_or_default();
    assert!(done.is_ok(), "{entry}: {}", String::from_utf8_lossy(&errors));
    code.map(bytes).expect("compiled")
}

/// Only Windows has the compiler. From elsewhere, the code can be checked, but not run.
#[cfg(not(windows))]
fn compile(_: &str, _: &str) -> Vec<u8> {
    Vec::new()
}
