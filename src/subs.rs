//! Finds the right subtitle files for a video and decides which track to show.
use crate::media;
use std::path::{Path, PathBuf};

const EXTS: &[&str] = &["srt", "ass", "ssa", "vtt", "sub", "idx", "sup", "smi", "ttml", "lrc"];
const DIRS: &[&str] = &["subs", "sub", "subtitles", "subtitle", "srt", "כתוביות"];

/// (ISO 639-1, name, other tokens seen in file names and track tags)
const LANGS: &[(&str, &str, &[&str])] = &[
    ("he", "Hebrew", &["heb", "hebrew", "iw", "עברית"]),
    ("en", "English", &["eng", "english"]),
    ("ar", "Arabic", &["ara", "arabic"]),
    ("ru", "Russian", &["rus", "russian"]),
    ("es", "Spanish", &["spa", "spanish", "esp", "latino", "castellano"]),
    ("fr", "French", &["fre", "fra", "french"]),
    ("de", "German", &["ger", "deu", "german"]),
    ("it", "Italian", &["ita", "italian"]),
    ("pt", "Portuguese", &["por", "portuguese", "pob", "ptbr", "brazilian"]),
    ("nl", "Dutch", &["dut", "nld", "dutch"]),
    ("pl", "Polish", &["pol", "polish"]),
    ("uk", "Ukrainian", &["ukr", "ukrainian"]),
    ("tr", "Turkish", &["tur", "turkish"]),
    ("el", "Greek", &["gre", "ell", "greek"]),
    ("ro", "Romanian", &["rum", "ron", "romanian"]),
    ("hu", "Hungarian", &["hun", "hungarian"]),
    ("cs", "Czech", &["cze", "ces", "czech"]),
    ("sv", "Swedish", &["swe", "swedish"]),
    ("no", "Norwegian", &["nor", "nob", "norwegian"]),
    ("da", "Danish", &["dan", "danish"]),
    ("fi", "Finnish", &["fin", "finnish"]),
    ("ja", "Japanese", &["jpn", "japanese"]),
    ("ko", "Korean", &["kor", "korean"]),
    ("zh", "Chinese", &["chi", "zho", "chinese", "chs", "cht"]),
    ("hi", "Hindi", &["hin", "hindi"]),
    ("th", "Thai", &["tha", "thai"]),
    ("vi", "Vietnamese", &["vie", "vietnamese"]),
    ("id", "Indonesian", &["ind", "indonesian"]),
    ("fa", "Persian", &["per", "fas", "persian", "farsi"]),
    ("bg", "Bulgarian", &["bul", "bulgarian"]),
    ("hr", "Croatian", &["hrv", "croatian"]),
    ("sr", "Serbian", &["srp", "serbian"]),
];

/// "heb", "he-IL", "Hebrew" → "he".
pub fn lang_code(token: &str) -> Option<&'static str> {
    let t = token.to_lowercase();
    let base = t.split(['-', '_']).next().unwrap_or("");
    LANGS.iter().find(|(c, _, more)| *c == base || more.contains(&t.as_str()) || more.contains(&base)).map(|l| l.0)
}
pub fn codes() -> Vec<&'static str> {
    LANGS.iter().map(|l| l.0).collect()
}
/// What speakers call their language, in the order of `LANGS`.
const OWN: [&str; LANGS.len()] = [
    "עברית",
    "English",
    "العربية",
    "Русский",
    "Español",
    "Français",
    "Deutsch",
    "Italiano",
    "Português",
    "Nederlands",
    "Polski",
    "Українська",
    "Türkçe",
    "Ελληνικά",
    "Română",
    "Magyar",
    "Čeština",
    "Svenska",
    "Norsk",
    "Dansk",
    "Suomi",
    "日本語",
    "한국어",
    "中文",
    "हिन्दी",
    "ไทย",
    "Tiếng Việt",
    "Bahasa Indonesia",
    "فارسی",
    "Български",
    "Hrvatski",
    "Српски",
];
/// English names in English, and each language's own name everywhere else.
pub fn lang_name(code: &str) -> String {
    match lang_code(code) {
        Some(c) if crate::lang::now().code != "en" => LANGS.iter().position(|l| l.0 == c).map_or(String::new(), |i| OWN[i].into()),
        Some(c) => LANGS.iter().find(|l| l.0 == c).map(|l| l.1.to_string()).unwrap_or_default(),
        None => code.to_string(),
    }
}

