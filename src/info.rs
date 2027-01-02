//! What is this film or episode: story, cast, tropes. Shows come from TVmaze, films from Wikidata and Wikipedia,
//! tropes from All The Tropes. All are free to ask without an account. Used only after the person said yes.
use crate::{episodes, online, paths, subs, update};
use image::RgbImage;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Sender};
use std::time::Duration;

/// How long "unknown" is believed, and how long a found page is, before asking again.
const RETRY: Duration = Duration::from_secs(7 * 24 * 3600);
const FRESH: Duration = Duration::from_secs(90 * 24 * 3600);
const MAX_PHOTO: u64 = 2 * 1024 * 1024;

#[derive(Serialize, Deserialize, Clone, Default, Debug, PartialEq)]
#[serde(default)]
pub struct Info {
    /// "tvmaze:180" or "wikidata:Q189505".
    pub id: String,
    pub title: String,
    pub year: Option<u32>,
    pub genres: Vec<String>,
    pub rating: Option<f64>,
    pub minutes: Option<u32>,
    pub story: String,
    /// Director of a film, creator of a show.
    pub by: Vec<String>,
    pub cast: Vec<Person>,
    pub episode: Option<Episode>,
    pub imdb: Option<String>,
    /// Where the text comes from.
    pub page: String,
    /// What it is about, and where it happens.
    pub themes: Vec<String>,
    pub places: Vec<String>,
    /// The work's page on TV Tropes, when Wikidata knows it.
    pub tvtropes: Option<String>,
    pub poster: Option<String>,
}
#[derive(Serialize, Deserialize, Clone, Default, Debug, PartialEq)]
#[serde(default)]
pub struct Person {
    pub id: String,
    pub name: String,
    pub role: String,
    pub photo: Option<String>,
}
#[derive(Serialize, Deserialize, Clone, Default, Debug, PartialEq)]
#[serde(default)]
pub struct Episode {
    pub season: u32,
    pub number: u32,
    pub title: String,
    pub story: String,
    pub guests: Vec<Person>,
}
/// Something this file could be.
#[derive(Clone, Debug, PartialEq)]
pub struct Match {
    pub id: String,
    pub title: String,
    pub sub: String,
}
#[derive(Serialize, Deserialize, Clone, Default, Debug, PartialEq)]
pub struct Tropes {
    pub page: String,
    pub items: Vec<Trope>,
}
#[derive(Serialize, Deserialize, Clone, Default, Debug, PartialEq)]
pub struct Trope {
    pub name: String,
    pub page: String,
    /// How this work uses it. Full of spoilers.
    pub example: String,
}
impl Info {
    pub fn is_film(&self) -> bool {
        self.id.starts_with("wikidata:")
    }
    /// "Night Shift · S1 E2 · The Long Way", "Harbor (2021)".
    pub fn headline(&self) -> String {
        match (&self.episode, self.year) {
            (Some(e), _) if e.title.is_empty() => format!("{} · S{} E{}", self.title, e.season, e.number),
            (Some(e), _) => format!("{} · S{} E{} · {}", self.title, e.season, e.number, e.title),
            (None, Some(y)) => format!("{} ({y})", self.title),
            _ => self.title.clone(),
        }
    }
    /// The story of what is playing: the episode's own, or the whole work's.
    pub fn plot(&self) -> &str {
        self.episode.as_ref().map(|e| e.story.as_str()).filter(|s| !s.is_empty()).unwrap_or(&self.story)
    }
    /// Guests of this episode last: the regulars are who people look for.
    pub fn people(&self) -> impl Iterator<Item = &Person> {
        self.cast.iter().chain(self.episode.iter().flat_map(|e| e.guests.iter()))
    }
}

// ---- what the file says about itself -------------------------------------------------------------------------------

#[derive(Clone, Debug, Default, PartialEq)]
struct Ask {
    title: Vec<String>,
    year: Option<u32>,
    episode: Option<(u32, u32)>,
    imdb: Option<String>,
    minutes: Option<f64>,
}
fn year_like(w: &str) -> Option<u32> {
    (w.len() == 4).then(|| w.parse().ok()).flatten().filter(|y| (1900..=2100).contains(y))
}
fn ask(p: &Path) -> Ask {
    let stem = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let t = subs::tokens(&stem);
    let end = t.iter().position(|w| subs::is_quality_tag(w)).unwrap_or(t.len());
    // The last year counts: "Blade Runner 2049 (2017)".
    let at = (1..end).rev().find(|i| year_like(&t[*i]).is_some());
    let year = at.and_then(|i| year_like(&t[i]));
    match episodes::id(p) {
        Some(e) => {
            let mut title = e.show;
            let year = title.iter().skip(1).rev().find_map(|w| year_like(w)).or(year);
            title.retain(|w| year.is_none_or(|y| *w != y.to_string()));
            Ask { title, year, episode: Some((e.season, e.episode)), ..Ask::default() }
        }
        None => Ask { title: t[..at.unwrap_or(end)].to_vec(), year, ..Ask::default() },
    }
}
/// The name alone says what it is. "Holiday in Rome.mp4" does not, and is nobody else's business.
pub fn telling(p: &Path) -> bool {
    let a = ask(p);
    !a.title.is_empty() && (a.year.is_some() || a.episode.is_some()) || written_id(p).is_some()
}
fn find_id(s: &str) -> Option<String> {
    s.match_indices("tt").find_map(|(i, _)| {
        let digits: String = s[i + 2..].chars().take_while(|c| c.is_ascii_digit()).collect();
        let before = s[..i].chars().last().is_none_or(|c| !c.is_alphanumeric());
        (before && (7..=9).contains(&digits.len())).then(|| format!("tt{digits}"))
    })
}
/// An IMDb number someone put there on purpose: in the name, the folder, or the .nfo of a media library.
fn written_id(p: &Path) -> Option<String> {
    let episode = episodes::id(p).is_some();
    let dir = p.parent();
    let up = if episode { dir.and_then(Path::parent) } else { None };
    let named = |p: Option<&Path>| p.and_then(|p| find_id(&paths::label(p)));
    let read = |p: PathBuf| {
        use std::io::Read;
        let mut s = Vec::new();
        std::fs::File::open(p).ok()?.take(128 * 1024).read_to_end(&mut s).ok()?;
        find_id(&String::from_utf8_lossy(&s))
    };
    if episode {
        // The file's own number would be the episode's; the show's is on its folder.
        return named(dir).or_else(|| named(up)).or_else(|| [dir, up].into_iter().flatten().find_map(|d| read(d.join("tvshow.nfo"))));
    }
    named(Some(p)).or_else(|| named(dir)).or_else(|| read(p.with_extension("nfo"))).or_else(|| read(dir?.join("movie.nfo")))
}
/// Letters and digits that matter when two titles are compared: no case, accents, punctuation, "and" or leading "the".
fn plain(words: &[String]) -> String {
    let fold = |c: char| match c {
        'à'..='å' | 'ā' | 'ă' | 'ą' => 'a',
        'ç' | 'ć' | 'č' => 'c',
        'è'..='ë' | 'ē' | 'ę' | 'ě' => 'e',
        'ì'..='ï' | 'ī' | 'ı' => 'i',
        'ñ' | 'ń' | 'ň' => 'n',
        'ò'..='ö' | 'ø' | 'ō' | 'ő' => 'o',
        'ù'..='ü' | 'ū' | 'ů' | 'ű' => 'u',
        'ý' | 'ÿ' => 'y',
        'š' | 'ś' | 'ş' => 's',
        'ž' | 'ź' | 'ż' => 'z',
        c => c,
    };
    let w: Vec<&String> = words.iter().filter(|w| *w != "and").collect();
    let skip = usize::from(w.len() > 1 && w[0] == "the");
    w[skip..].iter().flat_map(|w| w.chars()).map(fold).collect()
}
fn same(name: &str, title: &[String]) -> bool {
    let (a, b) = (plain(&subs::tokens(name)), plain(title));
    !a.is_empty() && a == b
}

