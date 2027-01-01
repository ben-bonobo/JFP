//! In-app update from GitHub Releases: HTTPS only, this repository only, SHA-256 checked before anything is replaced.
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

pub const PAGE: &str = "https://github.com/ben-bonobo/JFP/releases/latest";
const API: &str = "https://api.github.com/repos/ben-bonobo/JFP/releases/latest";
const DOWNLOADS: &str = "https://github.com/ben-bonobo/JFP/releases/download/";
const ASSET: &str = "JFP.exe";
const MAX_SIZE: u64 = 400 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    pub version: String,
    url: String,
    sha256: String,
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

/// Accept a release only when it has our asset, on our download path, with a checksum.
fn parse(v: &Value) -> Option<Release> {
    let version = v["tag_name"].as_str()?.trim_start_matches('v').to_string();
    parts(&version)?;
    let a = v["assets"].as_array()?.iter().find(|a| a["name"] == ASSET)?;
    let url = a["browser_download_url"].as_str()?.to_string();
    let sha256 = a["digest"].as_str()?.strip_prefix("sha256:")?.to_lowercase();
    let ok = url == format!("{DOWNLOADS}v{version}/{ASSET}") && sha256.len() == 64 && sha256.bytes().all(|b| b.is_ascii_hexdigit());
    ok.then_some(Release { version, url, sha256 })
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

/// The latest release if it is newer than this build.
pub fn check() -> Result<Option<Release>, String> {
    let v: Value = agent()
        .get(API)
        .header("Accept", "application/vnd.github+json")
        .call()
        .and_then(|mut r| r.body_mut().read_json())
        .map_err(|e| e.to_string())?;
    Ok(parse(&v).filter(|r| newer(&r.version, env!("CARGO_PKG_VERSION"))))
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
        json!({"tag_name": tag, "assets": [{"name": "JFP.exe", "browser_download_url": url, "digest": digest}]})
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
