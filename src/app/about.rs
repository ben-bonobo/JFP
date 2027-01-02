//! The "What is this?" screens: story, cast, tropes, and picking the right film when JFP guessed wrong.
use super::*;
use crate::info::{self, Found, Info, Job, Match, Person, Tropes, Why};
use std::collections::HashSet;

/// Lines of story before "Read it all".
const STORY: usize = 7;
/// A line of text: y, size, weight, colour, words.
pub type Words = (f32, f32, W, u32, String);

/// Pages opened in the browser.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Web {
    Imdb,
    TvTropes,
    Source,
    TropeList,
    TropePage,
}
type Known = Result<Vec<Match>, String>;
pub struct About {
    desk: Sender<Job>,
    /// What the fields below are about.
    file: PathBuf,
    info: Option<Box<Info>>,
    why: Option<Why>,
    busy: bool,
    /// "Not now" holds until JFP starts again.
    later: bool,
    matches: Option<Known>,
    who: Option<(usize, Person, Option<Known>)>,
    tropes: Option<(String, Result<Tropes, String>)>,
    trope: usize,
    revealed: bool,
    /// The whole story is shown.
    full: bool,
    meanings: HashMap<String, String>,
    /// Films and shows on the home screen.
    home: HashMap<PathBuf, Box<Info>>,
    asked: HashSet<PathBuf>,
    posters: HashMap<PathBuf, Option<String>>,
    faces: HashSet<String>,
}
impl About {
    pub fn new(desk: Sender<Job>) -> About {
        About {
            desk,
            file: PathBuf::new(),
            info: None,
            why: None,
            busy: false,
            later: false,
            matches: None,
            who: None,
            tropes: None,
            trope: 0,
            revealed: false,
            full: false,
            meanings: HashMap::new(),
            home: HashMap::new(),
            asked: HashSet::new(),
            posters: HashMap::new(),
            faces: HashSet::new(),
        }
    }
    pub(super) fn reset_posters(&mut self) {
        self.posters.clear();
    }
    fn send(&self, j: Job) {
        self.desk.send(j).ok();
    }
    fn trope(&self) -> Option<&info::Trope> {
        self.tropes.as_ref()?.1.as_ref().ok()?.items.get(self.trope)
    }
}
fn row(id: RowId, label: impl Into<String>, value: impl Into<String>) -> Row {
    Row { id, label: label.into(), value: value.into(), how: How::Plain, on: false }
}
fn list(v: &[String]) -> String {
    v.join(", ")
}