// ---- asking --------------------------------------------------------------------------------------------------------

#[derive(Clone, Copy)]
enum Site {
    Tvmaze,
    Wikidata,
    Wikipedia,
    Tropes,
}
fn base(s: Site) -> String {
    // Tests point this at a local stand-in. Release builds have no such switch.
    #[cfg(debug_assertions)]
    if let Ok(u) = std::env::var("JFP_TEST_INFO") {
        return match s {
            Site::Tvmaze => format!("{u}/tvmaze"),
            Site::Wikidata => format!("{u}/wikidata?"),
            Site::Wikipedia => format!("{u}/wikipedia?"),
            Site::Tropes => format!("{u}/tropes?"),
        };
    }
    match s {
        Site::Tvmaze => "https://api.tvmaze.com",
        Site::Wikidata => "https://www.wikidata.org/w/api.php?format=json&formatversion=2&",
        Site::Wikipedia => "https://en.wikipedia.org/w/api.php?format=json&formatversion=2&",
        Site::Tropes => "https://allthetropes.org/w/api.php?format=json&formatversion=2&",
    }
    .into()
}
/// The trope wiki shows some networks a "prove you are human" page. That is its choice: JFP stops asking until it starts again.
static TROPES_SHUT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub const SHUT: &str = "All The Tropes doesn't let apps in from this network";

/// Ok(None): the site answered that it has no such thing.
fn get(site: Site, rest: &str) -> Result<Option<Value>, String> {
    use std::sync::atomic::Ordering::Relaxed;
    if matches!(site, Site::Tropes) && TROPES_SHUT.load(Relaxed) {
        return Err(crate::lang::tr(SHUT).into());
    }
    let url = format!("{}{rest}", base(site));
    let host = url.split('/').nth(2).unwrap_or("").to_string();
    match update::agent().get(&url).header("Accept", "application/json").call().and_then(|mut r| r.body_mut().read_json()) {
        Ok(v) => Ok(Some(v)),
        Err(ureq::Error::StatusCode(404)) => Ok(None),
        Err(ureq::Error::StatusCode(403)) if matches!(site, Site::Tropes) => {
            TROPES_SHUT.store(true, Relaxed);
            Err(crate::lang::tr(SHUT).into())
        }
        Err(ureq::Error::StatusCode(429)) => Err(crate::lang::trf("{} is busy, try again in a minute", &[&host])),
        Err(e) => {
            crate::log(&format!("{host}: {e}"));
            Err(crate::lang::trf("No answer from {}. Is the internet on?", &[&host]))
        }
    }
}
fn text(v: &Value) -> String {
    v.as_str().unwrap_or("").trim().to_string()
}
fn year_of(v: &Value) -> Option<u32> {
    v.as_str()?.trim_start_matches('+').get(..4)?.parse().ok()
}
/// Plain words from a snippet of HTML.
fn unhtml(s: &str) -> String {
    let (mut out, mut tag) = (String::with_capacity(s.len()), false);
    for c in s.chars() {
        match c {
            '<' => tag = true,
            '>' if tag => {
                tag = false;
                out.push(' ');
            }
            c if !tag => out.push(c),
            _ => {}
        }
    }
    for (a, b) in [("&nbsp;", " "), ("&quot;", "\""), ("&#39;", "'"), ("&#039;", "'"), ("&lt;", "<"), ("&gt;", ">"), ("&amp;", "&")] {
        out = out.replace(a, b);
    }
    let out = out.split_whitespace().collect::<Vec<_>>().join(" ");
    [" .", " ,", " !", " ?", " ;", " :"].iter().fold(out, |s, p| s.replace(p, &p[1..]))
}

// ---- shows: TVmaze -------------------------------------------------------------------------------------------------

fn show_match(s: &Value) -> Match {
    let net = [&s["network"]["name"], &s["webChannel"]["name"]].iter().find_map(|v| v.as_str()).unwrap_or("").to_string();
    let year = year_of(&s["premiered"]).map(|y| y.to_string()).unwrap_or_default();
    Match {
        id: format!("tvmaze:{}", s["id"]),
        title: text(&s["name"]),
        sub: [year, net].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", "),
    }
}
/// The one show this certainly is, among the answers.
fn sure_show<'a>(found: &'a [Value], a: &Ask) -> Option<&'a Value> {
    let (country, title) = match a.title.split_last() {
        Some((l, rest)) if !rest.is_empty() && matches!(l.as_str(), "us" | "uk" | "au" | "ca" | "nz") => {
            (Some(if l == "uk" { "GB".to_string() } else { l.to_uppercase() }), rest)
        }
        _ => (None, &a.title[..]),
    };
    let here = |s: &Value| {
        let code = [&s["network"]["country"]["code"], &s["webChannel"]["country"]["code"]]
            .iter()
            .find_map(|c| c.as_str())
            .unwrap_or("")
            .to_string();
        country.as_ref().is_none_or(|c| *c == code)
    };
    let titled = |t: &[String]| found.iter().filter(|s| same(s["name"].as_str().unwrap_or(""), t)).collect::<Vec<_>>();
    let mut exact = titled(&a.title);
    if exact.is_empty() {
        exact = titled(title).into_iter().filter(|s| here(s)).collect();
    }
    // The year in an episode's name is often the episode's own, so it only decides between shows of one name.
    if let (true, Some(y)) = (exact.len() > 1, a.year) {
        exact.retain(|s| year_of(&s["premiered"]).is_some_and(|p| p.abs_diff(y) <= 1));
    }
    (exact.len() == 1).then(|| exact[0])
}
fn person(c: &Value) -> Person {
    let p = &c["person"];
    Person {
        id: format!("tvmaze:{}", p["id"]),
        name: text(&p["name"]),
        role: if c["self"] == true { "Self".into() } else { text(&c["character"]["name"]) },
        photo: [&p["image"]["medium"], &c["character"]["image"]["medium"]].iter().find_map(|v| v.as_str()).map(String::from),
    }
}
/// A person who plays several parts is listed once.
fn cast(list: &Value, max: usize) -> Vec<Person> {
    let mut out: Vec<Person> = Vec::new();
    for p in list.as_array().into_iter().flatten().map(person).filter(|p| !p.name.is_empty()) {
        match out.iter().position(|o| o.id == p.id) {
            Some(i) if !out[i].role.contains(&p.role) => out[i].role = format!("{}, {}", out[i].role, p.role),
            None if out.len() < max => out.push(p),
            _ => {}
        }
    }
    out
}
fn show_info(s: &Value) -> Info {
    let by = s["_embedded"]["crew"].as_array().into_iter().flatten().filter(|c| c["type"] == "Creator").map(|c| text(&c["person"]["name"]));
    Info {
        id: format!("tvmaze:{}", s["id"]),
        title: text(&s["name"]),
        poster: s["image"]["medium"].as_str().map(String::from),
        year: year_of(&s["premiered"]),
        genres: s["genres"].as_array().into_iter().flatten().map(text).take(3).collect(),
        rating: s["rating"]["average"].as_f64(),
        minutes: [&s["averageRuntime"], &s["runtime"]].iter().find_map(|v| v.as_u64()).map(|m| m as u32),
        story: unhtml(s["summary"].as_str().unwrap_or("")),
        by: by.take(3).collect(),
        cast: cast(&s["_embedded"]["cast"], 14),
        episode: None,
        imdb: s["externals"]["imdb"].as_str().map(String::from),
        page: text(&s["url"]),
        ..Info::default()
    }
}
fn fetch_show(id: &str, episode: Option<(u32, u32)>) -> Result<Option<Info>, String> {
    let Some(s) = get(Site::Tvmaze, &format!("/shows/{id}?embed[]=cast&embed[]=crew"))? else { return Ok(None) };
    let mut i = show_info(&s);
    if let Some(x) = i.imdb.as_deref().and_then(extras) {
        (i.themes, i.places, i.tvtropes) = (x.themes, x.places, x.tvtropes);
    }
    if let Some((season, number)) = episode {
        let mut ep = Episode { season, number, ..Episode::default() };
        if let Some(e) = get(Site::Tvmaze, &format!("/shows/{id}/episodebynumber?season={season}&number={number}"))? {
            ep.title = text(&e["name"]);
            ep.story = unhtml(e["summary"].as_str().unwrap_or(""));
            i.minutes = e["runtime"].as_u64().map(|m| m as u32).or(i.minutes);
            // Nice to have: an episode without this is still an answer.
            let guests = get(Site::Tvmaze, &format!("/episodes/{}/guestcast", e["id"])).ok().flatten().unwrap_or_default();
            ep.guests = cast(&guests, 6).into_iter().filter(|g| i.cast.iter().all(|c| c.id != g.id)).collect();
        }
        i.episode = Some(ep);
    }
    Ok(Some(i))
}

