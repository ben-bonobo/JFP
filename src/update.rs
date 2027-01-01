//! In-app update from GitHub Releases: HTTPS only, this repository only, signed by JFP's own key,
//! and SHA-256 checked before anything is replaced.
use ed25519_dalek::{Signature, VerifyingKey};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

pub const PAGE: &str = "https://github.com/ben-bonobo/JFP/releases/latest";
const API: &str = "https://api.github.com/repos/ben-bonobo/JFP/releases/latest";
const DOWNLOADS: &str = "https://github.com/ben-bonobo/JFP/releases/download/";
const ASSET: &str = "JFP.exe";
const SIG: &str = "JFP.exe.sig";
/// The public half of the key that signs every release (`scripts/update-key.pub.pem`).
/// The private half exists only as the repository's `JFP_UPDATE_KEY` Actions secret.
const SIGNING_KEY: [u8; 32] = [
    0x61, 0xe2, 0x96, 0xc0, 0xcf, 0xb5, 0x13, 0x1d, 0xd8, 0x4c, 0x15, 0x60, 0x67, 0xc8, 0x54, 0xf4, 0x56, 0x84, 0x00, 0xa2, 0x61, 0x8d,
    0x5d, 0xe2, 0x83, 0x6f, 0xbf, 0xb1, 0xb3, 0xa4, 0x37, 0x56,
];
const MAX_SIZE: u64 = 400 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    pub version: String,
    url: String,
    sha256: String,
    sig_url: String,
}

pub fn hex(b: &[u8]) -> String {
    b.iter().map(|b| format!("{b:02x}")).collect()
}
fn parts(v: &str) -> Option<[u64; 3]> {
    let mut it = v.trim_start_matches('v').split('.').map(|p| p.parse().ok());
    let out = [it.next()??, it.next()??, it.next()??];
    it.next().is_none().then_some(out)
}
pub fn newer(candidate: &str, current: &str) -> bool {
    matches!((parts(candidate), parts(current)), (Some(a), Some(b)) if a > b)
}

/// Accept a release only when it has our asset and its signature, on our download path, with a checksum.
fn parse(v: &Value) -> Option<Release> {
    let version = v["tag_name"].as_str()?.trim_start_matches('v').to_string();
    parts(&version)?;
    let assets = v["assets"].as_array()?;
    let url_of = |name: &str| assets.iter().find(|a| a["name"] == name)?["browser_download_url"].as_str().map(String::from);
    let a = assets.iter().find(|a| a["name"] == ASSET)?;
    let (url, sig_url) = (url_of(ASSET)?, url_of(SIG)?);
    let sha256 = a["digest"].as_str()?.strip_prefix("sha256:")?.to_lowercase();
    let ok = url == format!("{DOWNLOADS}v{version}/{ASSET}")
        && sig_url == format!("{DOWNLOADS}v{version}/{SIG}")
        && sha256.len() == 64
        && sha256.bytes().all(|b| b.is_ascii_hexdigit());
    ok.then_some(Release { version, url, sha256, sig_url })
}

/// What the release key signs: the file, its version and its SHA-256. A signed old file can't pass as a newer version.
fn signed_text(version: &str, sha256: &str) -> String {
    format!("{ASSET} {version} {sha256}\n")
}
/// True when `sig` (hex, as in `JFP.exe.sig`) is `key`'s signature of this version and checksum.
fn verify(key: &[u8; 32], version: &str, sha256: &str, sig: &str) -> bool {
    let sig = sig.trim();
    let bytes: Option<Vec<u8>> =
        (sig.len() == 128).then(|| (0..64).map(|i| u8::from_str_radix(sig.get(i * 2..i * 2 + 2)?, 16).ok()).collect()).flatten();
    let (Some(bytes), Ok(key)) = (bytes, VerifyingKey::from_bytes(key)) else { return false };
    let Ok(sig) = Signature::from_slice(&bytes) else { return false };
    key.verify_strict(signed_text(version, sha256).as_bytes(), &sig).is_ok()
}

