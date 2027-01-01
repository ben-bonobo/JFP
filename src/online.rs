//! Missing subtitles from OpenSubtitles.com, through its official API. Used only after the person said yes.
use crate::{media, subs, update};
use serde_json::Value;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Duration;

const MAX_SUB: u64 = 5 * 1024 * 1024;
/// How long "nothing found" is believed before asking the service again.
const RETRY: Duration = Duration::from_secs(3 * 24 * 3600);

/// The app's key, built into releases, or the person's own in `opensubtitles.key` in the data folder.
pub fn key() -> Option<String> {
    let own = std::fs::read_to_string(crate::paths::data().join("opensubtitles.key")).unwrap_or_default();
    let key = if own.trim().is_empty() { option_env!("OPENSUBTITLES_KEY").unwrap_or("") } else { own.trim() };
    (!key.is_empty() && key.bytes().all(|b| b.is_ascii_graphic())).then(|| key.to_string())
}
/// Keep `text` as the person's own key, if it looks like one: 32 letters and digits.
pub fn save_key(text: &str) -> bool {
    text.len() == 32
        && text.bytes().all(|b| b.is_ascii_alphanumeric())
        && std::fs::write(crate::paths::data().join("opensubtitles.key"), text).is_ok()
}
fn api() -> String {
    // Tests point this at a local stand-in. Release builds have no such switch.
    #[cfg(debug_assertions)]
    if let Ok(u) = std::env::var("JFP_TEST_SUBS_API") {
        return u;
    }
    "https://api.opensubtitles.com/api/v1".into()
}

#[derive(Debug, Default, Clone)]
struct Wanted {
    title: Vec<String>,
    year: Option<u32>,
    episode: Option<(u32, u32)>,
    hash: String,
}
fn wanted(video: &Path) -> Wanted {
    let stem = video.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let ep = crate::episodes::id(video);
    let mut years = subs::tokens(&stem).into_iter().skip(1).filter(|w| w.len() == 4).filter_map(|w| w.parse().ok());
    Wanted {
        title: ep.as_ref().map(|e| e.show.clone()).unwrap_or_else(|| subs::title(&stem)),
        year: years.rfind(|y| (1900..=2100).contains(y)),
        episode: ep.map(|e| (e.season, e.episode)),
        hash: hash(video).unwrap_or_default(),
    }
}
/// The service's file fingerprint: size plus the sum of the first and last 64 KB. It identifies a release, not a person.
fn hash(p: &Path) -> std::io::Result<String> {
    use std::io::{Seek, SeekFrom};
    const BLOCK: u64 = 65536;
    let mut f = std::fs::File::open(p)?;
    let size = f.metadata()?.len();
    if size < BLOCK * 2 {
        return Ok(String::new());
    }
    let mut sum = size;
    for from in [SeekFrom::Start(0), SeekFrom::End(-(BLOCK as i64))] {
        f.seek(from)?;
        let mut b = vec![0u8; BLOCK as usize];
        f.read_exact(&mut b)?;
        sum = b.chunks_exact(8).fold(sum, |s, c| s.wrapping_add(u64::from_le_bytes(c.try_into().expect("8 bytes"))));
    }
    Ok(format!("{sum:016x}"))
}
pub fn encode(s: &str) -> String {
    s.bytes()
        .map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02x}") })
        .collect()
}
/// Parameters in alphabetical order and lower case, as the service asks.
fn search_url(w: &Wanted, langs: &[String]) -> String {
    let mut q = Vec::new();
    if let Some((_, e)) = w.episode {
        q.push(format!("episode_number={e}"));
    }
    let mut l: Vec<&str> = langs
        .iter()
        .map(|l| {
            if l == "pt" {
                "pt-pt,pt-br"
            } else if l == "zh" {
                "zh-cn,zh-tw"
            } else {
                l.as_str()
            }
        })
        .collect();
    l.sort_unstable();
    q.push(format!("languages={}", l.iter().map(|l| l.replace(',', "%2c")).collect::<Vec<_>>().join("%2c")));
    if !w.hash.is_empty() {
        q.push(format!("moviehash={}", w.hash));
    }
    q.push(format!("query={}", encode(&w.title.join(" "))));
    if let Some((s, _)) = w.episode {
        q.push(format!("season_number={s}"));
    } else if let Some(y) = w.year {
        q.push(format!("year={y}"));
    }
    format!("{}/subtitles?{}", api(), q.join("&"))
}

