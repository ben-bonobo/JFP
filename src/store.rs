//! What JFP remembers: preferences and where you stopped. One small JSON file, written atomically.
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Prefs {
    /// Language of the interface.
    pub lang: String,
    pub fullscreen: bool,
    pub auto_next: bool,
    pub resume_videos: bool,
    pub subs_on: bool,
    /// Subtitle languages, most wanted first.
    pub sub_langs: Vec<String>,
    pub audio_lang: String,
    pub sub_scale: f64,
    /// The one-time hint about the help screen was shown.
    pub hinted: bool,
    pub sub_font: String,
    /// Indexes into the lists in the subtitle menu.
    pub sub_color: usize,
    pub sub_look: usize,
    pub sub_place: usize,
    pub sub_align: usize,
    pub volume: f64,
    pub photo_secs: u32,
    /// Look for a new version at each start and install it in the background.
    #[serde(alias = "update_check")]
    pub auto_update: bool,
    /// Download missing subtitles. None: not asked yet.
    pub sub_online: Option<bool>,
    /// Look up films and shows. None: not asked yet.
    pub info_online: Option<bool>,
    pub last_check: i64,
    /// Display to open on, for a PC with a desk monitor and a TV.
    pub screen: Option<usize>,
}
impl Default for Prefs {
    fn default() -> Self {
        Prefs {
            lang: "en".into(),
            fullscreen: true,
            auto_next: true,
            resume_videos: true,
            subs_on: true,
            sub_langs: crate::platform::languages(),
            audio_lang: String::new(),
            sub_scale: 1.0,
            hinted: false,
            sub_font: "JFP Sans Semibold".into(),
            sub_color: 0,
            sub_look: 0,
            sub_place: 0,
            sub_align: 0,
            volume: 100.0,
            photo_secs: 6,
            auto_update: true,
            sub_online: None,
            info_online: None,
            last_check: 0,
            screen: None,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Default, Debug)]
#[serde(default)]
pub struct Item {
    pub pos: f64,
    pub dur: f64,
    pub at: i64,
    pub done: bool,
    /// Could not be played last time: not offered again until it plays.
    pub failed: bool,
}
impl Item {
    pub fn progress(&self) -> f64 {
        if self.dur > 0.0 {
            (self.pos / self.dur).clamp(0.0, 1.0)
        } else {
            0.0
        }
    }
}

#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Store {
    pub prefs: Prefs,
    items: HashMap<String, Item>,
    #[serde(skip)]
    file: PathBuf,
}

const MAX_ITEMS: usize = 3000;