/// For a stream's own server, which may be plain http on the home network.
pub fn stream_agent() -> ureq::Agent {
    client(false)
}
/// For everything JFP asks by itself: HTTPS only.
pub fn agent() -> ureq::Agent {
    client(!(cfg!(debug_assertions) && ["JFP_TEST_SUBS_API", "JFP_TEST_INFO"].iter().any(|k| std::env::var_os(k).is_some())))
}
fn client(https_only: bool) -> ureq::Agent {
    ureq::Agent::config_builder()
        .https_only(https_only)
        .timeout_connect(Some(Duration::from_secs(10)))
        .timeout_recv_response(Some(Duration::from_secs(20)))
        // The address is how services can reach whoever runs this, as Wikimedia asks.
        .user_agent(concat!("JFP/", env!("CARGO_PKG_VERSION"), " (https://github.com/ben-bonobo/JFP)"))
        .build()
        .into()
}

/// The latest release if it is newer than this build and signed by JFP's key.
pub fn check() -> Result<Option<Release>, String> {
    let v: Value = agent()
        .get(API)
        .header("Accept", "application/vnd.github+json")
        .call()
        .and_then(|mut r| r.body_mut().read_json())
        .map_err(|e| e.to_string())?;
    let Some(r) = parse(&v).filter(|r| newer(&r.version, env!("CARGO_PKG_VERSION"))) else { return Ok(None) };
    let sig = agent()
        .get(&r.sig_url)
        .call()
        .and_then(|mut resp| resp.body_mut().with_config().limit(1024).read_to_string())
        .map_err(|e| e.to_string())?;
    if !verify(&SIGNING_KEY, &r.version, &r.sha256, &sig) {
        return Err(format!("version {} is not signed by JFP's release key, so it was not installed", r.version));
    }
    Ok(Some(r))
}

