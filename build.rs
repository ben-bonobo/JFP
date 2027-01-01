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
    update_key();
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

/// The public release keys, from `scripts/update-key.pub.pem` (the only place they are written down).
/// Usually one; two while the key is being replaced. Written to `OUT_DIR/update_keys.rs`.
fn update_key() {
    println!("cargo:rerun-if-changed=scripts/update-key.pub.pem");
    let pem = fs::read_to_string("scripts/update-key.pub.pem").expect("scripts/update-key.pub.pem");
    // An Ed25519 public key in DER: 12 bytes that say so, then the 32-byte key.
    const ED25519: [u8; 12] = [0x30, 0x2a, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x70, 0x03, 0x21, 0x00];
    let mut keys = Vec::new();
    for block in pem.split("-----BEGIN PUBLIC KEY-----").skip(1) {
        let body = block.split("-----END PUBLIC KEY-----").next().unwrap_or("");
        let der = base64(body);
        assert!(der.len() == 44 && der[..12] == ED25519, "scripts/update-key.pub.pem holds something that is not an Ed25519 public key");
        keys.push(format!("{:?}", &der[12..]));
    }
    assert!(!keys.is_empty(), "scripts/update-key.pub.pem holds no key");
    let out = Path::new(&env::var("OUT_DIR").unwrap()).join("update_keys.rs");
    fs::write(out, format!("const SIGNING_KEYS: &[[u8; 32]] = &[{}];\n", keys.join(", "))).expect("write update_keys.rs");
}
fn base64(text: &str) -> Vec<u8> {
    let abc = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let (mut bits, mut acc, mut out) = (0, 0u32, Vec::new());
    for c in text.bytes().filter(|c| !c.is_ascii_whitespace() && *c != b'=') {
        acc = (acc << 6 | abc.iter().position(|a| *a == c).expect("base64") as u32) & 0xFFFF;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    out
}
