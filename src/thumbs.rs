//! Thumbnails: a second, silent player grabs one frame per file. Results are cached on disk as JPEG.
use crate::media::{self, Kind};
use crate::mpv::{Event, Mpv};
use image::{imageops, RgbImage};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::sync::{mpsc::Sender, Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

pub const W: u32 = 800;
pub const H: u32 = 450;

pub enum Done {
    /// Poster frame for a card; None when the file has no picture. Second value: length in seconds.
    Card(PathBuf, Option<RgbImage>, f64),
    /// Frame at a time in the file that is playing.
    Peek(f64, RgbImage),
}

#[derive(Default)]
struct Want {
    cards: Vec<PathBuf>,
    peek: Option<(PathBuf, f64)>,
}
#[derive(Clone, Default)]
pub struct Thumbs(Arc<(Mutex<Want>, Condvar)>);

impl Thumbs {
    pub fn start(cache: PathBuf, tx: Sender<Done>, wake: impl Fn() + Send + Clone + 'static) -> Thumbs {
        let t = Thumbs::default();
        for peek in [false, true] {
            let (me, cache, tx, wake) = (t.clone(), cache.clone(), tx.clone(), wake.clone());
            std::thread::spawn(move || me.work(peek, &cache, &tx, &wake));
        }
        t
    }
    /// Replace the card queue with what is on screen now, so scrolling past never builds a backlog.
    pub fn want(&self, cards: Vec<PathBuf>) {
        self.0 .0.lock().unwrap().cards = cards;
        self.0 .1.notify_all();
    }
    pub fn peek(&self, file: &Path, at: f64) {
        self.0 .0.lock().unwrap().peek = Some((file.to_path_buf(), at));
        self.0 .1.notify_all();
    }
    fn work(&self, peek: bool, cache: &Path, tx: &Sender<Done>, wake: &dyn Fn()) {
        let mut mpv: Option<Mpv> = None;
        let mut open: Option<PathBuf> = None;
        loop {
            let (file, at) = {
                let mut w = self.0 .0.lock().unwrap();
                loop {
                    if peek {
                        if let Some((f, t)) = w.peek.take() {
                            break (f, Some(t));
                        }
                    } else if !w.cards.is_empty() {
                        break (w.cards.remove(0), None);
                    }
                    w = self.0 .1.wait(w).unwrap();
                }
            };
            if mpv.is_none() {
                mpv = grabber().ok();
            }
            let Some(m) = &mpv else { continue };
            if let Some(t) = at {
                if open.as_deref() != Some(&file) {
                    open = load(m, &file, t).then(|| file.clone());
                } else {
                    m.cmd(&["seek", &t.to_string(), "absolute+keyframes"]).ok();
                    wait_for(m, |e| matches!(e, Event::Restart));
                }
                if let (true, Some(img)) = (open.is_some(), grab(m)) {
                    tx.send(Done::Peek(t, fit(img, true))).ok();
                }
            } else {
                let key = cache.join(cache_name(&file));
                let (img, dur) = match read_cache(&key) {
                    Some(hit) => hit,
                    None => {
                        let made = card(m, &file);
                        write_cache(&key, &made);
                        made
                    }
                };
                tx.send(Done::Card(file, img, dur)).ok();
            }
            wake();
        }
    }
}

/// A player with no window, no sound, no network and no side files.
fn grabber() -> Result<Mpv, String> {
    Mpv::new(&[
        ("vo", "null"),
        ("ao", "null"),
        ("aid", "no"),
        ("sid", "no"),
        ("config", "no"),
        ("ytdl", "no"),
        ("load-scripts", "no"),
        ("access-references", "no"),
        ("sub-auto", "no"),
        ("cover-art-auto", "fuzzy"),
        ("audio-file-auto", "no"),
        ("idle", "yes"),
        ("pause", "yes"),
        ("keep-open", "always"),
        ("hwdec", "no"),
        ("hr-seek", "no"),
        ("image-display-duration", "inf"),
        ("vd-lavc-fast", "yes"),
        ("vd-lavc-skiploopfilter", "all"),
        ("demuxer-readahead-secs", "0"),
        ("demuxer-max-bytes", "64MiB"),
        ("vd-lavc-threads", "2"),
        ("osd-level", "0"),
        ("media-controls", "no"),
        ("input-default-bindings", "no"),
    ])
}
fn wait_for(m: &Mpv, ok: impl Fn(&Event) -> bool) -> bool {
    let end = Instant::now() + Duration::from_secs(8);
    while Instant::now() < end {
        match m.wait(0.5) {
            e if ok(&e) => return true,
            Event::EndFile { reason: 4, .. } | Event::Shutdown => return false,
            _ => {}
        }
    }
    false
}
fn load(m: &Mpv, file: &Path, at: f64) -> bool {
    m.cmd(&["stop"]).ok();
    while !matches!(m.wait(0.0), Event::None) {}
    m.set("start", &at.to_string());
    m.cmd(&["loadfile", &file.to_string_lossy(), "replace"]).is_ok() && wait_for(m, |e| matches!(e, Event::Restart))
}
fn grab(m: &Mpv) -> Option<RgbImage> {
    let f = m.frame().ok()?;
    // Reduce while copying: a 4K or 50-megapixel source never becomes a second full-size buffer.
    let step = ((f.w / (W * 2)).min(f.h / (H * 2))).max(1);
    let (w, h) = (f.w / step, f.h / step);
    let img = RgbImage::from_fn(w, h, |x, y| {
        let i = (y * step) as usize * f.stride + (x * step) as usize * 4;
        image::Rgb([f.data[i + 2], f.data[i + 1], f.data[i]])
    });
    Some(match m.get("video-params/rotate").as_i64().unwrap_or(0) {
        90 => imageops::rotate90(&img),
        180 => imageops::rotate180(&img),
        270 => imageops::rotate270(&img),
        _ => img,
    })
}
/// Scale to the card: fill and crop for pictures, whole image for covers and previews.
fn fit(img: RgbImage, whole: bool) -> RgbImage {
    let (sw, sh) = (W as f32 / img.width() as f32, H as f32 / img.height() as f32);
    let s = if whole { sw.min(sh) } else { sw.max(sh) };
    let (w, h) = (((img.width() as f32 * s).round() as u32).max(1), ((img.height() as f32 * s).round() as u32).max(1));
    let r = imageops::resize(&img, w, h, imageops::FilterType::Triangle);
    if whole {
        return r;
    }
    imageops::crop_imm(&r, (w.saturating_sub(W)) / 2, (h.saturating_sub(H)) / 2, W.min(w), H.min(h)).to_image()
}
fn card(m: &Mpv, file: &Path) -> (Option<RgbImage>, f64) {
    let kind = media::kind(file);
    if !load(m, file, 0.0) {
        return (None, 0.0);
    }
    let dur = if kind == Some(Kind::Image) { 0.0 } else { m.get("duration").as_f64().unwrap_or(0.0) };
    let has_video = matches!(m.get("current-tracks/video"), Value::Object(_));
    if !has_video {
        return (None, dur);
    }
    if kind == Some(Kind::Video) && dur > 20.0 {
        // A tenth of the way in: past logos and black frames, before spoilers.
        m.cmd(&["seek", &(dur * 0.1).min(300.0).to_string(), "absolute+keyframes"]).ok();
        wait_for(m, |e| matches!(e, Event::Restart));
    }
    (grab(m).map(|i| fit(i, kind == Some(Kind::Audio))), dur)
}

pub fn cache_name(file: &Path) -> String {
    let meta = std::fs::metadata(file).ok();
    let time =
        meta.as_ref().and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs());
    let mut h = Sha256::new();
    h.update(format!("2|{}|{}|{time}", file.to_string_lossy(), meta.map_or(0, |m| m.len())));
    crate::update::hex(&h.finalize()[..12])
}
/// Cache file: 8 bytes of length in seconds, then a JPEG (or nothing for "no picture").
fn read_cache(p: &Path) -> Option<(Option<RgbImage>, f64)> {
    let b = std::fs::read(p).ok()?;
    let dur = f64::from_le_bytes(b.get(..8)?.try_into().ok()?);
    let img = if b.len() > 8 { Some(image::load_from_memory_with_format(&b[8..], image::ImageFormat::Jpeg).ok()?.to_rgb8()) } else { None };
    Some((img, dur))
}
fn write_cache(p: &Path, v: &(Option<RgbImage>, f64)) {
    let mut out = v.1.to_le_bytes().to_vec();
    if let Some(i) = &v.0 {
        if image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 85).encode_image(i).is_err() {
            return;
        }
    }
    std::fs::create_dir_all(p.parent().unwrap_or(p)).ok();
    std::fs::write(p, out).ok();
}
/// Keep the cache under 2000 pictures (about 60 MB).
pub fn trim(cache: &Path) {
    let mut v: Vec<_> = std::fs::read_dir(cache)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .collect();
    if v.len() > 2000 {
        v.sort();
        for (_, p) in &v[..v.len() - 1500] {
            std::fs::remove_file(p).ok();
        }
    }
}
