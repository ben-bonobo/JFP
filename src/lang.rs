//! The language JFP speaks. English is written in the code; every other language is one text file in `assets/lang`.
use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::OnceLock;

pub struct Lang {
    pub code: &'static str,
    /// What its speakers call it.
    pub name: &'static str,
    /// Written from right to left: the whole interface is mirrored.
    pub rtl: bool,
    text: &'static str,
}
macro_rules! lang {
    ($code:literal, $name:literal, $rtl:literal) => {
        Lang { code: $code, name: $name, rtl: $rtl, text: include_str!(concat!("../assets/lang/", $code, ".txt")) }
    };
}
pub const ALL: [Lang; 15] = [
    Lang { code: "en", name: "English", rtl: false, text: "" },
    lang!("he", "עברית", true),
    lang!("ar", "العربية", true),
    lang!("es", "Español", false),
    lang!("pt", "Português", false),
    lang!("fr", "Français", false),
    lang!("de", "Deutsch", false),
    lang!("it", "Italiano", false),
    lang!("ru", "Русский", false),
    lang!("pl", "Polski", false),
    lang!("tr", "Türkçe", false),
    lang!("hi", "हिन्दी", false),
    lang!("zh", "简体中文", false),
    lang!("ja", "日本語", false),
    lang!("ko", "한국어", false),
];
type Words = HashMap<&'static str, &'static str>;
static NOW: AtomicUsize = AtomicUsize::new(0);
static WORDS: [OnceLock<Words>; ALL.len()] = [const { OnceLock::new() }; ALL.len()];

/// Speak this language from now on. An unknown code means English.
pub fn speak(code: &str) {
    NOW.store(ALL.iter().position(|l| l.code == code).unwrap_or(0), Ordering::Relaxed);
}
pub fn now() -> &'static Lang {
    &ALL[NOW.load(Ordering::Relaxed)]
}
fn words(i: usize) -> &'static Words {
    WORDS[i].get_or_init(|| ALL[i].text.lines().filter_map(|l| l.split_once(" = ")).collect())
}
/// The same in the chosen language. What has no translation stays English.
pub fn tr(english: &str) -> &str {
    words(NOW.load(Ordering::Relaxed)).get(english).copied().unwrap_or(english)
}
/// `tr` with each `{}` filled in, in order.
pub fn trf(english: &str, with: &[&dyn std::fmt::Display]) -> String {
    let mut out = String::new();
    let mut parts = tr(english).split("{}");
    out.push_str(parts.next().unwrap_or(""));
    for (i, p) in parts.enumerate() {
        if let Some(w) = with.get(i) {
            let w = w.to_string();
            // A sign stays in front of its number, whatever the direction of the words around it.
            if now().rtl && w.starts_with(['+', '-']) {
                out.push('\u{200E}');
            }
            out.push_str(&w);
        }
        out.push_str(p);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every `tr("…")` and `trf("…")` in the code, and the lists that are translated when shown.
    fn used() -> Vec<String> {
        let code = [
            include_str!("app.rs"),
            include_str!("app/about.rs"),
            include_str!("browse.rs"),
            include_str!("paths.rs"),
            include_str!("info.rs"),
        ];
        let mut out: Vec<String> = Vec::new();
        for c in code {
            for open in ["tr(\"", "trf(\"", "tr(\n            \"", "trf(\n            \""] {
                out.extend(c.split(open).skip(1).filter_map(|r| r.split_once('"')).map(|r| r.0.to_string()));
            }
        }
        out.extend(crate::app::shown_lists());
        out.sort();
        out.dedup();
        out
    }
    #[test]
    fn every_language_says_everything() {
        let used = used();
        assert!(used.len() > 200, "{}", used.len());
        for (i, l) in ALL.iter().enumerate().skip(1) {
            let w = words(i);
            assert_eq!(w.len(), l.text.lines().count(), "{}: a line that is not `English = {}`", l.code, l.name);
            let gone: Vec<_> = used.iter().filter(|u| !w.contains_key(u.as_str())).collect();
            assert!(gone.is_empty(), "{} lacks {gone:?}", l.code);
            let idle: Vec<_> = w.keys().filter(|k| !used.iter().any(|u| u == *k)).collect();
            assert!(idle.is_empty(), "{}: nobody says {idle:?}", l.code);
        }
    }
    #[test]
    fn translations_keep_numbers_names_and_gaps() {
        for (i, l) in ALL.iter().enumerate().skip(1) {
            for (en, t) in words(i) {
                assert!(!t.trim().is_empty(), "{}: {en}", l.code);
                for keep in ["{}", "JFP", "F1", "API", "TVmaze", "OpenSubtitles", "GPL-3.0", "All The Tropes", "10", "5", "°", "×", "%"] {
                    assert_eq!(en.contains(keep), t.contains(keep), "{}: {en} = {t}", l.code);
                }
                assert_eq!(en.matches("{}").count(), t.matches("{}").count(), "{}: {en} = {t}", l.code);
            }
        }
    }
    #[test]
    fn speaks() {
        speak("he");
        assert_eq!(tr("Settings"), "הגדרות");
        assert_eq!(trf("{} of {}", &[&2, &7]), "2 מתוך 7");
        assert!(now().rtl);
        speak("xx");
        assert_eq!((tr("Settings"), now().code), ("Settings", "en"));
    }
}