impl Store {
    pub fn open(file: PathBuf) -> Store {
        let text = std::fs::read_to_string(&file).unwrap_or_default();
        let mut s: Store = match serde_json::from_str(&text) {
            Ok(s) => s,
            Err(_) => {
                if !text.is_empty() {
                    // Never lose someone's history silently.
                    std::fs::copy(&file, file.with_extension("broken.json")).ok();
                }
                Store::default()
            }
        };
        s.prefs.sub_scale = s.prefs.sub_scale.clamp(0.4, 3.0);
        s.prefs.volume = s.prefs.volume.clamp(0.0, 130.0);
        s.prefs.photo_secs = s.prefs.photo_secs.clamp(1, 120);
        s.file = file;
        s
    }
    pub fn get(&self, p: &Path) -> Option<Item> {
        self.items.get(&*p.to_string_lossy()).copied()
    }
    /// Record a position. The last 5% (or 30 s of a short file) counts as finished.
    pub fn mark(&mut self, p: &Path, pos: f64, dur: f64, now: i64) {
        let done = dur > 0.0 && pos >= dur - (dur * 0.05).clamp(2.0, 300.0);
        self.items.insert(p.to_string_lossy().into_owned(), Item { pos: if done { 0.0 } else { pos }, dur, at: now, done, failed: false });
    }
    /// Playback broke. A position stays: the file may be fine again once its disk is back.
    pub fn mark_failed(&mut self, p: &Path, now: i64) {
        let i = self.items.entry(p.to_string_lossy().into_owned()).or_default();
        (i.at, i.failed) = (now, true);
    }
    /// Where to start: nothing under 15 seconds, nothing that was finished.
    pub fn resume(&self, p: &Path) -> Option<f64> {
        if !self.prefs.resume_videos && crate::media::kind(p) != Some(crate::media::Kind::Audio) {
            return None;
        }
        self.get(p).filter(|i| !i.done && i.pos >= 15.0).map(|i| i.pos)
    }
    /// The latest of each show, and of each folder of films, newest first. A finished episode points at the next one.
    pub fn continue_list(&self, max: usize) -> Vec<(PathBuf, Option<Item>)> {
        let mut all: Vec<(&String, &Item)> = self.items.iter().filter(|(_, i)| !i.failed).collect();
        all.sort_by_key(|(_, i)| std::cmp::Reverse(i.at));
        let (mut seen, mut out) = (std::collections::HashSet::new(), Vec::new());
        for (p, item) in all {
            let p = PathBuf::from(p);
            let episode = crate::episodes::id(&p);
            let group = match &episode {
                Some(e) if !e.show.is_empty() => e.show.join(" "),
                Some(_) => p.parent().map(|d| d.to_string_lossy().into_owned()).unwrap_or_default(),
                // Films are each their own, also when they share a folder.
                None => p.to_string_lossy().into_owned(),
            };
            if crate::media::kind(&p) != Some(crate::media::Kind::Video) || !seen.insert(group) {
                continue;
            }
            if !item.done {
                // An episode someone only just opened is still the one to go on with.
                if (item.pos >= 15.0 || episode.is_some()) && p.exists() {
                    out.push((p, Some(*item).filter(|i| i.pos >= 15.0)));
                }
            } else if episode.is_some() {
                let (q, i) = crate::media::around(&p);
                let next = q.iter().skip(i + 1).find(|n| !self.get(n).is_some_and(|x| x.failed));
                if let Some(next) = next.filter(|n| !self.get(n).is_some_and(|x| x.done)) {
                    out.push((next.clone(), None));
                }
            }
            if out.len() == max {
                break;
            }
        }
        out
    }
    pub fn save(&mut self) {
        if self.items.len() > MAX_ITEMS {
            let mut at: Vec<i64> = self.items.values().map(|i| i.at).collect();
            at.sort_unstable();
            let cut = at[at.len() - MAX_ITEMS];
            self.items.retain(|_, i| i.at >= cut);
        }
        let Ok(text) = serde_json::to_string_pretty(self) else { return };
        if let Some(d) = self.file.parent() {
            std::fs::create_dir_all(d).ok();
        }
        let tmp = self.file.with_extension("tmp");
        if let Err(e) = std::fs::write(&tmp, text).and_then(|_| std::fs::rename(&tmp, &self.file)) {
            crate::log(&format!("save: {e}"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn tmp(n: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("jfp-store-{}-{n}", std::process::id()));
        std::fs::remove_dir_all(&d).ok();
        std::fs::create_dir_all(&d).unwrap();
        d
    }
    #[test]
    fn resume_rules() {
        let mut s = Store::default();
        let p = Path::new("/x/a.mkv");
        s.mark(p, 5.0, 1000.0, 1);
        assert_eq!(s.resume(p), None);
        s.mark(p, 500.0, 1000.0, 2);
        assert_eq!(s.resume(p), Some(500.0));
        s.prefs.resume_videos = false;
        assert_eq!(s.resume(p), None);
        s.prefs.resume_videos = true;
        assert_eq!(s.resume(p), Some(500.0));
        s.mark(p, 0.0, 1000.0, 3);
        assert_eq!(s.resume(p), None);
        s.mark(p, 960.0, 1000.0, 3);
        assert_eq!(s.resume(p), None);
        assert!(s.get(p).unwrap().done);
    }
    #[test]
    fn a_film_that_breaks_keeps_its_place_but_is_not_offered() {
        let d = tmp("broke");
        let (mut s, p) = (Store::default(), d.join("Harbor.2021.mkv"));
        std::fs::write(&p, "").unwrap();
        s.mark(&p, 300.0, 1000.0, 1);
        s.mark_failed(&p, 2);
        assert!(s.continue_list(5).is_empty());
        assert_eq!(s.resume(&p), Some(300.0));
    }
    #[test]
    fn switched_off_updates_stay_off() {
        let p: Prefs = serde_json::from_str(r#"{"update_check": false}"#).unwrap();
        assert!(!p.auto_update);
        assert!(Prefs::default().auto_update);
    }
    #[test]
    fn films_in_one_folder_are_all_offered() {
        let d = tmp("films");
        let mut s = Store::default();
        for (i, n) in ["Harbor.2021.mkv", "Dry.Season.2019.mkv"].iter().enumerate() {
            std::fs::write(d.join(n), "").unwrap();
            s.mark(&d.join(n), 300.0, 1000.0, i as i64);
        }
        assert_eq!(s.continue_list(5).len(), 2);
    }
    #[test]
    fn survives_a_restart_and_a_damaged_file() {
        let d = tmp("restart");
        let f = d.join("state.json");
        let mut s = Store::open(f.clone());
        s.mark(Path::new("/x/a.mkv"), 50.0, 1000.0, 7);
        s.prefs.volume = 55.0;
        s.save();
        let s = Store::open(f.clone());
        assert_eq!((s.prefs.volume, s.resume(Path::new("/x/a.mkv"))), (55.0, Some(50.0)));
        std::fs::write(&f, "{ nope").unwrap();
        assert_eq!(Store::open(f.clone()).prefs.volume, 100.0);
        assert!(f.with_extension("broken.json").exists());
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn finished_episode_offers_the_next() {
        let d = tmp("next");
        for e in ["S01E01.mkv", "S01E02.mkv"] {
            std::fs::write(d.join(e), b"").unwrap();
        }
        let mut s = Store::default();
        s.mark(&d.join("S01E01.mkv"), 990.0, 1000.0, 1);
        assert_eq!(s.continue_list(5).into_iter().map(|c| c.0).collect::<Vec<_>>(), [d.join("S01E02.mkv")]);
        s.mark_failed(&d.join("S01E02.mkv"), 5);
        assert!(s.continue_list(5).is_empty(), "a file that failed is not offered");
        s.mark(&d.join("S01E02.mkv"), 990.0, 1000.0, 2);
        assert!(s.continue_list(5).is_empty());
        std::fs::remove_dir_all(d).unwrap();
    }
}
