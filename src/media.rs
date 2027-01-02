//! What JFP can play, how it is ordered, and what plays next to it.
use std::cmp::Ordering;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Video,
    Audio,
    Image,
}

const VIDEO: &[&str] = &[
    "mkv", "mp4", "m4v", "avi", "mov", "webm", "wmv", "flv", "mpg", "mpeg", "m2v", "ts", "m2ts", "mts", "vob", "ogv", "3gp", "3g2", "asf",
    "rm", "rmvb", "divx", "f4v", "mxf", "y4m", "iso", "hevc", "h264", "h265", "av1", "ivf", "dv",
];
const AUDIO: &[&str] = &[
    "mp3", "flac", "m4a", "m4b", "aac", "ogg", "oga", "opus", "wav", "wma", "ape", "wv", "aiff", "aif", "alac", "ac3", "eac3", "dts",
    "dtshd", "mka", "mpc", "tta", "dsf", "dff", "amr", "au", "thd", "tak", "spx",
];
const IMAGE: &[&str] = &[
    "jpg", "jpeg", "png", "webp", "gif", "bmp", "tif", "tiff", "avif", "heic", "heif", "jxl", "jfif", "tga", "qoi", "apng", "jp2", "exr",
    "hdr",
];

#[cfg_attr(not(windows), allow(dead_code))]
pub fn all_exts() -> impl Iterator<Item = &'static str> {
    VIDEO.iter().chain(AUDIO).chain(IMAGE).copied()
}
/// Extensions that mean something else to other programs (TypeScript, disc images, map data).
/// JFP opens them, and is offered for them, but never makes itself their default.
#[cfg_attr(not(windows), allow(dead_code))]
pub const SHARED_EXTS: &[&str] = &["ts", "mts", "iso", "hdr", "exr", "dv", "au"];

fn ext(p: &Path) -> String {
    p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default()
}
pub fn kind(p: &Path) -> Option<Kind> {
    let e = ext(p);
    let has = |l: &[&str]| l.contains(&e.as_str());
    if has(VIDEO) {
        Some(Kind::Video)
    } else if has(AUDIO) {
        Some(Kind::Audio)
    } else if has(IMAGE) {
        Some(Kind::Image)
    } else {
        None
    }
}
/// A stream address JFP accepts. Everything else has to be a file or folder.
pub fn is_url(s: &str) -> bool {
    let s = s.trim().to_ascii_lowercase();
    ["http://", "https://", "rtsp://", "rtsps://", "rtmp://", "rtmps://", "srt://"].iter().any(|p| s.starts_with(p) && s.len() > p.len())
}

/// "Episode 2" before "Episode 10", ignoring case.
pub fn natural(a: &str, b: &str) -> Ordering {
    let (a, b): (Vec<char>, Vec<char>) = (a.to_lowercase().chars().collect(), b.to_lowercase().chars().collect());
    let (mut i, mut j) = (0, 0);
    while i < a.len() && j < b.len() {
        if a[i].is_ascii_digit() && b[j].is_ascii_digit() {
            let run = |s: &[char], mut k: usize| {
                let start = k;
                while k < s.len() && s[k].is_ascii_digit() {
                    k += 1;
                }
                let digits: String = s[start..k].iter().collect();
                (k, digits.trim_start_matches('0').to_string())
            };
            let ((ni, da), (nj, db)) = (run(&a, i), run(&b, j));
            let o = da.len().cmp(&db.len()).then_with(|| da.cmp(&db));
            if o != Ordering::Equal {
                return o;
            }
            (i, j) = (ni, nj);
        } else {
            let o = a[i].cmp(&b[j]);
            if o != Ordering::Equal {
                return o;
            }
            i += 1;
            j += 1;
        }
    }
    (a.len() - i).cmp(&(b.len() - j))
}
pub fn by_name(a: &Path, b: &Path) -> Ordering {
    natural(&crate::paths::label(a), &crate::paths::label(b)).then_with(|| a.cmp(b))
}

fn hidden(e: &std::fs::DirEntry) -> bool {
    let name = e.file_name();
    let name = name.to_string_lossy();
    name.starts_with('.') || name.starts_with('$') || name == "System Volume Information" || hidden_flag(e)
}
#[cfg(windows)]
fn hidden_flag(e: &std::fs::DirEntry) -> bool {
    use std::os::windows::fs::MetadataExt;
    const HIDDEN_OR_SYSTEM: u32 = 0x2 | 0x4;
    e.metadata().is_ok_and(|m| m.file_attributes() & HIDDEN_OR_SYSTEM != 0)
}
#[cfg(not(windows))]
fn hidden_flag(_: &std::fs::DirEntry) -> bool {
    false
}