pub fn tokens(s: &str) -> Vec<String> {
    s.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|t| !t.is_empty()).map(String::from).collect()
}
/// Season and episode: S01E02, 1x02, or S01 and E02 as two words ("Show.S01.E02"). None when the name has neither.
pub fn episode(name: &str) -> Option<(u32, u32)> {
    episode_at(&tokens(name)).map(|(_, se)| se)
}
/// Where the episode tag starts in `t`, and what it says.
fn episode_at(t: &[String]) -> Option<(usize, (u32, u32))> {
    let num = |s: &str| (!s.is_empty() && s.len() <= 4 && s.bytes().all(|b| b.is_ascii_digit())).then(|| s.parse().ok()).flatten();
    for (i, w) in t.iter().enumerate() {
        if let Some((s, e)) = w.strip_prefix('s').and_then(|r| r.split_once('e')) {
            let e: String = e.chars().take_while(|c| c.is_ascii_digit()).collect();
            if let (Some(s), Some(e)) = (num(s), num(&e)) {
                return Some((i, (s, e)));
            }
        }
        if let Some((s, e)) = w.split_once('x') {
            // 1x02 but not 1920x1080.
            if s.len() <= 2 && (2..=3).contains(&e.len()) {
                if let (Some(s), Some(e)) = (num(s), num(e)) {
                    return Some((i, (s, e)));
                }
            }
        }
        // "S01.E02", "S01 E02": the two halves as separate words.
        let next = t.get(i + 1).and_then(|n| n.strip_prefix('e'));
        if let (Some(s), Some(e)) =
            (w.strip_prefix('s').filter(|s| s.len() <= 2).and_then(num), next.filter(|e| e.len() <= 3).and_then(num))
        {
            return Some((i, (s, e)));
        }
    }
    None
}
const QUALITY: &[&str] = &[
    "2160p", "1080p", "1080i", "720p", "480p", "4k", "uhd", "bluray", "brrip", "bdrip", "webrip", "web", "web-dl", "webdl", "hdtv",
    "dvdrip", "hdrip", "remux", "x264", "x265", "h264", "h265", "hevc",
];
pub fn is_quality_tag(w: &str) -> bool {
    QUALITY.contains(&w.to_lowercase().as_str())
}
/// The words before the year, episode or quality tag: what makes two names the same film.
pub fn title(name: &str) -> Vec<String> {
    let t = tokens(name);
    let tag = t.iter().enumerate().position(|(i, w)| {
        let year = i > 0 && w.len() == 4 && matches!(w.parse::<u32>(), Ok(1900..=2100));
        year || is_quality_tag(w)
    });
    let end = [tag, episode_at(&t).map(|(i, _)| i)].into_iter().flatten().min();
    t[..end.unwrap_or(t.len())].to_vec()
}
fn stem(p: &Path) -> String {
    p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()
}

#[derive(Clone, Debug, PartialEq)]
pub struct SubFile {
    pub path: PathBuf,
    pub lang: Option<&'static str>,
    pub score: u8,
    /// Windows code page to read it with, when it is not Unicode and we are sure.
    pub codepage: Option<&'static str>,
}

fn is_sub(p: &Path) -> bool {
    let e = p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    EXTS.contains(&e.as_str())
}
/// Language written in the file name, looking only at what comes after the video's own name.
fn name_lang(sub: &str, video: &str) -> Option<&'static str> {
    let rest = sub.to_lowercase().strip_prefix(&video.to_lowercase()).map(tokens);
    let words = rest.filter(|r| !r.is_empty()).unwrap_or_else(|| {
        let t = tokens(sub);
        t[t.len().saturating_sub(3)..].to_vec()
    });
    // ".he.hi.srt" is Hebrew for the hard of hearing, not Hindi: keep "hi" as a last resort.
    let codes: Vec<_> = words.iter().rev().filter_map(|w| lang_code(w)).collect();
    codes.iter().copied().find(|c| *c != "hi").or_else(|| codes.first().copied())
}