// ---- films: Wikidata and Wikipedia ---------------------------------------------------------------------------------

/// Film, animated film, animated feature film, television film, short film.
const FILM: &str = "haswbstatement:P31=Q11424|P31=Q202866|P31=Q29168811|P31=Q506240|P31=Q24862";

fn search(site: Site, q: &str, max: usize) -> Result<Vec<String>, String> {
    let v = get(site, &format!("action=query&list=search&srlimit={max}&srsearch={}", online::encode(q)))?.unwrap_or_default();
    Ok(v["query"]["search"].as_array().into_iter().flatten().map(|r| text(&r["title"])).collect())
}
fn entities(ids: &[String], props: &str) -> Result<Vec<Value>, String> {
    let mut out = Vec::new();
    for part in ids.chunks(50) {
        let rest = format!("action=wbgetentities&languages=en%7Cmul&props={}&ids={}", props.replace('|', "%7C"), part.join("%7C"));
        let v = get(Site::Wikidata, &rest)?.unwrap_or_default();
        // In the order asked, which is the order of relevance.
        out.extend(part.iter().map(|i| v["entities"][i].clone()).filter(|e| e["id"].is_string()));
    }
    Ok(out)
}
fn label(e: &Value) -> String {
    ["en", "mul"].iter().map(|l| text(&e["labels"][l]["value"])).find(|s| !s.is_empty()).unwrap_or_default()
}
/// The values of a property, without withdrawn ones.
fn claims<'a>(e: &'a Value, p: &str) -> impl Iterator<Item = &'a Value> + 'a {
    e["claims"][p].as_array().into_iter().flatten().filter(|c| c["rank"] != "deprecated")
}
fn value(c: &Value) -> &Value {
    &c["mainsnak"]["datavalue"]["value"]
}
fn film_year(e: &Value) -> Option<u32> {
    claims(e, "P577").filter_map(|c| year_of(&value(c)["time"])).min()
}
fn film_minutes(e: &Value) -> Option<f64> {
    claims(e, "P2047").find_map(|c| value(c)["amount"].as_str()?.trim_start_matches('+').parse().ok())
}
fn titled(e: &Value, a: &Ask) -> bool {
    let other = e["aliases"]["en"].as_array().into_iter().flatten().map(|v| text(&v["value"]));
    let original = claims(e, "P1476").map(|c| text(&value(c)["text"]));
    std::iter::once(label(e)).chain(other).chain(original).any(|n| same(&n, &a.title))
}
/// The one film this certainly is: right title, and the year or the length agrees.
fn sure_film<'a>(found: &'a [Value], a: &Ask) -> Option<&'a Value> {
    let exact: Vec<&Value> = found.iter().filter(|e| titled(e, a)).collect();
    let off = |e: &Value| match (a.minutes, film_minutes(e)) {
        (Some(a), Some(b)) => (a - b).abs(),
        _ => 999.0,
    };
    match a.year {
        Some(y) => {
            let near = exact.iter().filter(|e| film_year(e).is_some_and(|f| f.abs_diff(y) <= 1));
            near.min_by_key(|e| (film_year(e).map_or(9, |f| f.abs_diff(y)), off(e) as u32)).copied()
        }
        None => {
            let best = exact.iter().min_by(|a, b| off(a).total_cmp(&off(b)))?;
            (off(best) <= 4.0 || exact.len() == 1 && off(best) == 999.0).then_some(*best)
        }
    }
}
fn film_match(e: &Value) -> Match {
    let desc = text(&e["descriptions"]["en"]["value"]);
    let year = film_year(e).map(|y| y.to_string()).unwrap_or_default();
    let sub = if desc.contains(&year) && !desc.is_empty() { desc } else { [year, desc].join(" ").trim().to_string() };
    Match { id: format!("wikidata:{}", text(&e["id"])), title: label(e), sub }
}
/// The names behind a property's items.
fn named(e: &Value, p: &str, max: usize, names: &BTreeMap<String, String>) -> Vec<String> {
    let name = |c: &Value| names.get(value(c)["id"].as_str().unwrap_or("")).cloned().unwrap_or_default();
    claims(e, p).map(name).filter(|s| !s.is_empty()).take(max).collect()
}
/// Main subject and narrative motif.
fn themes(e: &Value, names: &BTreeMap<String, String>) -> Vec<String> {
    let mut v = named(e, "P921", 6, names);
    v.extend(named(e, "P6962", 6, names));
    v.dedup();
    v
}
/// The names of every item these properties point to, and of the roles people play.
fn names_of(e: &Value, props: &[&str]) -> Result<BTreeMap<String, String>, String> {
    let mut ids: Vec<String> = Vec::new();
    for p in props {
        for c in claims(e, p).take(14) {
            let roles = c["qualifiers"]["P453"].as_array().into_iter().flatten().map(|s| &s["datavalue"]["value"]["id"]);
            ids.extend(std::iter::once(&value(c)["id"]).chain(roles).filter_map(|v| v.as_str()).map(String::from));
        }
    }
    ids.sort();
    ids.dedup();
    Ok(entities(&ids, "labels")?.iter().map(|e| (text(&e["id"]), label(e))).collect())
}
/// What Wikidata adds to a show. Nice to have, so a failure only leaves it out.
fn extras(imdb: &str) -> Option<Info> {
    let f = file(&format!("extras|{imdb}")).with_extension("json");
    read(&f, FRESH).or_else(|| {
        let q = search(Site::Wikidata, &format!("haswbstatement:P345={imdb}"), 1).ok()?;
        let e = entities(&q, "claims").ok()?.pop().unwrap_or_default();
        let n = names_of(&e, &["P921", "P6962", "P840"]).ok()?;
        let i = Info { themes: themes(&e, &n), places: named(&e, "P840", 4, &n), tvtropes: tvtropes(&e), ..Info::default() };
        write(&f, &i);
        Some(i)
    })
}
fn film_info(e: &Value, names: &BTreeMap<String, String>) -> Info {
    let name = |v: &Value| names.get(v["id"].as_str().unwrap_or("")).cloned().unwrap_or_default();
    let cast = claims(e, "P161").map(|c| {
        let q = &c["qualifiers"];
        let played = q["P453"].as_array().into_iter().flatten().map(|s| name(&s["datavalue"]["value"]));
        let called = q["P4633"].as_array().into_iter().flatten().map(|s| text(&s["datavalue"]["value"]));
        Person {
            id: format!("wikidata:{}", text(&value(c)["id"])),
            name: name(value(c)),
            role: played.chain(called).find(|r| !r.is_empty()).unwrap_or_default(),
            photo: None,
        }
    });
    let genre = |g: String| {
        let g = g.trim_end_matches(" film").to_string();
        g.chars().next().map(|c| c.to_uppercase().chain(g.chars().skip(1)).collect()).unwrap_or_default()
    };
    Info {
        id: format!("wikidata:{}", text(&e["id"])),
        title: label(e),
        year: film_year(e),
        genres: named(e, "P136", 3, names).into_iter().map(genre).collect(),
        rating: None,
        minutes: film_minutes(e).map(|m| m as u32),
        story: String::new(),
        by: named(e, "P57", 3, names),
        cast: cast.filter(|p| !p.name.is_empty()).take(14).collect(),
        episode: None,
        imdb: claims(e, "P345").find_map(|c| value(c).as_str()).map(String::from),
        page: format!("https://www.wikidata.org/wiki/{}", text(&e["id"])),
        themes: themes(e, names),
        places: named(e, "P840", 4, names),
        tvtropes: tvtropes(e),
        poster: commons_file(e, "P3383"),
    }
}
fn tvtropes(e: &Value) -> Option<String> {
    let id = claims(e, "P6839").find_map(|c| value(c).as_str())?;
    let ok = id.bytes().all(|b| b.is_ascii_alphanumeric() || b"/_-.".contains(&b));
    ok.then(|| format!("https://tvtropes.org/pmwiki/pmwiki.php/{id}"))
}
fn fetch_film(id: &str) -> Result<Option<Info>, String> {
    let Some(e) = entities(&[id.to_string()], "labels|claims|sitelinks")?.pop() else { return Ok(None) };
    let names = names_of(&e, &["P57", "P136", "P161", "P921", "P6962", "P840"])?;
    let mut i = film_info(&e, &names);
    if let Some(t) = e["sitelinks"]["enwiki"]["title"].as_str() {
        let rest = format!("action=query&prop=extracts&exintro=1&explaintext=1&redirects=1&titles={}", online::encode(t));
        if let Some(v) = get(Site::Wikipedia, &rest)? {
            i.story = text(&v["query"]["pages"][0]["extract"]).split_whitespace().collect::<Vec<_>>().join(" ");
            i.page = format!("https://en.wikipedia.org/wiki/{}", online::encode(&t.replace(' ', "_")));
        }
    }
    Ok(Some(i))
}