#[derive(Default, Debug)]
pub struct Listing {
    pub dirs: Vec<PathBuf>,
    pub files: Vec<PathBuf>,
}
pub fn list(dir: &Path) -> std::io::Result<Listing> {
    let mut l = Listing::default();
    for e in std::fs::read_dir(dir)?.flatten().filter(|e| !hidden(e)) {
        let p = e.path();
        // `is_dir` follows links, which is what people expect from shortcuts to other disks.
        if p.is_dir() {
            l.dirs.push(p);
        } else if kind(&p).is_some() {
            l.files.push(p);
        }
    }
    l.dirs.sort_by(|a, b| by_name(a, b));
    l.files.sort_by(|a, b| by_name(a, b));
    Ok(l)
}

/// Only a matching basename, optionally followed by a language tag, can supply an extra soundtrack.
pub fn audio_files(video: &Path) -> Vec<(PathBuf, &'static str)> {
    let Some(dir) = video.parent() else { return vec![] };
    let Some(name) = video.file_stem().and_then(|s| s.to_str()) else { return vec![] };
    let name = name.to_lowercase();
    let mut out = Vec::new();
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = entry.path();
        if kind(&p) != Some(Kind::Audio) || !entry.file_type().is_ok_and(|t| t.is_file()) {
            continue;
        }
        let Some(stem) = p.file_stem().and_then(|s| s.to_str()) else { continue };
        let stem = stem.to_lowercase();
        if stem == name {
            out.push((p, ""));
        } else if let Some(tag) = stem.strip_prefix(&name).and_then(|s| s.strip_prefix('.')) {
            if let Some(code) = crate::subs::lang_code(tag) {
                out.push((p, code));
            }
        }
    }
    out.sort_by(|a, b| by_name(&a.0, &b.0));
    out
}

/// Opening an episode plays its show, in order and across seasons. Anything else plays its folder:
/// same kind of media, natural order, starting at that file.
pub fn around(file: &Path) -> (Vec<PathBuf>, usize) {
    let k = kind(file);
    if let Some(q) = (k == Some(Kind::Video)).then(|| crate::episodes::queue(file)).flatten() {
        return q;
    }
    let mut files = file
        .parent()
        .and_then(|d| list(d).ok())
        .map(|l| l.files.into_iter().filter(|p| kind(p) == k).collect::<Vec<_>>())
        .unwrap_or_default();
    match files.iter().position(|p| p == file || p.file_name() == file.file_name()) {
        Some(i) => (files, i),
        None => {
            files = vec![file.to_path_buf()];
            (files, 0)
        }
    }
}

/// Everything playable under a folder. Cover art next to music is left out.
pub fn walk(dir: &Path) -> Vec<PathBuf> {
    const MAX_FILES: usize = 20_000;
    fn go(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
        let Ok(l) = list(dir) else { return };
        let has_av = l.files.iter().any(|f| kind(f) != Some(Kind::Image));
        out.extend(l.files.into_iter().filter(|f| !(has_av && kind(f) == Some(Kind::Image))));
        if depth > 0 {
            for d in l.dirs {
                if out.len() >= MAX_FILES {
                    break;
                }
                go(&d, depth - 1, out);
            }
        }
    }
    let mut out = Vec::new();
    go(dir, 6, &mut out);
    out.truncate(MAX_FILES);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn natural_order() {
        let mut v = vec!["ep10.mkv", "Ep2.mkv", "ep01.mkv", "ep1b.mkv"];
        v.sort_by(|a, b| natural(a, b));
        assert_eq!(v, ["ep01.mkv", "ep1b.mkv", "Ep2.mkv", "ep10.mkv"]);
        assert_eq!(natural("פרק 9", "פרק 10"), Ordering::Less);
    }
    #[test]
    fn urls_are_allow_listed() {
        assert!(is_url("https://example.com/a.mp4"));
        for bad in ["file:///etc/passwd", "av://lavfi:testsrc", "memory://x", "https://", "C:\\a.mkv", "appending://x"] {
            assert!(!is_url(bad), "{bad}");
        }
    }
    #[test]
    fn opening_a_file_queues_its_own_kind() {
        let d = std::env::temp_dir().join(format!("jfp-media-{}", std::process::id()));
        std::fs::create_dir_all(d.join("sub")).unwrap();
        for f in ["e1.mkv", "e10.mkv", "e2.mkv", "cover.jpg", "notes.txt", "sub/e3.mkv"] {
            std::fs::write(d.join(f), b"").unwrap();
        }
        let (q, i) = around(&d.join("e2.mkv"));
        assert_eq!(q.iter().map(|p| crate::paths::label(p)).collect::<Vec<_>>(), ["e1.mkv", "e2.mkv", "e10.mkv"]);
        assert_eq!(i, 1);
        assert_eq!(walk(&d).len(), 4, "cover is skipped, subfolder is included");
        std::fs::remove_dir_all(d).unwrap();
    }
}