/// Look inside: Hebrew and Arabic are recognisable from the script alone.
fn sniff(bytes: &[u8]) -> (Option<&'static str>, Option<&'static str>) {
    let utf16 = |le: bool| {
        let u: Vec<u16> = bytes[2..]
            .chunks_exact(2)
            .map(|c| if le { u16::from_le_bytes([c[0], c[1]]) } else { u16::from_be_bytes([c[0], c[1]]) })
            .collect();
        String::from_utf16_lossy(&u)
    };
    let text = match bytes {
        [0xFF, 0xFE, ..] => utf16(true),
        [0xFE, 0xFF, ..] => utf16(false),
        _ => {
            // A multi-byte character may be cut at the end of the sample.
            let cut = bytes.len().saturating_sub(3);
            match std::str::from_utf8(bytes) {
                Ok(t) => t.to_string(),
                Err(e) if e.valid_up_to() >= cut => String::from_utf8_lossy(bytes).into_owned(),
                Err(_) => {
                    // windows-1255 keeps its letters in E0–FA. Cyrillic and Western text also use C0–DF or FB–FF.
                    let high = bytes.iter().filter(|b| **b >= 0xC0).count();
                    let heb = bytes.iter().filter(|b| (0xE0..=0xFA).contains(*b)).count();
                    let ascii = bytes.iter().filter(|b| b.is_ascii_alphabetic()).count();
                    return if high > 40 && heb * 100 >= high * 97 && heb > ascii { (Some("he"), Some("cp1255")) } else { (None, None) };
                }
            }
        }
    };
    let count = |r: std::ops::RangeInclusive<char>| text.chars().filter(|c| r.contains(c)).count();
    let latin = text.chars().filter(|c| c.is_ascii_alphabetic()).count();
    if count('א'..='ת') > latin.max(20) {
        (Some("he"), None)
    } else if count('\u{0620}'..='\u{064A}') > latin.max(20) {
        (Some("ar"), None)
    } else {
        (None, None)
    }
}

/// All subtitle files that belong to `video`, best match first.
pub fn find(video: &Path) -> Vec<SubFile> {
    let Some(dir) = video.parent() else { return vec![] };
    let (vstem, mut out) = (stem(video), Vec::<SubFile>::new());
    let (vep, vtitle) = (episode(&vstem), title(&vstem));
    let videos = media::list(dir).map(|l| l.files.iter().filter(|f| media::kind(f) == Some(media::Kind::Video)).count()).unwrap_or(0);

    let mut scan = |folder: &Path, floor: u8| {
        for p in std::fs::read_dir(folder).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| is_sub(p)) {
            // A .sub with an .idx next to it is the picture data of that .idx.
            if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("sub")) && p.with_extension("idx").exists() {
                continue;
            }
            let s = stem(&p);
            let sep = episode(&s);
            let starts =
                s.to_lowercase().strip_prefix(&vstem.to_lowercase()).is_some_and(|r| r.chars().next().is_none_or(|c| !c.is_alphanumeric()));
            let score = if starts {
                100
            } else if sep.is_some() && vep.is_some() && sep != vep {
                0
            } else if floor > 0 {
                floor
            } else if sep.is_some() && sep == vep {
                let st = title(&s);
                if st.is_empty() || vtitle.is_empty() || st.iter().any(|w| vtitle.contains(w)) {
                    80
                } else {
                    0
                }
            } else if vep.is_none() && !vtitle.is_empty() && title(&s) == vtitle {
                70
            } else if videos == 1 && sep.is_none() {
                60
            } else {
                0
            };
            if score == 0 || out.iter().any(|o| o.path == p) {
                continue;
            }
            let mut head = Vec::new();
            if let Ok(f) = std::fs::File::open(&p) {
                use std::io::Read;
                f.take(16 * 1024).read_to_end(&mut head).ok();
            }
            let (seen, codepage) = if head.len() > 2 { sniff(&head) } else { (None, None) };
            out.push(SubFile { lang: name_lang(&s, &vstem).or(seen), path: p, score, codepage });
        }
    };
    scan(dir, 0);
    for d in std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir()) {
        if DIRS.contains(&crate::paths::label(&d).to_lowercase().as_str()) {
            // Release layout: Subs/<video name>/2_English.srt
            scan(&d.join(&vstem), 95);
            scan(&d, 0);
        }
    }
    out.sort_by(|a, b| b.score.cmp(&a.score).then_with(|| media::by_name(&a.path, &b.path)));
    out.truncate(40);
    out
}