/// The best file that certainly belongs to this video, in the first wanted language that has one.
fn choose(found: &Value, w: &Wanted, langs: &[String]) -> Option<(i64, &'static str)> {
    let ok = |a: &Value| {
        let f = &a["feature_details"];
        if a["moviehash_match"] == true {
            return true;
        }
        let name = |k: &str| subs::title(f[k].as_str().unwrap_or(""));
        match w.episode {
            Some((s, e)) => f["season_number"] == s && f["episode_number"] == e && (name("parent_title") == w.title || w.title.is_empty()),
            None => {
                name("title") == w.title
                    && !w.title.is_empty()
                    && w.year.is_none_or(|y| f["year"].as_i64().is_some_and(|fy| (fy - y as i64).abs() <= 1))
            }
        }
    };
    let all: Vec<&Value> = found["data"].as_array()?.iter().map(|d| &d["attributes"]).filter(|a| ok(a)).collect();
    langs.iter().find_map(|l| {
        let code = subs::lang_code(l)?;
        let best = all.iter().filter(|a| a["language"].as_str().and_then(subs::lang_code) == Some(code)).max_by_key(|a| {
            let yes = |k: &str| a[k] == true;
            // Same release first, then made by people, then trusted, then popular.
            (
                yes("moviehash_match"),
                !yes("machine_translated") && !yes("ai_translated"),
                !yes("hearing_impaired"),
                yes("from_trusted"),
                a["download_count"].as_i64(),
            )
        })?;
        Some((best["files"][0]["file_id"].as_i64()?, code))
    })
}

/// Which film or episode has exactly this content: its IMDb number (the show's, for an episode), season and episode.
pub fn identify(video: &Path) -> Option<(String, Option<(u32, u32)>)> {
    let (key, h) = (key()?, hash(video).ok().filter(|h| !h.is_empty())?);
    let r = update::agent()
        .get(format!("{}/subtitles?moviehash={h}", api()))
        .header("Api-Key", &key)
        .header("Accept", "application/json")
        .call();
    same_content(&r.and_then(|mut r| r.body_mut().read_json()).ok()?)
}
fn same_content(found: &Value) -> Option<(String, Option<(u32, u32)>)> {
    let a = found["data"].as_array()?.iter().map(|d| &d["attributes"]).find(|a| a["moviehash_match"] == true)?;
    let f = &a["feature_details"];
    let tt = |v: &Value| v.as_u64().filter(|n| *n > 0).map(|n| format!("tt{n:07}"));
    let n = |k: &str| f[k].as_u64().map(|n| n as u32);
    match (n("season_number"), n("episode_number")) {
        (Some(s), Some(e)) => Some((tt(&f["parent_imdb_id"])?, Some((s, e)))),
        _ => Some((tt(&f["imdb_id"])?, None)),
    }
}

fn dir() -> PathBuf {
    crate::paths::data().join("subs")
}
/// Subtitles downloaded for this video before.
pub fn cached(video: &Path) -> Vec<subs::SubFile> {
    let key = crate::thumbs::cache_name(video);
    let all = std::fs::read_dir(dir()).into_iter().flatten().flatten().map(|e| e.path());
    all.filter_map(|p| {
        let name = crate::paths::label(&p);
        let lang = name.strip_prefix(&key)?.strip_prefix('.')?.strip_suffix(".srt")?;
        Some(subs::SubFile { lang: subs::lang_code(lang), path: p, score: 90, codepage: None })
    })
    .collect()
}