impl App {
    /// A video started: look it up, after the one-time question.
    pub(super) fn look_online(&mut self) {
        let Some(key) = self.q.now().map(Source::key) else { return };
        if self.about.file != key {
            let a = &mut self.about;
            (a.info, a.why, a.matches, a.who, a.tropes, a.busy, a.full) = (None, None, None, None, None, false, false);
            a.file = key.clone();
        }
        if self.now.kind == Some(Kind::Video) && self.now.dur > 120.0 && info::telling(&key) {
            match self.store.prefs.info_online {
                None => {
                    self.ask_first();
                    if self.panel.is_some() {
                        return;
                    }
                }
                Some(true) => self.look(false),
                Some(false) => {}
            }
        }
        self.hunt_subs(false);
    }
    pub(super) fn ask_first(&mut self) {
        if std::mem::replace(&mut self.about.later, true) {
            return;
        }
        self.m.set("pause", "yes");
        self.panel = Panel::new(PanelKind::Ask, 0);
        self.dirty = true;
    }
    fn look(&mut self, asked: bool) {
        if self.about.busy || self.about.info.is_some() {
            return;
        }
        self.about.busy = true;
        let fingerprint = self.store.prefs.sub_online == Some(true) && online::key().is_some();
        self.about.send(Job::Look(self.about.file.clone(), self.now.dur / 60.0, fingerprint, asked));
    }
    /// The person wants to know: that is a yes for this one video, whatever the setting says.
    pub(super) fn open_about(&mut self) {
        if self.now.kind != Some(Kind::Video) {
            return;
        }
        self.look(true);
        self.open_panel(PanelKind::About);
    }
    pub(super) fn poster_key(video: &Path) -> PathBuf {
        PathBuf::from(format!("poster|{}", video.display()))
    }
    /// Names and stories for the home screen.
    pub(super) fn know_home(&mut self) {
        let Some(page) = self.pages.last_mut().filter(|p| p.dir.is_none()) else { return };
        let may = self.store.prefs.info_online == Some(true);
        for c in page.cards.iter_mut() {
            let Some(pic) = &c.pic else { continue };
            if !self.about.home.contains_key(pic) {
                if let Some(i) = info::cached(pic) {
                    self.about.home.insert(pic.clone(), Box::new(i));
                } else if may && info::telling(pic) && self.about.asked.insert(pic.clone()) {
                    let minutes = self.store.get(pic).map_or(0.0, |i| i.dur / 60.0);
                    self.about.send(Job::Look(pic.clone(), minutes, false, false));
                }
            }
            let info = self.about.home.get(pic);
            if let Some(i) = info {
                c.title = i.headline();
            }
            let id = info.filter(|_| may).map(|i| i.id.clone());
            if self.about.posters.get(pic) != Some(&id) {
                let source = info.and_then(|i| i.poster.clone());
                self.about.posters.insert(pic.clone(), id.clone());
                self.about.send(Job::Poster(pic.clone(), id, source));
            }
        }
    }
    pub(super) fn home_info(&self, p: &Path) -> Option<&Info> {
        self.about.home.get(p).map(|b| &**b)
    }
    pub(super) fn found(&mut self, f: Found) {
        match f {
            Found::Info(p, r) => {
                if let Ok(i) = &r {
                    self.about.home.insert(p.clone(), i.clone());
                }
                // The film may have been closed while its answer was on the way.
                if self.about.file == p {
                    self.about.busy = false;
                    match r {
                        Ok(i) => (self.about.info, self.about.why) = (Some(i), None),
                        Err(w) => {
                            if let Why::Offline(e) = &w {
                                crate::log(&format!("info: {e}"));
                            }
                            if let Why::Unsure(m) = &w {
                                self.about.matches = Some(Ok(m.clone()));
                            }
                            self.about.why = Some(w);
                        }
                    }
                    if self.playing {
                        self.describe();
                    }
                    if self.panel.as_ref().is_some_and(|p| p.kind == PanelKind::Tropes) && self.about.info.is_some() {
                        self.about_act(RowId::TropesOpen);
                    }
                }
                if !self.playing && self.panel.is_none() {
                    self.refresh();
                }
            }
            Found::Matches(p, r) if p == self.about.file => self.about.matches = Some(r),
            Found::Matches(..) => {}
            Found::Person(id, mut r) => {
                if let (Ok(l), Some(i)) = (&mut r, &self.about.info) {
                    l.retain(|m| m.id != i.id);
                }
                if let Some(w) = self.about.who.as_mut().filter(|w| w.1.id == id) {
                    w.2 = Some(r);
                }
            }
            Found::Tropes(id, r) => {
                if self.about.info.as_ref().is_some_and(|i| i.id == id) {
                    self.about.tropes = Some((id, r));
                }
            }
            Found::Meaning(p, m) => {
                self.about.meanings.insert(p, m);
            }
            Found::Poster(path, img) => {
                let key = Self::poster_key(&path);
                self.bitmaps.retain(|name, _| !name.starts_with(&format!("{}|", key.display())));
                self.pics.insert(key, img);
            }
            Found::Photo(u, img) => {
                self.about.faces.remove(&u);
                // Portraits: the face is near the top.
                let face = img.map(|i| {
                    let side = i.width().min(i.height());
                    let (x, y) = ((i.width() - side) / 2, (i.height() - side) / 8);
                    image::imageops::crop_imm(&i, x, y, side, side).to_image()
                });
                self.pics.insert(PathBuf::from(u), face);
            }
        }
        self.dirty = true;
    }