/// One subtitle track as the player sees it.
#[derive(Clone, Debug, Default)]
pub struct Track {
    pub id: i64,
    pub lang: String,
    pub title: String,
    pub external: bool,
    pub forced: bool,
    pub default: bool,
}

/// Speech is not a subtitle. Forced dialogue alone is not a complete translation either.
pub fn missing(tracks: &[Track], langs: &[String]) -> Vec<String> {
    let have: Vec<_> = tracks.iter().filter(|t| !t.forced).filter_map(|t| lang_code(&t.lang)).collect();
    langs.iter().filter(|l| lang_code(l).is_some_and(|c| !have.contains(&c))).cloned().collect()
}

/// Keep original indices for selection. Show one row per language before exposing alternate versions.
pub fn menu(langs: &[&str], prefs: &[String], active: Option<usize>, expanded: bool) -> (Vec<usize>, bool) {
    const COMMON: &[&str] = &["en", "zh", "hi", "es", "ar", "fr", "pt", "ru", "id", "de", "ja", "tr", "vi", "ko", "it"];
    let codes: Vec<_> = langs.iter().map(|l| lang_code(l).unwrap_or(l)).collect();
    let mut order: Vec<_> = (0..langs.len()).collect();
    let mut seen = std::collections::HashSet::new();
    if codes.iter().copied().filter(|c| !c.is_empty()).collect::<std::collections::HashSet<_>>().len() <= 5 {
        return (order, false);
    }
    order.sort_by_key(|&i| {
        let c = codes[i];
        let pref = prefs.iter().position(|l| lang_code(l).unwrap_or(l) == c).unwrap_or(usize::MAX);
        let common = COMMON.iter().position(|&l| l == c).unwrap_or(usize::MAX);
        (Some(i) != active, pref, common, c.is_empty())
    });
    let (mut first, rest): (Vec<_>, Vec<_>) = order.into_iter().partition(|&i| seen.len() < 5 && seen.insert(codes[i]));
    if expanded {
        first.extend(rest);
    }
    (first, !expanded)
}

/// Limit sound by track count even when several tracks share a language.
pub fn audio_menu(langs: &[&str], pref: &str, active: Option<usize>, expanded: bool) -> (Vec<usize>, bool) {
    let prefs = (!pref.is_empty()).then(|| pref.to_owned());
    let (mut order, _) = menu(langs, prefs.as_slice(), active, true);
    if order.len() <= 5 {
        return (order, false);
    }
    // The language menu leaves files with five or fewer languages in file order.
    if let Some(i) = active.filter(|&i| i < order.len() && !order[..5].contains(&i)) {
        order.retain(|&j| j != i);
        order.insert(0, i);
    }
    if !expanded {
        order.truncate(5);
    }
    (order, !expanded)
}