// ---- putting it together -------------------------------------------------------------------------------------------

/// Why there is no answer.
#[derive(Debug, Clone, PartialEq)]
pub enum Why {
    /// Nothing certain, but these are close.
    Unsure(Vec<Match>),
    Offline(String),
}
impl From<String> for Why {
    fn from(s: String) -> Why {
        Why::Offline(s)
    }
}
/// Films and shows with a similar name, for "not this one?".
fn matches(a: &Ask) -> Result<Vec<Match>, String> {
    let q = a.title.join(" ");
    if q.is_empty() {
        return Ok(vec![]);
    }
    let shows = || -> Result<Vec<Match>, String> {
        let v = get(Site::Tvmaze, &format!("/search/shows?q={}", online::encode(&q)))?.unwrap_or_default();
        Ok(v.as_array().into_iter().flatten().map(|r| show_match(&r["show"])).collect())
    };
    let films = || -> Result<Vec<Match>, String> {
        let ids = search(Site::Wikidata, &format!("{q} {FILM}"), 8)?;
        Ok(entities(&ids, "labels|claims|descriptions")?.iter().map(film_match).filter(|m| !m.title.is_empty()).collect())
    };
    if a.episode.is_some() {
        return shows();
    }
    let mut v = films()?;
    v.extend(shows().unwrap_or_default().into_iter().take(4));
    Ok(v)
}
fn by_imdb(tt: &str, episode: Option<(u32, u32)>) -> Result<Option<Info>, String> {
    if episode.is_some() {
        let Some(s) = get(Site::Tvmaze, &format!("/lookup/shows?imdb={tt}"))? else { return Ok(None) };
        return fetch_show(&s["id"].to_string(), episode);
    }
    match search(Site::Wikidata, &format!("haswbstatement:P345={tt}"), 1)?.first() {
        Some(q) => fetch_film(q),
        None => Ok(None),
    }
}
fn by_id(id: &str, episode: Option<(u32, u32)>) -> Result<Option<Info>, String> {
    match id.split_once(':') {
        Some(("tvmaze", n)) if n.bytes().all(|b| b.is_ascii_digit()) => fetch_show(n, episode),
        Some(("wikidata", q)) if q.starts_with('Q') => fetch_film(q),
        _ => Ok(None),
    }
}
fn identify(p: &Path, minutes: f64, fingerprint: bool) -> Result<Info, Why> {
    let mut a = ask(p);
    a.minutes = (minutes > 0.0).then_some(minutes);
    a.imdb = written_id(p);
    if let Some(id) = choices().get(&choice_key(&a)) {
        if let Some(i) = by_id(id, a.episode)? {
            return Ok(i);
        }
    }
    if a.imdb.is_none() && fingerprint {
        // A renamed file still has the same content.
        if let Some((tt, ep)) = online::identify(p) {
            a.imdb = Some(tt);
            a.episode = ep.or(a.episode);
        }
    }
    if let Some(tt) = &a.imdb {
        if let Some(i) = by_imdb(tt, a.episode)? {
            return Ok(i);
        }
    }
    if a.title.is_empty() {
        return Err(Why::Unsure(vec![]));
    }
    let q = a.title.join(" ");
    let sure = if a.episode.is_some() {
        let v = get(Site::Tvmaze, &format!("/search/shows?q={}", online::encode(&q)))?.unwrap_or_default();
        let found: Vec<Value> = v.as_array().into_iter().flatten().map(|r| r["show"].clone()).collect();
        match sure_show(&found, &a) {
            Some(s) => fetch_show(&s["id"].to_string(), a.episode)?,
            None => None,
        }
    } else {
        let ids = search(Site::Wikidata, &format!("{q} {FILM}"), 10)?;
        let found = entities(&ids, "labels|aliases|claims")?;
        match sure_film(&found, &a) {
            Some(e) => fetch_film(e["id"].as_str().unwrap_or(""))?,
            None => None,
        }
    };
    match sure {
        Some(i) => Ok(i),
        None => Err(Why::Unsure(matches(&a)?)),
    }
}
/// Other things this person was in.
fn credits(id: &str) -> Result<Vec<Match>, String> {
    let mut out: Vec<Match> = Vec::new();
    match id.split_once(':') {
        Some(("tvmaze", n)) => {
            let v = get(Site::Tvmaze, &format!("/people/{n}/castcredits?embed=show"))?.unwrap_or_default();
            let mut shows: Vec<&Value> = v.as_array().into_iter().flatten().map(|c| &c["_embedded"]["show"]).collect();
            shows.sort_by_key(|s| std::cmp::Reverse(s["weight"].as_i64()));
            out.extend(shows.into_iter().map(show_match));
        }
        Some(("wikidata", q)) => {
            let ids = search(Site::Wikidata, &format!("haswbstatement:P161={q}"), 14)?;
            out.extend(entities(&ids, "labels|claims")?.iter().map(film_match));
        }
        _ => {}
    }
    let mut seen = std::collections::HashSet::new();
    out.retain(|m| !m.title.is_empty() && seen.insert(m.id.clone()));
    out.truncate(12);
    Ok(out)
}