/// Find and download. Ok(None): the service has nothing for this video.
pub fn fetch(video: &Path, langs: &[String]) -> Result<Option<(PathBuf, &'static str)>, String> {
    let key = key().ok_or("no OpenSubtitles key")?;
    let base = dir().join(crate::thumbs::cache_name(video));
    let none = base.with_extension(format!("{}.none", langs.join("-")));
    if std::fs::metadata(&none).and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|a| a < RETRY)) {
        return Ok(None);
    }
    std::fs::create_dir_all(dir()).map_err(|e| e.to_string())?;
    let w = wanted(video);
    if w.title.is_empty() && w.hash.is_empty() {
        return Ok(None);
    }
    let agent = update::agent();
    let plain = |e: ureq::Error| match e {
        ureq::Error::StatusCode(401 | 403) => "OpenSubtitles did not accept the key".to_string(),
        ureq::Error::StatusCode(406 | 429) => "OpenSubtitles' daily limit is used up".to_string(),
        e => format!("OpenSubtitles can't be reached ({e})"),
    };
    let found: Value = agent
        .get(search_url(&w, langs))
        .header("Api-Key", &key)
        .header("Accept", "application/json")
        .call()
        .and_then(|mut r| r.body_mut().read_json())
        .map_err(plain)?;
    let Some((id, lang)) = choose(&found, &w, langs) else {
        std::fs::write(&none, b"").ok();
        return Ok(None);
    };
    let link: Value = agent
        .post(format!("{}/download", api()))
        .header("Api-Key", &key)
        .header("Accept", "application/json")
        .send_json(serde_json::json!({"file_id": id, "sub_format": "srt"}))
        .and_then(|mut r| r.body_mut().read_json())
        .map_err(plain)?;
    let link = link["link"].as_str().ok_or("OpenSubtitles sent no file")?;
    if !trusted(link) {
        return Err("OpenSubtitles pointed to an unknown server".into());
    }
    let mut text = Vec::new();
    agent
        .get(link)
        .call()
        .map_err(plain)?
        .body_mut()
        .with_config()
        .limit(MAX_SUB)
        .reader()
        .read_to_end(&mut text)
        .map_err(|e| e.to_string())?;
    if !text.windows(3).any(|w| w == b"-->") {
        return Err("OpenSubtitles sent something that is not a subtitle".into());
    }
    let path = PathBuf::from(format!("{}.{lang}.srt", base.display()));
    std::fs::write(&path, text).map_err(|e| e.to_string())?;
    Ok(Some((path, lang)))
}
fn trusted(link: &str) -> bool {
    if link.starts_with(&api()) {
        return true;
    }
    let host = link.strip_prefix("https://").and_then(|r| r.split(['/', '?', '#', '\\']).next()).unwrap_or("");
    [".opensubtitles.com", ".opensubtitles.org"].iter().any(|d| host.ends_with(d))
}

