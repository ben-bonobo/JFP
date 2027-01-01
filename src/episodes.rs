//! Which episode is this, and what comes after it: in the folder, in the next season's folder, or at the next address.
use crate::media::{self, Kind};
use crate::paths::label;
use crate::subs;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq)]
pub struct Id {
    /// Words of the show's name, lower case. Empty when the name only says "S01E02".
    pub show: Vec<String>,
    pub season: u32,
    pub episode: u32,
}

/// "Season 2", "S02", "Show.S02.1080p", "עונה 2".
fn folder_season(name: &str) -> Option<u32> {
    let t = subs::tokens(name);
    for (i, w) in t.iter().enumerate() {
        if matches!(w.as_str(), "season" | "series" | "staffel" | "saison" | "temporada" | "עונה") {
            return t.get(i + 1)?.parse().ok();
        }
        if let Some(n) = w.strip_prefix('s').filter(|n| (1..=2).contains(&n.len())).and_then(|n| n.parse().ok()) {
            return Some(n);
        }
    }
    None
}
/// The show's words in a folder name, without the season.
fn folder_show(name: &str) -> Vec<String> {
    let t = subs::title(name);
    let end = t.iter().position(|w| {
        matches!(w.as_str(), "season" | "series" | "staffel" | "saison" | "temporada" | "עונה") || folder_season(w).is_some()
    });
    t[..end.unwrap_or(t.len())].to_vec()
}
/// "Episode 3", "ep03", "e3" in names without a season.
fn bare_episode(name: &str) -> Option<(usize, u32)> {
    let t = subs::tokens(name);
    t.iter().enumerate().find_map(|(i, w)| {
        if matches!(w.as_str(), "episode" | "ep" | "פרק") {
            return Some((i, t.get(i + 1)?.parse().ok()?));
        }
        let n = w.strip_prefix("ep").or_else(|| w.strip_prefix('e'))?;
        ((1..=3).contains(&n.len())).then(|| n.parse().ok()).flatten().map(|n| (i, n))
    })
}

/// Identify an episode from its file name, with help from its folder.
pub fn id(path: &Path) -> Option<Id> {
    let stem = path.file_stem()?.to_string_lossy().into_owned();
    let folder = path.parent().map(label).unwrap_or_default();
    let (season, episode, mut show) = match subs::episode(&stem) {
        Some((s, e)) => (s, e, subs::title(&stem)),
        None => {
            let (at, e) = bare_episode(&stem)?;
            (folder_season(&folder).unwrap_or(1), e, subs::tokens(&stem)[..at].to_vec())
        }
    };
    if show.is_empty() {
        show = folder_show(&folder);
        if show.is_empty() {
            show = path.parent().and_then(Path::parent).map(|p| folder_show(&label(p))).unwrap_or_default();
        }
    }
    Some(Id { show, season, episode })
}
fn same_show(a: &[String], b: &[String]) -> bool {
    a.is_empty() || b.is_empty() || a.starts_with(b) || b.starts_with(a)
}

/// Every episode of this show that JFP can see from here, in viewing order, and where `file` is in it.
/// None when the file is not an episode or stands alone.
pub fn queue(file: &Path) -> Option<(Vec<PathBuf>, usize)> {
    let me = id(file)?;
    let dir = file.parent()?;
    let mut found: BTreeMap<(u32, u32), PathBuf> = BTreeMap::new();
    let mut add = |p: PathBuf| {
        if media::kind(&p) == Some(Kind::Video) {
            if let Some(i) = id(&p).filter(|i| same_show(&i.show, &me.show)) {
                found.entry((i.season, i.episode)).or_insert(p);
            }
        }
    };
    // First come, first kept: the chosen file wins over another copy of the same episode.
    add(file.to_path_buf());
    media::list(dir).ok()?.files.into_iter().for_each(&mut add);

    let here = label(dir);
    let own_folder = id(&dir.join("x")).is_some() || subs::episode(&here).is_some();
    if folder_season(&here).is_some() || own_folder {
        let up = dir.parent().and_then(|u| media::list(u).ok()).unwrap_or_default();
        for d in up.dirs.into_iter().filter(|d| d != dir).take(500) {
            let name = label(&d);
            let related = subs::episode(&name).is_some() || folder_season(&name).is_some();
            if related && same_show(&folder_show(&name), &me.show) {
                media::list(&d).map(|l| l.files).unwrap_or_default().into_iter().for_each(&mut add);
            }
        }
    }
    let at = found.keys().position(|k| *k == (me.season, me.episode))?;
    (found.len() > 1).then(|| (found.into_values().collect(), at))
}

/// Addresses the next episode of a stream could have: the same address with the next number, then the next season.
pub fn next_urls(url: &str) -> Vec<String> {
    let (base, query) = url.split_once('?').map_or((url, ""), |(b, q)| (b, q));
    let lower = base.to_ascii_lowercase();
    if lower.len() != base.len() {
        return vec![];
    }
    let b = lower.as_bytes();
    let digits = |from: usize| b[from..].iter().take_while(|c| c.is_ascii_digit()).count();
    // The last SxxEyy in the address; folders may repeat it.
    let Some((at, sl, el)) = (0..b.len()).rev().find_map(|i| {
        let clean = i == 0 || !b[i - 1].is_ascii_alphanumeric();
        let sl = if b[i] == b's' && clean { digits(i + 1) } else { 0 };
        let e = i + 1 + sl;
        if sl == 0 || sl > 2 || b.get(e) != Some(&b'e') {
            return None;
        }
        let el = digits(e + 1);
        (1..=3).contains(&el).then_some((i, sl, el))
    }) else {
        return vec![];
    };
    let tag = &base[at..at + 2 + sl + el];
    let (s, e): (u32, u32) = (tag[1..1 + sl].parse().unwrap_or(0), tag[2 + sl..].parse().unwrap_or(0));
    let make = |s2: u32, e2: u32| {
        let new = format!("{}{s2:0sl$}{}{e2:0el$}", &tag[..1], &tag[1 + sl..2 + sl]);
        let mut out = base.replace(tag, &new);
        if s2 != s {
            for word in ["Season", "season"] {
                for gap in [" ", "%20", "-", "_", ".", "+", ""] {
                    for pad in [1, 2] {
                        out = out.replace(&format!("{word}{gap}{s:0pad$}/"), &format!("{word}{gap}{s2:0pad$}/"));
                    }
                }
            }
        }
        if query.is_empty() {
            out
        } else {
            format!("{out}?{query}")
        }
    };
    vec![make(s, e + 1), make(s + 1, 1)]
}

