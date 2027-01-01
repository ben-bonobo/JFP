//! Where JFP keeps its files, and the folders it offers on the home screen.
use std::path::{Path, PathBuf};

/// `JFP-data` next to the exe makes JFP fully portable; otherwise the per-user data folder.
pub fn data() -> PathBuf {
    if let Some(d) = std::env::current_exe().ok().and_then(|e| Some(e.parent()?.join("JFP-data"))) {
        if d.is_dir() {
            return d;
        }
    }
    #[cfg(windows)]
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    #[cfg(not(windows))]
    let base = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).or_else(|| Some(home()?.join(".local/share")));
    base.unwrap_or_else(std::env::temp_dir).join("JFP")
}

pub fn home() -> Option<PathBuf> {
    std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from)
}

/// (label, path) for every media folder that exists.
pub fn folders() -> Vec<(String, PathBuf)> {
    let mut out: Vec<(String, PathBuf)> = Vec::new();
    for name in ["Videos", "Music", "Pictures", "Downloads"] {
        if let Some(p) = known_folder(name).filter(|p| p.is_dir()) {
            out.push((name.into(), p));
        }
    }
    out
}
/// (label, path) for every drive.
pub fn drives() -> Vec<(String, PathBuf)> {
    let mut out: Vec<(String, PathBuf)> = Vec::new();
    #[cfg(windows)]
    {
        // SAFETY: no arguments; returns a bit mask of drive letters.
        let mask = unsafe { windows_sys::Win32::Storage::FileSystem::GetLogicalDrives() };
        for i in 0..26u8 {
            if mask & (1 << i) != 0 {
                let p = PathBuf::from(format!("{}:\\", (b'A' + i) as char));
                out.push((crate::lang::trf("Drive {}", &[&((b'A' + i) as char)]), p));
            }
        }
    }
    #[cfg(not(windows))]
    for base in ["/media", "/run/media"] {
        for e in std::fs::read_dir(base).into_iter().flatten().flatten() {
            out.push((e.file_name().to_string_lossy().into_owned(), e.path()));
        }
    }
    out
}

#[cfg(windows)]
fn known_folder(name: &str) -> Option<PathBuf> {
    // Users move these folders (OneDrive, a second disk), so ask the registry first.
    let key = match name {
        "Videos" => "My Video",
        "Music" => "My Music",
        "Pictures" => "My Pictures",
        _ => "{374DE290-123F-4565-9164-39C4925E467B}",
    };
    let reg = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
        .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Explorer\Shell Folders")
        .and_then(|k| k.get_value::<String, _>(key));
    reg.ok().map(PathBuf::from).or_else(|| Some(home()?.join(name)))
}
#[cfg(not(windows))]
fn known_folder(name: &str) -> Option<PathBuf> {
    Some(home()?.join(name))
}

/// Last path component, or the whole path for a drive root.
pub fn label(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| p.display().to_string())
}