// ---- tropes: All The Tropes ----------------------------------------------------------------------------------------

/// Wiki text to plain words.
fn unwiki(s: &str) -> String {
    let (mut out, mut i) = (String::new(), 0);
    let b = s.as_bytes();
    let to = |from: usize, end: &str| s[from..].find(end).map(|n| from + n);
    while i < b.len() {
        let rest = &s[i..];
        if rest.starts_with("[[") {
            if let Some(e) = to(i, "]]") {
                let inner = &s[i + 2..e];
                if !["File:", "Image:", "Category:"].iter().any(|p| inner.starts_with(p)) {
                    out.push_str(inner.rsplit('|').next().unwrap_or(""));
                }
                i = e + 2;
                continue;
            }
        } else if rest.starts_with("{{") {
            if let Some(e) = to(i, "}}") {
                // Only a few templates hold words that belong to the sentence.
                let inner = &s[i + 2..e];
                if let Some((n, t)) = inner.split_once('|') {
                    if ["spoiler", "color", "smallcaps"].contains(&n.trim().to_lowercase().as_str()) {
                        out.push_str(t.rsplit('|').next().unwrap_or(""));
                    }
                }
                i = e + 2;
                continue;
            }
        } else if rest.starts_with("<!--") {
            i = to(i, "-->").map_or(b.len(), |e| e + 3);
            continue;
        } else if rest.starts_with("<ref") {
            let close = to(i, ">").unwrap_or(b.len() - 1);
            i = if s[..close].ends_with('/') { close + 1 } else { to(i, "</ref>").map_or(close + 1, |e| e + 6) };
            continue;
        } else if rest.starts_with("[http") {
            if let Some(e) = to(i, "]") {
                out.push_str(s[i + 1..e].split_once(' ').map_or("", |x| x.1));
                i = e + 1;
                continue;
            }
        } else if rest.starts_with("''") {
            i += rest.bytes().take_while(|c| *c == b'\'').count().min(5);
            continue;
        }
        let c = rest.chars().next().unwrap_or(' ');
        out.push(c);
        i += c.len_utf8();
    }
    unhtml(&out)
}
/// The list on a work's page: "* [[Trope]]: how it is used", with lines of detail below it.
fn trope_list(page: &str) -> Vec<Trope> {
    let mut out: Vec<Trope> = Vec::new();
    for l in page.lines() {
        let depth = l.bytes().take_while(|b| *b == b'*').count();
        let body = l[depth..].trim();
        if depth == 0 || body.is_empty() {
            continue;
        }
        if depth > 1 {
            if let Some(t) = out.last_mut() {
                t.example = format!("{} {}", t.example, unwiki(body)).trim().to_string();
            }
            continue;
        }
        let body = body.trim_start_matches('\'');
        let Some((link, rest)) = body.strip_prefix("[[").and_then(|b| b.split_once("]]")) else { continue };
        let (to, name) = link.split_once('|').unwrap_or((link, link));
        let to = to.trim_start_matches(':').split('#').next().unwrap_or("").trim();
        if to.is_empty() || ["File:", "Image:", "Category:"].iter().any(|p| to.starts_with(p)) {
            continue;
        }
        let name = unwiki(name).split(" (").next().unwrap_or("").trim().to_string();
        let example = unwiki(rest.trim_start_matches(['\'', ':', ' ', '-', '–']));
        out.push(Trope { name, page: to.into(), example });
    }
    out
}
fn pages(titles: &[String]) -> Result<Vec<(String, String)>, String> {
    let t = titles.iter().map(|t| online::encode(t)).collect::<Vec<_>>().join("%7C");
    let v =
        get(Site::Tropes, &format!("action=query&prop=revisions&rvprop=content&rvslots=main&redirects=1&titles={t}"))?.unwrap_or_default();
    let all = v["query"]["pages"].as_array().into_iter().flatten();
    Ok(all.map(|p| (text(&p["title"]), text(&p["revisions"][0]["slots"]["main"]["content"]))).filter(|p| !p.1.is_empty()).collect())
}
/// The page is about this work and not about another one with its name.
fn about(page: &str, i: &Info) -> bool {
    let family = i.by.iter().chain(i.cast.iter().take(8).map(|p| &p.name)).filter_map(|n| n.split_whitespace().last());
    i.year.is_some_and(|y| page.contains(&y.to_string())) || family.filter(|n| n.len() > 3).any(|n| page.contains(n))
}
fn tropes(i: &Info) -> Result<Tropes, String> {
    let t = &i.title;
    let mut names = vec![t.clone()];
    if i.is_film() {
        names.push(format!("{t} (film)"));
        names.extend(i.year.map(|y| format!("{t} ({y} film)")));
    } else {
        names.extend(["TV series", "TV", "series", "anime", "animation"].map(|k| format!("{t} ({k})")));
    }
    let best = |p: Vec<(String, String)>| {
        let list = p.into_iter().filter(|(_, s)| about(s, i)).map(|(n, s)| (n, trope_list(&s)));
        list.filter(|(_, l)| l.len() >= 3).max_by_key(|(_, l)| l.len())
    };
    let mut found = best(pages(&names)?);
    if found.is_none() {
        let near: Vec<String> = search(Site::Tropes, &format!("intitle:\"{t}\""), 8)?;
        let near: Vec<String> =
            near.into_iter().filter(|n| !n.contains('/') && same(n.split(" (").next().unwrap_or(""), &subs::tokens(t))).collect();
        if !near.is_empty() {
            found = best(pages(&near)?);
        }
    }
    Ok(found.map_or(Tropes::default(), |(n, items)| Tropes {
        page: format!("https://allthetropes.org/wiki/{}", online::encode(&n.replace(' ', "_"))),
        items,
    }))
}
/// What a trope means, in a sentence or two.
fn meaning(page: &str) -> Result<String, String> {
    let found = pages(&[format!("{page}/Laconic"), page.to_string()])?;
    let words = |laconic: bool| {
        let p = &found.iter().find(|p| p.0.ends_with("/Laconic") == laconic)?.1;
        // The first real paragraph: no template, heading, quote, list or picture.
        let plain = p.split("\n").map(str::trim).filter(|l| !l.is_empty() && !l.starts_with(['{', '=', ':', '*', '|', '}', '<', '#', '_']));
        plain.map(unwiki).find(|l| l.len() > if laconic { 8 } else { 40 })
    };
    Ok(words(true).or_else(|| words(false)).unwrap_or_default())
}

// ---- cache and worker ----------------------------------------------------------------------------------------------