/// Download next to the running exe, verify, swap. The old exe stays as JFP.old.exe until the next start.
pub fn apply(r: &Release, progress: impl Fn(u8)) -> Result<PathBuf, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let new = exe.with_extension("new");
    let result = download(r, &new, progress).and_then(|_| swap(&exe, &new));
    if result.is_err() {
        std::fs::remove_file(&new).ok();
    }
    result.map(|_| exe)
}
fn download(r: &Release, to: &Path, progress: impl Fn(u8)) -> Result<(), String> {
    let mut f = std::fs::File::create(to).map_err(|_| "JFP can't write to its own folder. Move JFP.exe and try again.".to_string())?;
    let mut resp = agent().get(&r.url).call().map_err(|e| e.to_string())?;
    let total = resp.body().content_length().unwrap_or(0);
    if total > MAX_SIZE {
        return Err("the download is larger than expected".into());
    }
    let mut body = resp.body_mut().with_config().limit(MAX_SIZE).reader();
    let (mut hash, mut buf, mut got) = (Sha256::new(), vec![0u8; 1 << 18], 0u64);
    loop {
        let n = body.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        hash.update(&buf[..n]);
        f.write_all(&buf[..n]).map_err(|e| e.to_string())?;
        got += n as u64;
        progress((got * 100).checked_div(total).unwrap_or(0).min(100) as u8);
    }
    f.sync_all().map_err(|e| e.to_string())?;
    if hex(&hash.finalize()) != r.sha256 {
        return Err("the download did not match its checksum and was thrown away".into());
    }
    Ok(())
}
fn swap(exe: &Path, new: &Path) -> Result<(), String> {
    let old = exe.with_extension("old.exe");
    std::fs::remove_file(&old).ok();
    std::fs::rename(exe, &old).map_err(|e| e.to_string())?;
    if let Err(e) = std::fs::rename(new, exe) {
        // Put the working version back.
        std::fs::rename(&old, exe).ok();
        return Err(e.to_string());
    }
    Ok(())
}
/// Remove what the previous update left behind. True when there was one.
pub fn tidy() -> bool {
    std::env::current_exe().is_ok_and(|exe| std::fs::remove_file(exe.with_extension("old.exe")).is_ok())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn rel(tag: &str, url: &str, digest: &str) -> Value {
        let sig = format!("{DOWNLOADS}{tag}/JFP.exe.sig");
        json!({"tag_name": tag, "assets": [
            {"name": "JFP.exe", "browser_download_url": url, "digest": digest},
            {"name": "JFP.exe.sig", "browser_download_url": sig},
        ]})
    }
    #[test]
    fn versions() {
        assert!(newer("v0.10.0", "0.9.9"));
        assert!(!newer("0.1.0", "0.1.0"));
        assert!(!newer("0.0.9", "0.1.0"));
        assert!(!newer("1.0.0-beta", "0.1.0"), "pre-releases are not offered");
    }
    #[test]
    fn only_our_signed_off_asset_is_accepted() {
        let sha = format!("sha256:{}", "a".repeat(64));
        let good = format!("{DOWNLOADS}v1.2.3/JFP.exe");
        assert_eq!(parse(&rel("v1.2.3", &good, &sha)).unwrap().version, "1.2.3");
        assert!(parse(&rel("v1.2.3", "https://evil.example/JFP.exe", &sha)).is_none());
        assert!(parse(&rel("v1.2.3", &format!("{DOWNLOADS}v1.2.3/../../x/JFP.exe"), &sha)).is_none());
        assert!(parse(&rel("v1.2.3", &good, "")).is_none(), "no checksum, no update");
        assert!(parse(&rel("v1.2.3", &good, "sha256:zz")).is_none());
        assert!(parse(&json!({"message": "Not Found"})).is_none());
        let mut unsigned = rel("v1.2.3", &good, &sha);
        unsigned["assets"].as_array_mut().unwrap().pop();
        assert!(parse(&unsigned).is_none(), "no signature, no update");
        let mut elsewhere = rel("v1.2.3", &good, &sha);
        elsewhere["assets"][1]["browser_download_url"] = json!("https://evil.example/JFP.exe.sig");
        assert!(parse(&elsewhere).is_none());
    }
    #[test]
    fn only_a_signature_by_our_key_for_this_version_and_file_passes() {
        use ed25519_dalek::{Signer, SigningKey};
        let key = SigningKey::from_bytes(&[7; 32]);
        let public = key.verifying_key().to_bytes();
        let sha = "ab".repeat(32);
        let sign = |text: &str| hex(&key.sign(text.as_bytes()).to_bytes());
        let good = sign(&signed_text("1.2.3", &sha));
        assert!(verify(&public, "1.2.3", &sha, &good));
        assert!(verify(&public, "1.2.3", &sha, &format!("{good}\n")), "a trailing newline is fine");
        assert!(!verify(&public, "9.9.9", &sha, &good), "an old signed file can't pass as a newer version");
        assert!(!verify(&public, "1.2.3", &"cd".repeat(32), &good), "another file");
        assert!(!verify(&SIGNING_KEY, "1.2.3", &sha, &good), "another key");
        assert!(!verify(&public, "1.2.3", &sha, "zz"));
        assert!(!verify(&public, "1.2.3", &sha, &"é".repeat(64)));
    }
    #[test]
    fn the_built_in_key_is_the_published_one() {
        // scripts/update-key.pub.pem is what CI checks each signature against before publishing.
        let pem = include_str!("../scripts/update-key.pub.pem");
        let b64: String = pem.lines().filter(|l| !l.starts_with("-----")).collect();
        let abc = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let (mut bits, mut acc, mut der) = (0, 0u32, Vec::new());
        for c in b64.bytes().filter(|c| *c != b'=') {
            acc = acc << 6 | abc.iter().position(|a| *a == c).unwrap() as u32;
            bits += 6;
            if bits >= 8 {
                bits -= 8;
                der.push((acc >> bits) as u8);
            }
        }
        assert_eq!(der[der.len() - 32..], SIGNING_KEY);
        assert!(VerifyingKey::from_bytes(&SIGNING_KEY).is_ok());
    }
    #[test]
    fn swap_keeps_a_way_back() {
        let d = std::env::temp_dir().join(format!("jfp-swap-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let (exe, new) = (d.join("JFP.exe"), d.join("JFP.new"));
        std::fs::write(&exe, "1").unwrap();
        assert!(swap(&exe, &new).is_err());
        assert_eq!(std::fs::read_to_string(&exe).unwrap(), "1", "a failed swap leaves the old version working");
        std::fs::write(&new, "2").unwrap();
        swap(&exe, &new).unwrap();
        assert_eq!(std::fs::read_to_string(&exe).unwrap(), "2");
        std::fs::remove_dir_all(d).unwrap();
    }
}