/// What a chapter's name says can be skipped.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Part {
    Recap,
    Intro,
    Credits,
}
pub fn part(chapter: &str) -> Option<Part> {
    let t = subs::tokens(chapter);
    let has = |w: &[&str]| t.iter().any(|x| w.contains(&x.as_str()));
    if has(&["recap", "previously"]) {
        Some(Part::Recap)
    } else if has(&["credits", "outro", "ending", "ed"]) && !has(&["opening"]) {
        Some(Part::Credits)
    } else if has(&["intro", "introduction", "opening", "op"]) {
        Some(Part::Intro)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    fn tree(name: &str, files: &[&str]) -> PathBuf {
        let d = std::env::temp_dir().join(format!("jfp-eps-{}-{name}", std::process::id()));
        fs::remove_dir_all(&d).ok();
        for f in files {
            let p = d.join(f);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(p, b"").unwrap();
        }
        d
    }
    fn names(d: &Path, start: &str) -> (Vec<String>, usize) {
        let (q, i) = queue(&d.join(start)).expect("an episode queue");
        (q.iter().map(|p| label(p)).collect(), i)
    }
    #[test]
    fn identifies() {
        let g = |p: &str| id(Path::new(p)).map(|i| (i.show.join(" "), i.season, i.episode));
        assert_eq!(g("/tv/Night.Shift.S02E05.Home.1080p.mkv"), Some(("night shift".into(), 2, 5)));
        assert_eq!(g("/tv/Night.Shift.S02.E05.mkv"), Some(("night shift".into(), 2, 5)), "season and episode as two words");
        assert_eq!(g("/tv/Night Shift/Season 3/S03E01.mkv"), Some(("night shift".into(), 3, 1)));
        assert_eq!(g("/tv/Night Shift/Season 2/Episode 7.mkv"), Some(("night shift".into(), 2, 7)));
        assert_eq!(g("/tv/Night Shift/עונה 2/פרק 4.mkv"), Some(("night shift".into(), 2, 4)));
        assert_eq!(g("/films/The.Big.Film.2020.mkv"), None);
        assert_eq!(g("/films/Se7en.mkv"), None);
    }
    #[test]
    fn two_shows_in_one_folder_stay_apart() {
        let d = tree(
            "mixed",
            &["Alpha.S01E01.mkv", "Beta.S01E01.mkv", "Alpha.S01E02.mkv", "Beta.S01E02.mkv", "Alpha.S01E10.mkv", "Trailer.mkv"],
        );
        assert_eq!(
            names(&d, "Alpha.S01E02.mkv"),
            (vec!["Alpha.S01E01.mkv".into(), "Alpha.S01E02.mkv".into(), "Alpha.S01E10.mkv".into()], 1)
        );
        fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn the_last_episode_leads_to_the_next_season() {
        let d = tree(
            "seasons",
            &[
                "Show/Season 1/Show.S01E01.mkv",
                "Show/Season 1/Show.S01E02.mkv",
                "Show/Season 2/Show.S02E01.mkv",
                "Show/Extras/Show.S09E09.mkv",
            ],
        );
        let (q, i) = names(&d, "Show/Season 1/Show.S01E02.mkv");
        assert_eq!((q[i + 1].as_str(), q.len()), ("Show.S02E01.mkv", 3));
        fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn one_folder_per_episode() {
        let d = tree(
            "each",
            &["Show.S01E01.1080p/Show.S01E01.mkv", "Show.S01E02.1080p/Show.S01E02.mkv", "Other.S01E03.1080p/Other.S01E03.mkv"],
        );
        let (q, _) = names(&d, "Show.S01E02.1080p/Show.S01E02.mkv");
        assert!(!q.contains(&"Other.S01E03.mkv".to_string()));
        fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn next_address() {
        assert_eq!(
            next_urls("https://h.example/tv/Season%201/Show.S01E09.mkv?k=1"),
            ["https://h.example/tv/Season%201/Show.S01E10.mkv?k=1", "https://h.example/tv/Season%202/Show.S02E01.mkv?k=1"]
        );
        assert_eq!(next_urls("https://h.example/s1e2/s1e2.mp4")[0], "https://h.example/s1e3/s1e3.mp4");
        assert!(next_urls("https://h.example/film.mp4").is_empty());
        assert!(next_urls("https://h.example/class1e2.mp4").is_empty(), "only a whole tag counts");
    }
    #[test]
    fn chapter_names() {
        assert_eq!(part("Opening Credits"), Some(Part::Intro));
        assert_eq!(part("End Credits"), Some(Part::Credits));
        assert_eq!(part("Previously on"), Some(Part::Recap));
        assert_eq!(part("Chapter 1"), None);
    }
}