fn dir() -> PathBuf {
    paths::data().join("info")
}
fn file(key: &str) -> PathBuf {
    use sha2::{Digest, Sha256};
    dir().join(update::hex(&Sha256::digest(key.as_bytes())[..12]))
}
fn key(p: &Path) -> String {
    let a = ask(p);
    if a.title.is_empty() || (a.year.is_none() && a.episode.is_none()) {
        return format!("1|{}", p.display());
    }
    format!("1|{}|{:?}|{:?}", plain(&a.title), a.year, a.episode)
}
fn read<T: for<'a> Deserialize<'a>>(f: &Path, age: Duration) -> Option<T> {
    let old = std::fs::metadata(f).ok()?.modified().ok()?.elapsed().unwrap_or_default() > age;
    (!old).then(|| serde_json::from_slice(&std::fs::read(f).ok()?).ok()).flatten()
}
fn write(f: &Path, v: &impl Serialize) {
    std::fs::create_dir_all(dir()).ok();
    if let Ok(b) = serde_json::to_vec(v) {
        std::fs::write(f, b).ok();
    }
}
/// What is already known about a file, without asking anyone.
pub fn cached(p: &Path) -> Option<Info> {
    kept(p, FRESH * 4)
}
/// An answer on disk, unless the person has picked another show or film for this name since.
fn kept(p: &Path, age: Duration) -> Option<Info> {
    let i: Info = read(&file(&key(p)).with_extension("json"), age)?;
    agrees(&i, choices().get(&choice_key(&ask(p)))).then_some(i)
}
fn agrees(i: &Info, chosen: Option<&String>) -> bool {
    chosen.is_none_or(|c| *c == i.id)
}
/// Asked lately, and nobody knew.
fn hopeless(p: &Path) -> bool {
    std::fs::metadata(file(&key(p)).with_extension("none")).and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|a| a < RETRY))
}
/// What the person picked by hand, for a whole show at once.
fn choices() -> BTreeMap<String, String> {
    std::fs::read(dir().join("choices.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}
fn choice_key(a: &Ask) -> String {
    if a.episode.is_some() {
        format!("show|{}", plain(&a.title))
    } else {
        format!("film|{}|{:?}", plain(&a.title), a.year)
    }
}

pub enum Job {
    /// The file, its length in minutes, whether a fingerprint may be sent, and whether the person asked just now.
    Look(PathBuf, f64, bool, bool),
    Matches(PathBuf),
    Choose(PathBuf, String),
    Person(String),
    Tropes(Box<Info>),
    Meaning(String),
    Photo(String),
    Poster(PathBuf, Option<String>, Option<String>),
}
pub enum Found {
    Info(PathBuf, Result<Box<Info>, Why>),
    Matches(PathBuf, Result<Vec<Match>, String>),
    Person(String, Result<Vec<Match>, String>),
    Tropes(String, Result<Tropes, String>),
    Meaning(String, String),
    Photo(String, Option<RgbImage>),
    Poster(PathBuf, Option<RgbImage>),
}
fn look(p: &Path, minutes: f64, fingerprint: bool, asked: bool) -> Result<Box<Info>, Why> {
    let f = file(&key(p));
    if let Some(i) = kept(p, FRESH) {
        return Ok(Box::new(i));
    }
    if !asked && hopeless(p) {
        return Err(Why::Unsure(vec![]));
    }
    let r = identify(p, minutes, fingerprint);
    match &r {
        Ok(i) => write(&f.with_extension("json"), i),
        Err(Why::Unsure(_)) => write(&f.with_extension("none"), &0),
        // Without a connection, an old answer is better than none.
        Err(Why::Offline(_)) => return cached(p).map(Box::new).ok_or_else(|| r.unwrap_err()),
    }
    r.map(Box::new)
}
fn commons_file(entity: &Value, property: &str) -> Option<String> {
    claims(entity, property).find_map(|c| value(c).as_str()).map(|name| format!("File:{name}"))
}
fn commons_url(name: &str) -> Option<String> {
    let title = online::encode(name);
    let query = format!("action=query&prop=imageinfo&iiprop=url&iiurlwidth=330&titles={title}");
    let reply = get(Site::Wikipedia, &query).ok()??;
    reply["query"]["pages"][0]["imageinfo"][0]["thumburl"].as_str().map(String::from)
}
/// Resolve the exact cast member by provider ID. Never guess from a shared name.
fn portrait(id: &str) -> Option<String> {
    let (site, key) = id.split_once(':')?;
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    match site {
        "wikidata" if digits(key.strip_prefix('Q')?) => {
            let entity = entities(&[key.to_string()], "claims|sitelinks").ok()?.pop()?;
            if let Some(url) = commons_file(&entity, "P18").and_then(|name| commons_url(&name)) {
                return Some(url);
            }
            let title = online::encode(entity["sitelinks"]["enwiki"]["title"].as_str()?);
            let query = format!("action=query&prop=pageimages&pithumbsize=330&pilicense=free&redirects=1&titles={title}");
            let page = get(Site::Wikipedia, &query).ok()??;
            page["query"]["pages"][0]["thumbnail"]["source"].as_str().map(String::from)
        }
        "tvmaze" if digits(key) => {
            let person = get(Site::Tvmaze, &format!("/people/{key}")).ok()??;
            person["image"]["medium"].as_str().map(String::from)
        }
        _ => None,
    }
}
fn decode(bytes: &[u8]) -> Option<RgbImage> {
    let mut r = image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().ok()?;
    let mut limits = image::Limits::default();
    (limits.max_image_width, limits.max_image_height) = (Some(3000), Some(4500));
    limits.max_alloc = Some(80 * 1024 * 1024);
    r.limits(limits);
    r.decode().ok().map(|i| i.to_rgb8())
}
fn local_image(path: &Path) -> Option<RgbImage> {
    use std::io::Read;
    if !path.symlink_metadata().ok()?.is_file() {
        return None;
    }
    let mut bytes = Vec::new();
    std::fs::File::open(path).ok()?.take(MAX_PHOTO * 4).read_to_end(&mut bytes).ok()?;
    decode(&bytes)
}
fn photo(url: &str) -> Option<RgbImage> {
    use std::io::Read;
    let ok = url.starts_with("https://static.tvmaze.com/")
        || url.starts_with("https://upload.wikimedia.org/wikipedia/")
        || (cfg!(debug_assertions) && url.starts_with("http://127.0.0.1:"));
    if !ok {
        return None;
    }
    let f = file(url).with_extension("jpg");
    if let Some(img) = local_image(&f) {
        return Some(img);
    }
    let mut b = Vec::new();
    update::agent().get(url).call().ok()?.body_mut().with_config().limit(MAX_PHOTO).reader().read_to_end(&mut b).ok()?;
    let img = decode(&b)?;
    std::fs::create_dir_all(dir()).ok();
    std::fs::write(&f, &b).ok();
    Some(img)
}
fn cached_art(key: &str, resolve: impl FnOnce() -> Option<String>) -> Option<RgbImage> {
    let f = file(&format!("art|{key}")).with_extension("json");
    if let Some(img) = read::<String>(&f, FRESH).and_then(|url| photo(&url)) {
        return Some(img);
    }
    let url = resolve()?;
    let img = photo(&url)?;
    write(&f, &url);
    Some(img)
}
fn poster(video: &Path, id: Option<String>, source: Option<String>) -> Option<RgbImage> {
    let stem = video.file_stem()?.to_string_lossy();
    for suffix in ["-poster.jpg", ".jpg", ".png", ".webp", "-poster.png", "-poster.webp"] {
        if let Some(img) = local_image(&video.with_file_name(format!("{stem}{suffix}"))) {
            return Some(image::DynamicImage::ImageRgb8(img).thumbnail(450, 675).into_rgb8());
        }
    }
    let id = id?;
    cached_art(&format!("poster|{id}"), || {
        // Old metadata may predate the artwork field. Recover it by the saved provider ID.
        let src = source.or_else(|| {
            let (site, key) = id.split_once(':')?;
            match site {
                "tvmaze" if key.parse::<u64>().is_ok() => {
                    let show = get(Site::Tvmaze, &format!("/shows/{key}")).ok()??;
                    show["image"]["medium"].as_str().map(String::from)
                }
                "wikidata" if key.strip_prefix('Q')?.parse::<u64>().is_ok() => {
                    let entity = entities(&[key.to_string()], "claims|sitelinks").ok()?.pop()?;
                    commons_file(&entity, "P3383").or_else(|| {
                        let title = online::encode(entity["sitelinks"]["enwiki"]["title"].as_str()?);
                        let params = "action=query&prop=pageimages&pithumbsize=330&pilicense=free&redirects=1";
                        let page = get(Site::Wikipedia, &format!("{params}&titles={title}")).ok()??;
                        let src = page["query"]["pages"][0]["thumbnail"]["source"].as_str()?;
                        src.to_ascii_lowercase().contains("poster").then(|| src.to_string())
                    })
                }
                _ => None,
            }
        })?;
        if src.starts_with("File:") {
            commons_url(&src)
        } else {
            Some(src)
        }
    })
}
fn work(j: Job) -> Found {
    match j {
        Job::Look(p, min, fp, asked) => {
            let r = look(&p, min, fp, asked);
            Found::Info(p, r)
        }
        Job::Matches(p) => {
            let r = matches(&ask(&p));
            Found::Matches(p, r)
        }
        Job::Choose(p, id) => {
            let a = ask(&p);
            let r = match by_id(&id, a.episode) {
                Ok(Some(i)) => {
                    let mut c = choices();
                    c.insert(choice_key(&a), id);
                    write(&dir().join("choices.json"), &c);
                    write(&file(&key(&p)).with_extension("json"), &i);
                    Ok(Box::new(i))
                }
                Ok(None) => Err(Why::Unsure(vec![])),
                Err(e) => Err(Why::Offline(e)),
            };
            Found::Info(p, r)
        }
        Job::Person(id) => {
            let r = credits(&id);
            Found::Person(id, r)
        }
        Job::Tropes(i) => {
            let f = file(&format!("tropes|{}", i.id)).with_extension("json");
            let r = match read::<Tropes>(&f, FRESH) {
                Some(t) => Ok(t),
                None => tropes(&i).inspect(|t| write(&f, t)),
            };
            Found::Tropes(i.id, r)
        }
        Job::Meaning(p) => {
            let f = file(&format!("trope|{p}")).with_extension("json");
            let m = read::<String>(&f, FRESH).or_else(|| meaning(&p).ok().inspect(|m| write(&f, m)));
            Found::Meaning(p, m.unwrap_or_default())
        }
        Job::Poster(path, id, source) => {
            let image = poster(&path, id, source);
            Found::Poster(path, image)
        }
        Job::Photo(u) => {
            let i = if u.starts_with("http") { photo(&u) } else { cached_art(&u, || portrait(&u)) };
            Found::Photo(u, i)
        }
    }
}
/// One thread asks, so the services see one polite visitor. Photos have their own, so that words never wait for them.
pub fn start(reply: impl Fn(Found) + Send + Clone + 'static) -> Sender<Job> {
    let (tx, rx) = channel::<Job>();
    let (ptx, prx) = channel::<Job>();
    for rx in [(rx, Some(ptx)), (prx, None)] {
        let reply = reply.clone();
        std::thread::spawn(move || {
            let (rx, photos) = rx;
            for j in rx {
                match (&j, &photos) {
                    (Job::Photo(_) | Job::Poster(..), Some(p)) => drop(p.send(j)),
                    _ => reply(work(j)),
                }
            }
        });
    }
    std::thread::spawn(|| crate::thumbs::trim(&dir()));
    tx
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn w(s: &str) -> Vec<String> {
        subs::tokens(s)
    }
    #[test]
    fn poster_is_distinct_from_a_still() {
        let entity = json!({"claims": {
            "P18": [{"mainsnak": {"datavalue": {"value": "Still.jpg"}}}],
            "P3383": [{"mainsnak": {"datavalue": {"value": "Poster.jpg"}}}]
        }});
        assert_eq!(commons_file(&entity, "P3383").as_deref(), Some("File:Poster.jpg"));
        assert!(decode(b"<html>error</html>").is_none());
        for format in [image::ImageFormat::Png, image::ImageFormat::Jpeg, image::ImageFormat::WebP] {
            let mut data = std::io::Cursor::new(Vec::new());
            RgbImage::new(4, 6).write_to(&mut data, format).unwrap();
            assert_eq!(decode(data.get_ref()).unwrap().dimensions(), (4, 6));
        }
    }
    #[test]
    fn portraits_reject_invalid_ids_and_untrusted_hosts() {
        assert!(portrait("wikidata:Q123&extra=1").is_none());
        assert!(portrait("tvmaze:12/other").is_none());
        assert!(photo("https://upload.wikimedia.org.example.org/wikipedia/face.jpg").is_none());
    }
    #[test]
    fn names_say_what_they_are() {
        let a = |p: &str| ask(Path::new(p));
        assert_eq!(a("/v/Jaws (1975).mkv"), Ask { title: w("jaws"), year: Some(1975), ..Ask::default() });
        assert_eq!(a("/v/Blade.Runner.2049.2017.2160p.mkv"), Ask { title: w("blade runner 2049"), year: Some(2017), ..Ask::default() });
        assert_eq!(a("/v/1917.2019.1080p.mkv"), Ask { title: w("1917"), year: Some(2019), ..Ask::default() });
        assert_eq!(a("/v/Night.Shift.S01E02.The.Long.Way.mkv").episode, Some((1, 2)));
        assert!(telling(Path::new("/v/Jaws (1975).mkv")) && telling(Path::new("/v/Night.Shift.S01E02.mkv")));
        assert!(!telling(Path::new("/v/Holiday in Rome.mp4")) && !telling(Path::new("/v/IMG_0412.mp4")));
    }
    #[test]
    fn titles_match_despite_spelling() {
        assert!(same("Grey's Anatomy", &w("greys.anatomy")));
        assert!(same("Amélie", &w("amelie")));
        assert!(same("Fast & Furious", &w("Fast.and.Furious")));
        assert!(same("The Office", &w("office")));
        assert!(!same("Aliens", &w("alien")) && !same("", &w("")));
    }
    #[test]
    fn imdb_numbers_are_found_where_libraries_put_them() {
        assert_eq!(find_id("Jaws (1975) {imdb-tt0073195}").as_deref(), Some("tt0073195"));
        assert_eq!(find_id("<uniqueid type=\"imdb\">tt0073195</uniqueid>").as_deref(), Some("tt0073195"));
        assert_eq!(find_id("battle1234567"), None);
        assert_eq!(find_id("tt12"), None);
    }
    #[test]
    fn the_right_show_or_none() {
        let s = |id: i64, n: &str, y: &str, c: &str| json!({"id": id, "name": n, "premiered": format!("{y}-01-01"), "network": {"country": {"code": c}}});
        let f = [s(1, "The Office", "2001", "GB"), s(2, "The Office", "2005", "US"), s(3, "Office Girls", "2011", "TW")];
        let pick =
            |t: &str, y| sure_show(&f, &Ask { title: w(t), year: y, episode: Some((1, 1)), ..Ask::default() }).map(|s| s["id"].clone());
        assert_eq!(pick("The Office US", None), Some(json!(2)));
        assert_eq!(pick("The Office UK", None), Some(json!(1)));
        assert_eq!(pick("The Office", Some(2005)), Some(json!(2)));
        assert_eq!(pick("Office Girls", Some(2014)), Some(json!(3)));
        assert_eq!(pick("The Office", None), None, "two shows, no way to tell");
        assert_eq!(pick("The Office", Some(2015)), None);
        assert_eq!(pick("Officer", None), None);
    }
    fn film(id: &str, name: &str, year: u32, min: u32) -> Value {
        let c = |v: Value| json!([{"rank": "normal", "mainsnak": {"datavalue": {"value": v}}}]);
        json!({"id": id, "labels": {"en": {"value": name}}, "claims": {
            "P577": c(json!({"time": format!("+{year}-06-20T00:00:00Z")})),
            "P2047": c(json!({"amount": format!("+{min}")})),
            "P345": c(json!("tt0073195")), "P6839": c(json!("Film/Jaws")), "P57": c(json!({"id": "Q8877"})),
            "P161": [{"rank": "normal", "mainsnak": {"datavalue": {"value": {"id": "Q1"}}}, "qualifiers": {"P453": [{"datavalue": {"value": {"id": "Q2"}}}]}},
                     {"rank": "deprecated", "mainsnak": {"datavalue": {"value": {"id": "Q8877"}}}}]}})
    }
    #[test]
    fn the_right_film_or_none() {
        let f = [film("Q1", "Harbor", 1999, 100), film("Q2", "Harbor", 2021, 118), film("Q3", "Harbor Nights", 2021, 118)];
        let pick = |year, minutes| sure_film(&f, &Ask { title: w("harbor"), year, minutes, ..Ask::default() }).map(|e| text(&e["id"]));
        assert_eq!(pick(Some(2021), None).as_deref(), Some("Q2"));
        assert_eq!(pick(Some(2020), None).as_deref(), Some("Q2"), "release years differ by country");
        assert_eq!(pick(Some(2010), None), None);
        assert_eq!(pick(None, Some(101.0)).as_deref(), Some("Q1"), "the length decides");
        assert_eq!(pick(None, Some(60.0)), None);
        assert_eq!(pick(None, None), None, "two films, no way to tell");
    }
    #[test]
    fn film_page() {
        let n = [("Q8877", "Ann Lee"), ("Q1", "Bo Hart"), ("Q2", "Chief")].map(|(a, b)| (a.to_string(), b.to_string())).into();
        let i = film_info(&film("Q9", "Harbor", 2021, 118), &n);
        assert_eq!((i.headline().as_str(), i.by.len(), i.minutes), ("Harbor (2021)", 1, Some(118)));
        assert_eq!((i.cast.len(), i.cast[0].name.as_str(), i.cast[0].role.as_str()), (1, "Bo Hart", "Chief"));
        assert_eq!(i.tvtropes.as_deref(), Some("https://tvtropes.org/pmwiki/pmwiki.php/Film/Jaws"));
    }
    #[test]
    fn tropes_are_read_from_the_page() {
        let p = "{{work}}\n'''Harbor''' is a 2021 film by Ann Lee.\n{{tropelist}}\n* [[Anti Climax|Anticlimax]]: The ''boat'' {{spoiler|sinks}}.<ref>x</ref>\n** See [[Boat|the boat]].\n* '''[[The Ahab]]''': Him.\n* [[Glasses Pull (Sugar Wiki)]]\n* plain line\n[[Category:Film]]";
        let t = trope_list(p);
        assert_eq!(t.iter().map(|t| t.name.as_str()).collect::<Vec<_>>(), ["Anticlimax", "The Ahab", "Glasses Pull"]);
        assert_eq!((t[0].page.as_str(), t[0].example.as_str()), ("Anti Climax", "The boat sinks. See the boat."));
        assert_eq!(t[1].example, "Him.");
        let i = Info { year: Some(2021), ..Info::default() };
        assert!(about(p, &i) && !about(p, &Info { year: Some(1950), ..Info::default() }));
    }
    #[test]
    fn a_choice_overrules_what_was_kept() {
        let i = Info { id: "tvmaze:1".into(), ..Info::default() };
        assert!(agrees(&i, None) && agrees(&i, Some(&"tvmaze:1".into())) && !agrees(&i, Some(&"tvmaze:2".into())));
        let k = |p: &str| choice_key(&ask(Path::new(p)));
        assert_eq!(k("/v/Night.Shift.S01E01.mkv"), k("/v/Season 2/night shift 2x05.mkv"), "one choice for the whole show");
        assert_ne!(k("/v/Harbor.2021.mkv"), k("/v/Harbor.1999.mkv"));
    }
    #[test]
    fn markup_never_breaks_the_reader() {
        for s in ["[[", "{{", "[[a|", "<ref", "<!--", "'''", "{{spoiler|é", "[http", "ש[[ל|ו]]ם", "<"] {
            unwiki(s);
            trope_list(&format!("* {s}\n** {s}\n* [[{s}"));
        }
        assert_eq!(unhtml("<p><b>Night</b> shift &amp; day.</p>"), "Night shift & day.");
    }
    /// The real services still answer the way this file expects. CI runs it on its own: `cargo test live -- --ignored`.
    #[test]
    #[ignore = "needs the internet"]
    fn live_services() {
        let show = identify(Path::new("/v/Firefly.S01E01.1080p.mkv"), 0.0, false).unwrap();
        let ep = show.episode.as_ref().unwrap();
        println!("show: {} / {} / cast {} / by {:?} / {:?}", show.headline(), ep.story.len(), show.cast.len(), show.by, show.imdb);
        assert!(show.title == "Firefly" && !ep.title.is_empty() && show.cast.len() > 5 && show.cast[0].photo.is_some());
        let film = identify(Path::new("/v/Jaws.1975.mkv"), 124.0, false).unwrap();
        println!("film: {} / {:?} / {:?} / cast {:?} / {:?}", film.headline(), film.by, film.genres, film.cast.first(), film.tvtropes);
        assert!(
            film.imdb.as_deref() == Some("tt0073195") && film.story.len() > 100 && film.cast.len() > 3 && film.by == ["Steven Spielberg"]
        );
        assert_eq!(by_imdb("tt0073195", None).unwrap().unwrap().id, film.id);
        assert_eq!(by_imdb("tt0303461", Some((1, 2))).unwrap().unwrap().id, show.id);
        let face = film.cast.iter().take(3).find_map(|p| portrait(&p.id).and_then(|url| photo(&url)));
        assert!(face.is_some(), "film actor image");
        assert!(show.poster.as_deref().and_then(photo).is_some(), "series poster");
        assert!(show.cast[0].photo.as_deref().and_then(photo).is_some(), "series actor image");
        println!("Decoded a film portrait, a TV portrait and a series poster");
        let known = credits(&show.cast[0].id).unwrap().len();
        println!("credits: tv {known}, film {}", credits(&film.cast[0].id).unwrap().len());
        assert!(known > 1);
        println!("themes: {:?} in {:?} / {:?} in {:?}, {:?}", film.themes, film.places, show.themes, show.places, show.tvtropes);
        assert!(!film.themes.is_empty() && film.tvtropes.is_some() && show.tvtropes.is_some());
        for i in [&film, &show] {
            match tropes(i) {
                // Servers such as CI's are turned away; that says nothing about a home connection.
                Err(e) if e == SHUT => println!("tropes: {e}"),
                t => {
                    let t = t.unwrap();
                    println!("tropes: {} {}, {}", t.page, t.items.len(), meaning(&t.items[0].page).unwrap());
                    assert!(t.items.len() > 10);
                }
            }
        }
    }
}
