//! Finds libmpv, or unpacks the copy that ships inside JFP.exe.
use std::path::PathBuf;

#[cfg(windows)]
pub fn locate() -> Result<PathBuf, String> {
    #[cfg(embedded_engine)]
    return unpack();
    #[cfg(not(embedded_engine))]
    {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let dll = exe.with_file_name("libmpv-2.dll");
        if dll.exists() {
            Ok(dll)
        } else {
            Err("libmpv-2.dll is missing. Put it next to JFP.exe.".into())
        }
    }
}

/// Unpack once per engine version, check the SHA-256, then move into place atomically.
#[cfg(all(windows, embedded_engine))]
fn unpack() -> Result<PathBuf, String> {
    use sha2::{Digest, Sha256};
    use std::{
        fs,
        io::{Read, Write},
    };
    const ZST: &[u8] = include_bytes!(env!("JFP_ENGINE_ZST"));
    const SHA: &str = env!("JFP_ENGINE_SHA256");
    let root = crate::paths::data().join("engine");
    let dir = root.join(&SHA[..16]);
    let dll = dir.join("libmpv-2.dll");
    if dll.exists() && file_sha(&dll).as_deref() == Ok(SHA) {
        return Ok(dll);
    }
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let tmp = dir.join(format!("{}.tmp", std::process::id()));
    let mut src = ruzstd::decoding::StreamingDecoder::new(ZST).map_err(|e| e.to_string())?;
    let mut out = fs::File::create(&tmp).map_err(|e| e.to_string())?;
    let (mut hash, mut buf) = (Sha256::new(), vec![0u8; 1 << 20]);
    loop {
        let n = src.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        hash.update(&buf[..n]);
        out.write_all(&buf[..n]).map_err(|e| e.to_string())?;
    }
    out.sync_all().ok();
    drop(out);
    if crate::update::hex(&hash.finalize()) != SHA {
        fs::remove_file(&tmp).ok();
        return Err("the built-in playback engine is damaged. Download JFP again.".into());
    }
    if let Err(e) = fs::rename(&tmp, &dll) {
        fs::remove_file(&tmp).ok();
        // Another JFP may hold the same verified file open.
        if file_sha(&dll).as_deref() != Ok(SHA) {
            return Err(e.to_string());
        }
    }
    // Drop engines left by older versions; files still in use simply stay.
    for old in fs::read_dir(&root).into_iter().flatten().flatten() {
        if old.path() != dir {
            fs::remove_dir_all(old.path()).ok();
        }
    }
    Ok(dll)
}
#[cfg(all(windows, embedded_engine))]
fn file_sha(p: &std::path::Path) -> Result<String, String> {
    use sha2::{Digest, Sha256};
    let mut f = std::fs::File::open(p).map_err(|e| e.to_string())?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        match std::io::Read::read(&mut f, &mut buf).map_err(|e| e.to_string())? {
            0 => break,
            n => h.update(&buf[..n]),
        }
    }
    Ok(crate::update::hex(&h.finalize()))
}

#[cfg(not(windows))]
pub fn locate() -> Result<PathBuf, String> {
    Ok(std::env::var_os("JFP_LIBMPV").map(PathBuf::from).unwrap_or_else(|| "libmpv.so.2".into()))
}