/// Does something playable live at this address? Used for the next episode of a stream.
pub fn playable(url: &str) -> bool {
    let Ok(r) = update::stream_agent().head(url).call() else { return false };
    let kind = r.headers().get("content-type").and_then(|v| v.to_str().ok()).unwrap_or("").to_ascii_lowercase();
    !kind.starts_with("text/") && (!kind.is_empty() || media::kind(Path::new(url.split('?').next().unwrap_or(""))).is_some())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn l(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }
    fn sub(lang: &str, id: i64, show: &str, s: i64, e: i64, extra: Value) -> Value {
        let mut a = json!({"language": lang, "download_count": 10, "files": [{"file_id": id}],
            "feature_details": {"parent_title": show, "season_number": s, "episode_number": e}});
        a.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
        json!({"attributes": a})
    }
    #[test]
    fn asks_in_the_form_the_service_wants() {
        let w = Wanted { title: l(&["night", "shift"]), episode: Some((1, 2)), hash: "00ff".into(), year: None };
        assert!(search_url(&w, &l(&["he", "en"]))
            .ends_with("/subtitles?episode_number=2&languages=en%2che&moviehash=00ff&query=night%20shift&season_number=1"));
    }
    #[test]
    fn never_takes_another_episode_or_show() {
        let w = Wanted { title: l(&["night", "shift"]), episode: Some((1, 2)), ..Wanted::default() };
        let r = json!({"data": [sub("he", 1, "Night Shift", 1, 3, json!({})), sub("he", 2, "Day Shift", 1, 2, json!({})), sub("en", 3, "Night Shift", 1, 2, json!({}))]});
        assert_eq!(choose(&r, &w, &l(&["he", "en"])), Some((3, "en")));
        assert_eq!(choose(&r, &w, &l(&["he"])), None);
    }
    #[test]
    fn prefers_the_same_release_then_people_over_machines() {
        let w = Wanted { title: l(&["night", "shift"]), episode: Some((1, 2)), ..Wanted::default() };
        let r = json!({"data": [
            sub("he", 1, "Night Shift", 1, 2, json!({"download_count": 9000, "machine_translated": true})),
            sub("he", 2, "Night Shift", 1, 2, json!({"download_count": 5})),
            sub("he", 3, "x", 0, 0, json!({"moviehash_match": true, "download_count": 1}))]});
        assert_eq!(choose(&r, &w, &l(&["he"])), Some((3, "he")));
        let r = json!({"data": [r["data"][0], r["data"][1]]});
        assert_eq!(choose(&r, &w, &l(&["he"])), Some((2, "he")));
    }
    #[test]
    fn films_need_the_right_title_and_year() {
        let w = Wanted { title: l(&["harbor"]), year: Some(2021), ..Wanted::default() };
        let film = |id: i64, t: &str, y: i64| json!({"attributes": {"language": "en", "files": [{"file_id": id}], "feature_details": {"title": t, "year": y}}});
        let r = json!({"data": [film(1, "Harbor", 1999), film(2, "Harbor Nights", 2021), film(3, "Harbor", 2021)]});
        assert_eq!(choose(&r, &w, &l(&["en"])), Some((3, "en")));
    }
    #[test]
    fn downloads_only_from_the_service() {
        assert!(trusted("https://www.opensubtitles.com/download/x.srt"));
        for bad in [
            "http://www.opensubtitles.com/x",
            "https://opensubtitles.com.evil.example/x",
            "https://evil.example/.opensubtitles.com",
            "https://a.opensubtitles.com:x@evil.example/",
            "https://evil.example\\.opensubtitles.com",
            "file:///etc/passwd",
        ] {
            assert!(!trusted(bad), "{bad}");
        }
    }
    #[test]
    fn content_names_the_film_or_the_show() {
        let r = |f: Value| json!({"data": [{"attributes": {"moviehash_match": true, "feature_details": f}}]});
        assert_eq!(same_content(&r(json!({"imdb_id": 73195}))), Some(("tt0073195".into(), None)));
        let e = json!({"imdb_id": 1, "parent_imdb_id": 303461, "season_number": 1, "episode_number": 2});
        assert_eq!(same_content(&r(e)), Some(("tt0303461".into(), Some((1, 2)))));
        assert_eq!(same_content(&json!({"data": [{"attributes": {"feature_details": {"imdb_id": 5}}}]})), None);
    }
    #[test]
    fn fingerprint() {
        let p = std::env::temp_dir().join(format!("jfp-hash-{}", std::process::id()));
        let mut d = vec![0u8; 200_000];
        (d[0], d[199_992]) = (5, 7);
        std::fs::write(&p, d).unwrap();
        assert_eq!(hash(&p).unwrap(), format!("{:016x}", 200_000 + 12));
        std::fs::remove_file(p).unwrap();
    }
}
