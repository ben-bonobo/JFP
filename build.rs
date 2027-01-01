//! Packs the playback engine into JFP.exe (Windows) and adds the icon and manifest.
//!
//! `scripts/fetch-engine.ps1` (or `.sh`) downloads `engine/libmpv-2.dll`. Without it the build still succeeds;
//! JFP then looks for `libmpv-2.dll` next to the exe.
use sha2::{Digest, Sha256};
use std::{env, fs, path::Path};

fn main() {
    println!("cargo:rerun-if-changed=engine/libmpv-2.dll");
    println!("cargo:rerun-if-changed=assets/jfp.ico");
    println!("cargo:rerun-if-changed=assets/jfp.manifest");
    println!("cargo:rustc-check-cfg=cfg(embedded_engine)");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    if let Ok(dll) = fs::read("engine/libmpv-2.dll") {
        let level = if env::var("PROFILE").as_deref() == Ok("release") { 19 } else { 1 };
        let out = Path::new(&env::var("OUT_DIR").unwrap()).join("engine.zst");
        fs::write(&out, zstd::encode_all(&dll[..], level).expect("compress engine")).expect("write engine");
        let sha: String = Sha256::digest(&dll).iter().map(|b| format!("{b:02x}")).collect();
        println!("cargo:rustc-cfg=embedded_engine");
        println!("cargo:rustc-env=JFP_ENGINE_SHA256={sha}");
        println!("cargo:rustc-env=JFP_ENGINE_ZST={}", out.display());
    }
    let mut res = winresource::WindowsResource::new();
    // mpv's window code looks the icon up by this name in the host executable.
    res.set_icon_with_id("assets/jfp.ico", "IDI_ICON1");
    res.set("ProductName", "JFP");
    res.set("FileDescription", "JFP - Just F* Play");
    res.set("OriginalFilename", "JFP.exe");
    res.set("LegalCopyright", "GPL-3.0-or-later, github.com/ben-bonobo/JFP");
    res.set_manifest(include_str!("assets/jfp.manifest"));
    res.compile().expect("compile Windows resources");
}