    // ---- what the panels hold --------------------------------------------------------------------------------------

    pub(super) fn about_parent(&self, k: PanelKind) -> Option<(PanelKind, RowId)> {
        Some(match k {
            PanelKind::Person => (PanelKind::About, RowId::Who(self.about.who.as_ref().map_or(0, |w| w.0))),
            PanelKind::Tropes => (PanelKind::About, RowId::TropesOpen),
            PanelKind::Trope => (PanelKind::Tropes, RowId::Trope(self.about.trope)),
            PanelKind::Matches => (PanelKind::About, RowId::Matches),
            _ => return None,
        })
    }
    pub(super) fn about_title(&self, k: PanelKind) -> String {
        let a = &self.about;
        match k {
            PanelKind::About => a.info.as_ref().map_or(tr("What is this?").into(), |i| i.title.clone()),
            PanelKind::Person => a.who.as_ref().map_or(String::new(), |w| w.1.name.clone()),
            PanelKind::Tropes => tr("Tropes").into(),
            PanelKind::Trope => a.trope().map_or(String::new(), |t| t.name.clone()),
            PanelKind::Matches => tr("Which one is it?").into(),
            _ => String::new(),
        }
    }
    fn match_rows(&self) -> Vec<Row> {
        let all = self.about.matches.as_ref().and_then(|m| m.as_ref().ok());
        let on = self.about.info.as_ref().map(|i| i.id.as_str());
        all.into_iter()
            .flatten()
            .enumerate()
            .map(|(i, m)| Row { on: on == Some(&m.id), ..row(RowId::Match(i), &m.title, &m.sub) })
            .collect()
    }
    pub(super) fn about_rows(&self, k: PanelKind) -> Vec<Row> {
        let a = &self.about;
        match (k, &a.info) {
            (PanelKind::About, Some(i)) => {
                let mut v = vec![row(RowId::TropesOpen, tr("Tropes"), "")];
                if self.type_.wrap(i.plot(), 24.0, W::Reg, self.panel_width() - 88.0, STORY + 1).len() > STORY {
                    v.push(row(RowId::Story, if a.full { tr("Show less") } else { tr("Read it all") }, ""));
                }
                v.extend(i.people().enumerate().map(|(n, p)| row(RowId::Who(n), &p.name, &p.role)));
                if i.imdb.is_some() {
                    v.push(row(RowId::Web(Web::Imdb), trf("Open on {}", &[&"IMDb"]), ""));
                }
                v.push(row(
                    RowId::Web(Web::Source),
                    trf("Open on {}", &[&if i.is_film() { "Wikipedia" } else { "TVmaze" }]),
                    "CC BY-SA 4.0",
                ));
                v.push(row(RowId::Matches, tr("Not this one?"), ""));
                v
            }
            (PanelKind::About, None) => {
                let mut v = self.match_rows();
                v.insert(0, row(RowId::TropesOpen, tr("Tropes"), ""));
                v
            }
            (PanelKind::Matches, _) => self.match_rows(),
            (PanelKind::Person, _) => match a.who.as_ref().and_then(|w| w.2.as_ref()) {
                Some(Ok(l)) => {
                    l.iter().enumerate().map(|(i, m)| row(RowId::Known(i), &m.title, m.sub.split(',').next().unwrap_or(""))).collect()
                }
                _ => vec![],
            },
            (PanelKind::Tropes, _) => {
                let mut v = Vec::new();
                if let Some((_, Ok(t))) = &a.tropes {
                    v.extend(t.items.iter().enumerate().map(|(n, t)| row(RowId::Trope(n), &t.name, "")));
                }
                v.push(row(RowId::Web(Web::TropeList), trf("Open on {}", &[&"All The Tropes"]), ""));
                if a.info.as_ref().is_some_and(|i| i.tvtropes.is_some()) {
                    v.push(row(RowId::Web(Web::TvTropes), trf("Open on {}", &[&"TV Tropes"]), ""));
                }
                v
            }
            (PanelKind::Trope, _) => {
                let mut v = Vec::new();
                if !a.revealed && a.trope().is_some_and(|t| !t.example.is_empty()) {
                    v.push(row(RowId::Reveal, tr("Show how it's used here"), tr("Spoilers")));
                }
                v.push(row(RowId::Web(Web::TropePage), trf("Open on {}", &[&"All The Tropes"]), ""));
                v
            }
            _ => vec![],
        }
    }
    /// True when the row was one of these screens'.
    pub(super) fn about_act(&mut self, id: RowId) -> bool {
        match id {
            RowId::AboutOpen => self.open_about(),
            RowId::Story => {
                self.about.full ^= true;
                if let Some(p) = &mut self.panel {
                    p.scroll = 0.0;
                }
            }
            RowId::Known(_) => {}
            RowId::Who(n) => {
                let Some(p) = self.about.info.as_ref().and_then(|i| i.people().nth(n).cloned()) else { return true };
                let key = p.photo.as_ref().unwrap_or(&p.id);
                if !self.pics.get(Path::new(key)).is_some_and(Option::is_some) && self.about.faces.insert(key.clone()) {
                    self.about.send(Job::Photo(key.clone()));
                }
                self.about.send(Job::Person(p.id.clone()));
                self.about.who = Some((n, p, None));
                self.open_panel(PanelKind::Person);
            }
            RowId::TropesOpen => {
                let Some(i) = self.about.info.clone() else {
                    self.open_panel(PanelKind::Tropes);
                    return true;
                };
                if self.about.tropes.as_ref().is_none_or(|t| t.0 != i.id || t.1.is_err()) {
                    self.about.tropes = None;
                    self.about.send(Job::Tropes(i));
                }
                self.open_panel(PanelKind::Tropes);
            }
            RowId::Trope(n) => {
                // Someone who saw the end can't be spoiled.
                (self.about.trope, self.about.revealed) = (n, self.store.get(&self.about.file).is_some_and(|i| i.done));
                if let Some(p) = self.about.trope().map(|t| t.page.clone()).filter(|p| !self.about.meanings.contains_key(p)) {
                    self.about.send(Job::Meaning(p));
                }
                self.open_panel(PanelKind::Trope);
            }
            RowId::Reveal => self.about.revealed = true,
            RowId::Matches => {
                self.about.matches = None;
                self.about.send(Job::Matches(self.about.file.clone()));
                self.open_panel(PanelKind::Matches);
            }
            RowId::Match(n) => {
                let Some(m) = self.about.matches.as_ref().and_then(|m| m.as_ref().ok()?.get(n).cloned()) else { return true };
                self.about.send(Job::Choose(self.about.file.clone(), m.id));
                (self.about.info, self.about.why, self.about.matches, self.about.busy) = (None, None, None, true);
                // A whole show changes its name at once.
                self.about.home.clear();
                self.about.tropes = None;
                self.about.asked.clear();
                self.open_panel(PanelKind::About);
            }
            RowId::Web(w) => self.open_web(w),
            _ => return false,
        }
        true
    }
    fn open_web(&mut self, w: Web) {
        let fallback = Info { title: pretty(&self.about.file), ..Info::default() };
        let i = self.about.info.as_deref().unwrap_or(&fallback);
        let page = match w {
            Web::Imdb => {
                i.imdb.as_ref().filter(|t| t.bytes().all(|b| b.is_ascii_alphanumeric())).map(|t| format!("https://www.imdb.com/title/{t}/"))
            }
            Web::TvTropes => i.tvtropes.clone(),
            Web::Source => Some(i.page.clone()),
            Web::TropeList => {
                let list = self.about.tropes.as_ref().and_then(|t| t.1.as_ref().ok()).filter(|t| !t.page.is_empty());
                Some(list.map_or_else(
                    || format!("https://allthetropes.org/wiki/Special:Search?search={}", online::encode(&i.title)),
                    |t| t.page.clone(),
                ))
            }
            Web::TropePage => {
                self.about.trope().map(|t| format!("https://allthetropes.org/wiki/{}", online::encode(&t.page.replace(' ', "_"))))
            }
        };
        let known = ["www.imdb.com", "tvtropes.org", "www.tvmaze.com", "en.wikipedia.org", "www.wikidata.org", "allthetropes.org"];
        let Some(page) = page.filter(|p| p.split('/').nth(2).is_some_and(|h| known.contains(&h))) else { return };
        self.m.set("pause", "yes");
        self.m.set("fullscreen", "no");
        platform::open_page(&page);
    }