/// Which track to show: preferred languages in order, a file next to the video before a built-in track,
/// full subtitles before forced or hearing-impaired ones.
pub fn pick(tracks: &[Track], langs: &[String]) -> Option<i64> {
    let rank = |t: &Track| {
        let l = t.title.to_lowercase();
        let sdh = l.contains("sdh") || l.contains("hearing") || l.contains("commentary");
        (t.forced || l.contains("forced") || l.contains("signs"), sdh, !t.external, !t.default)
    };
    let best = |it: &mut dyn Iterator<Item = &Track>| it.min_by_key(|t| rank(t)).map(|t| t.id);
    for want in langs {
        let want = lang_code(want).unwrap_or(want);
        let hit = best(&mut tracks.iter().filter(|t| lang_code(&t.lang).unwrap_or(&t.lang) == want));
        if hit.is_some() {
            return hit;
        }
    }
    best(&mut tracks.iter().filter(|t| t.external)).or_else(|| best(&mut tracks.iter().filter(|t| t.default || t.lang.is_empty())))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn audio_menu_limits_tracks_and_keeps_the_selection() {
        let tags = ["en", "en", "en", "en", "en", "en", "en", "en"];
        let (short, more) = audio_menu(&tags, "", Some(7), false);
        assert!(more);
        assert_eq!(short, vec![7, 0, 1, 2, 3]);
        let (all, more) = audio_menu(&tags, "", Some(7), true);
        assert!(!more);
        assert_eq!(all, vec![7, 0, 1, 2, 3, 4, 5, 6]);
        assert_eq!(audio_menu(&tags[..5], "", None, false), (vec![0, 1, 2, 3, 4], false));
    }

    struct Dir(PathBuf);
    impl Dir {
        fn new(name: &str, files: &[(&str, &[u8])]) -> Dir {
            let d = std::env::temp_dir().join(format!("jfp-subs-{}-{name}", std::process::id()));
            fs::remove_dir_all(&d).ok();
            for (f, data) in files {
                let p = d.join(f);
                fs::create_dir_all(p.parent().unwrap()).unwrap();
                fs::write(p, data).unwrap();
            }
            Dir(d)
        }
        fn find(&self, v: &str) -> Vec<(String, Option<&'static str>)> {
            find(&self.0.join(v)).into_iter().map(|s| (crate::paths::label(&s.path), s.lang)).collect()
        }
    }
    impl Drop for Dir {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).ok();
        }
    }

    #[test]
    fn subtitle_menu_keeps_the_active_version_and_expands_without_losing_ids() {
        let tags = ["it", "eng", "de", "es", "he", "zh", "en", "fr"];
        let (short, more) = menu(&tags, &["he".into()], Some(6), false);
        assert!(more);
        assert_eq!(short, [6, 4, 5, 3, 7]);
        let (mut all, more) = menu(&tags, &["he".into()], Some(6), true);
        assert!(!more);
        assert!(all.starts_with(&short));
        all.sort_unstable();
        assert_eq!(all, (0..tags.len()).collect::<Vec<_>>());
        assert_eq!(menu(&tags[..5], &[], None, false), (vec![0, 1, 2, 3, 4], false));
    }
    #[test]
    fn missing_languages_ignore_forced_tracks() {
        let full = Track { lang: "eng".into(), ..Track::default() };
        let forced = Track { lang: "heb".into(), forced: true, ..Track::default() };
        assert_eq!(missing(&[full, forced], &["en".into(), "he".into()]), ["he"]);
    }
    #[test]
    fn matching_audio_only() {
        let d = Dir::new("audio", &[("Film.he.mka", b""), ("Film.mp3", b""), ("Film2.en.aac", b""), ("Film.trailer.wav", b"")]);
        let tracks = media::audio_files(&d.0.join("Film.mkv"));
        assert_eq!(tracks.len(), 2);
        assert!(tracks.iter().any(|t| t.1 == "he"));
    }
    #[test]
    fn episode_tags() {
        assert_eq!(episode("Show.S01E02.1080p"), Some((1, 2)));
        assert_eq!(episode("show 1x07"), Some((1, 7)));
        assert_eq!(episode("show.s2e03e04"), Some((2, 3)));
        assert_eq!(episode("film.1920x1080"), None);
        assert_eq!(episode("Film.2019.x264"), None);
        assert_eq!(episode("Show.S02.E05.1080p"), Some((2, 5)));
        assert_eq!(episode("Show S01 E12"), Some((1, 12)));
        assert_eq!(title("Show.S02.E05.1080p"), ["show"]);
        assert_eq!(episode("Reports.S1.Expenses"), None, "a word after S1 is not an episode");
    }
    #[test]
    fn season_and_episode_as_two_words() {
        // The only video, with another episode's subtitles left beside it: not attached.
        let d = Dir::new("split-one", &[("Show.S01.E02.mkv", b""), ("Show.S01.E01.srt", b"")]);
        assert!(d.find("Show.S01.E02.mkv").is_empty());
        // Same episode, named differently: found, and the neighbour's are not.
        let d = Dir::new(
            "split-two",
            &[
                ("Show S01 E02 1080p WEB.mkv", b""),
                ("Show S01 E03 1080p WEB.mkv", b""),
                ("Show.S01.E02.Hebrew.srt", b""),
                ("Show.S01.E03.Hebrew.srt", b""),
            ],
        );
        assert_eq!(d.find("Show S01 E02 1080p WEB.mkv"), [("Show.S01.E02.Hebrew.srt".into(), Some("he"))]);
    }
    #[test]
    fn same_name_with_language() {
        let d = Dir::new(
            "same",
            &[("Film.2020.mkv", b""), ("Film.2020.he.srt", b""), ("Film.2020.en.sdh.srt", b""), ("Film.2020.heb.hi.srt", b"")],
        );
        let f = d.find("Film.2020.mkv");
        assert_eq!(f.len(), 3);
        assert!(f.contains(&("Film.2020.he.srt".into(), Some("he"))));
        assert!(f.contains(&("Film.2020.heb.hi.srt".into(), Some("he"))), "hi means hearing impaired here");
        assert!(f.contains(&("Film.2020.en.sdh.srt".into(), Some("en"))));
    }
    #[test]
    fn episodes_never_cross() {
        let d = Dir::new(
            "eps",
            &[
                ("Show.S01E01.mkv", b""),
                ("Show.S01E02.mkv", b""),
                ("show.1x01.heb.srt", b""),
                ("Show.S01E02.WEB.srt", b""),
                ("Other.S01E01.srt", b""),
            ],
        );
        assert_eq!(d.find("Show.S01E01.mkv"), [("show.1x01.heb.srt".to_string(), Some("he"))]);
        assert_eq!(d.find("Show.S01E02.mkv").len(), 1);
    }
    #[test]
    fn prefix_is_not_a_match() {
        let d = Dir::new("prefix", &[("Alien.mkv", b""), ("Aliens.mkv", b""), ("Aliens.srt", b"")]);
        assert!(d.find("Alien.mkv").is_empty());
    }
    #[test]
    fn release_layout_and_single_video() {
        let d = Dir::new("rel", &[("My.Film.2021.mkv", b""), ("Subs/My.Film.2021/2_English.srt", b""), ("Subs/Hebrew.srt", b"")]);
        let f = d.find("My.Film.2021.mkv");
        assert_eq!(f, [("2_English.srt".to_string(), Some("en")), ("Hebrew.srt".to_string(), Some("he"))]);
    }
    #[test]
    fn hebrew_is_recognised_from_the_text() {
        let line = "1\n00:00:01,000 --> 00:00:03,000\nשלום עולם, מה שלומך היום? אני בסדר גמור תודה\n\n".repeat(3);
        let cp1255: Vec<u8> =
            line.chars().map(|c| if ('א'..='ת').contains(&c) { (c as u32 - 'א' as u32 + 0xE0) as u8 } else { c as u8 }).collect();
        let d = Dir::new("heb", &[("a.mkv", b""), ("one.srt", line.as_bytes()), ("two.srt", &cp1255)]);
        let f = find(&d.0.join("a.mkv"));
        assert_eq!(f.iter().map(|s| (s.lang, s.codepage)).collect::<Vec<_>>(), [(Some("he"), None), (Some("he"), Some("cp1255"))]);
        // Russian in windows-1251 must not be taken for Hebrew.
        let ru: Vec<u8> = "Привет, как твои дела сегодня? Это язык"
            .repeat(5)
            .chars()
            .map(|c| if c.is_ascii() { c as u8 } else { (c as u32 - 'А' as u32 + 0xC0) as u8 })
            .collect();
        assert_eq!(sniff(&ru), (None, None));
    }
    #[test]
    fn picks_what_the_viewer_wants() {
        let t = |id, lang: &str, title: &str, external, forced, default| Track {
            id,
            lang: lang.into(),
            title: title.into(),
            external,
            forced,
            default,
        };
        let all = [
            t(1, "eng", "Signs", false, true, true),
            t(2, "eng", "SDH", false, false, false),
            t(3, "eng", "", false, false, false),
            t(4, "heb", "", false, false, false),
            t(5, "he", "x.he.srt", true, false, false),
        ];
        let l = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(pick(&all, &l(&["he", "en"])), Some(5));
        assert_eq!(pick(&all[..4], &l(&["he", "en"])), Some(4));
        assert_eq!(pick(&all[..3], &l(&["he", "en"])), Some(3));
        assert_eq!(pick(&[t(9, "", "x.srt", true, false, false)], &l(&["he"])), Some(9));
        assert_eq!(pick(&[t(1, "jpn", "", false, false, false)], &l(&["he"])), None);
    }
}