    // ---- drawing ---------------------------------------------------------------------------------------------------

    /// The words above the rows, and where the rows start. Nothing is scrolled yet.
    pub(super) fn about_words(&self, k: PanelKind, w: f32) -> (Vec<Words>, f32) {
        let a = &self.about;
        let mut y = 124.0;
        let mut all: Vec<Words> = Vec::new();
        let mut put = |y: &mut f32, s: &str, size: f32, weight: W, ink: u32, lines: usize| {
            for l in self.type_.wrap(s, size, weight, w, lines) {
                all.push((*y, size, weight, ink, l));
                *y += size * 0.5 + 22.0;
            }
        };
        let top = match (k, &a.info) {
            (PanelKind::About, Some(i)) => {
                if let Some(e) = &i.episode {
                    let name = if e.title.is_empty() { String::new() } else { format!(" · {}", e.title) };
                    put(&mut y, &format!("S{} E{}{name}", e.season, e.number), 26.0, W::Semi, draw::HI, 1);
                }
                let facts = [
                    i.year.map(|y| y.to_string()),
                    Some(list(&i.genres)).filter(|s| !s.is_empty()),
                    i.minutes.map(|m| trf("{} min", &[&m])),
                    i.rating.map(|r| trf("{} of 10", &[&format!("{r:.1}")])),
                ];
                put(&mut y, &facts.into_iter().flatten().collect::<Vec<_>>().join(" · "), 22.0, W::Reg, draw::MID, 2);
                y += 6.0;
                put(&mut y, i.plot(), 24.0, W::Reg, draw::HI, if a.full { 999 } else { STORY });
                y += 4.0;
                if !i.by.is_empty() {
                    put(
                        &mut y,
                        &if i.is_film() { trf("Directed by {}", &[&list(&i.by)]) } else { trf("Created by {}", &[&list(&i.by)]) },
                        22.0,
                        W::Reg,
                        draw::MID,
                        1,
                    );
                }
                if !i.places.is_empty() {
                    put(&mut y, &trf("Set in {}", &[&list(&i.places)]), 22.0, W::Reg, draw::MID, 1);
                }
                y + 4.0
            }
            (PanelKind::About, None) => {
                let s = match &a.why {
                    _ if a.busy => tr("Looking it up…"),
                    Some(Why::Offline(e)) => e.as_str(),
                    _ if self.match_rows().is_empty() => tr("Nothing known about a movie or show with this name."),
                    _ => tr("Not certain from the name alone. Pick it once and JFP remembers."),
                };
                put(&mut y, s, 24.0, W::Reg, draw::MID, 4);
                y + 8.0
            }
            (PanelKind::Person, _) => {
                let Some((_, p, known)) = &a.who else { return (all, y) };
                if !p.role.is_empty() {
                    put(&mut y, &trf("Plays {}", &[&p.role]), 24.0, W::Reg, draw::MID, 2);
                }
                let s = match known {
                    None => tr("Looking for more…"),
                    Some(Err(e)) => e.as_str(),
                    Some(Ok(l)) if l.is_empty() => tr("Nothing else known."),
                    Some(Ok(_)) => tr("Also in"),
                };
                y += 8.0;
                put(&mut y, s, 24.0, W::Semi, draw::HI, 2);
                y + 4.0
            }
            (PanelKind::Tropes, None) => {
                let status = if a.busy {
                    tr("Looking it up…")
                } else {
                    tr("Not certain from the name alone. Pick it once and JFP remembers.")
                };
                put(&mut y, status, 24.0, W::Reg, draw::MID, 4);
                y + 8.0
            }
            (PanelKind::Tropes, Some(i)) => {
                let s = match &a.tropes {
                    None => tr("Looking for tropes…").to_string(),
                    Some((_, Err(e))) => format!("{e}."),
                    Some((_, Ok(t))) if t.items.is_empty() => tr("All The Tropes has no list for this one.").into(),
                    Some((_, Ok(t))) => trf("{} of them. The names alone can give things away.", &[&t.items.len()]),
                };
                put(&mut y, &s, 24.0, W::Reg, draw::MID, 4);
                let none = !matches!(&a.tropes, Some((_, Ok(t))) if !t.items.is_empty());
                if none && !i.themes.is_empty() {
                    y += 8.0;
                    put(&mut y, tr("What it's about"), 24.0, W::Semi, draw::HI, 1);
                    put(&mut y, &list(&i.themes), 24.0, W::Reg, draw::HI, 6);
                }
                y + 8.0
            }
            (PanelKind::Trope, _) => {
                let Some(t) = a.trope() else { return (all, y) };
                let m = a.meanings.get(&t.page).map_or(tr("Looking it up…"), |m| {
                    if m.is_empty() {
                        tr("No short explanation.")
                    } else {
                        m.as_str()
                    }
                });
                put(&mut y, m, 24.0, W::Reg, draw::HI, 999);
                if a.revealed && !t.example.is_empty() {
                    y += 12.0;
                    put(&mut y, tr("Here"), 24.0, W::Semi, draw::HI, 1);
                    put(&mut y, &t.example, 24.0, W::Reg, draw::HI, 999);
                }
                put(&mut y, "Text: All The Tropes, CC BY-SA 4.0", 20.0, W::Reg, draw::MID, 1);
                y + 8.0
            }
            (PanelKind::Matches, _) => {
                let s = match &a.matches {
                    None => tr("Looking for similar names…"),
                    Some(Err(e)) => e.as_str(),
                    Some(Ok(m)) if m.is_empty() => tr("Nothing with a similar name."),
                    Some(Ok(_)) => tr("Pick it once and JFP remembers."),
                };
                put(&mut y, s, 24.0, W::Reg, draw::MID, 3);
                y + 8.0
            }
            _ => y,
        };
        (all, top)
    }
    pub(super) fn person_face(&mut self, d: &mut Draw, r: Rect, slots: &mut Vec<Slot>) {
        if let Some((n, _, _)) = &self.about.who {
            self.about_face(d, *n, r, slots);
        }
    }
    /// A photo, or the initials when there is none.
    pub(super) fn about_face(&mut self, d: &mut Draw, n: usize, r: Rect, slots: &mut Vec<Slot>) {
        let Some(p) = self.about.info.as_ref().and_then(|i| i.people().nth(n)) else { return };
        let first = |s: &str| s.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default();
        let words: Vec<&str> = p.name.split_whitespace().collect();
        let initials = format!(
            "{}{}",
            words.first().map_or(String::new(), |w| first(w)),
            words.iter().skip(1).last().map_or(String::new(), |w| first(w))
        );
        let key = p.photo.as_ref().unwrap_or(&p.id).clone();
        let photo = PathBuf::from(&key);
        if !self.pics.contains_key(&photo) && self.about.faces.insert(key.clone()) {
            self.about.send(Job::Photo(key));
        }
        d.round(r, 12.0, draw::LINE, 1.0);
        d.text(r.cx(), r.cy(), 20.0, W::Semi, draw::HI, Al::Center, &initials);
        let (s, h) = (self.scale(), self.view().1);
        slots.extend(self.card_slot(&photo, r, s, 0.0, false, 100.0, h - 16.0));
    }
}
