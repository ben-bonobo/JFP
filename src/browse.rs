//! Pages of cards: the home screen and folders. Pure layout and navigation, no drawing and no mpv.
use crate::draw::{icon, Rect};
use crate::lang::{tr, trf};
use crate::media::{self, Kind};
use crate::paths;
use crate::store::Store;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    Open(PathBuf),
    PlayAll(PathBuf),
    Play(PathBuf),
}
#[derive(Clone)]
pub struct Card {
    pub title: String,
    pub sub: String,
    pub icon: &'static str,
    pub act: Act,
    /// File the picture comes from. Cards without one are drawn as compact tiles.
    pub pic: Option<PathBuf>,
    pub progress: f64,
    pub done: bool,
    pub section: usize,
}
pub struct Page {
    pub title: String,
    pub dir: Option<PathBuf>,
    pub sections: Vec<String>,
    pub cards: Vec<Card>,
    pub focus: usize,
    pub scroll: f32,
    /// The wheel scrolled the page: the focus may be out of view.
    pub free: bool,
    /// Shown when there is nothing to pick.
    pub empty: String,
}
pub struct Layout {
    pub cards: Vec<Rect>,
    /// Section headings: y centre and index.
    pub heads: Vec<(f32, usize)>,
    pub height: f32,
}
pub const GAP: f32 = 28.0;
pub const CAPTION: f32 = 76.0;
const TILE: f32 = 92.0;

fn tile(title: &str, icon: &'static str, act: Act, section: usize) -> Card {
    Card { title: title.into(), sub: String::new(), icon, act, pic: None, progress: 0.0, done: false, section }
}
/// "The.Film.2020.1080p.BluRay" reads better as "The Film 2020".
pub fn pretty(p: &Path) -> String {
    let s = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| paths::label(p));
    if s.contains(' ') {
        return s;
    }
    let words: Vec<&str> = s.split(['.', '_']).filter(|w| !w.is_empty()).collect();
    let end = words.iter().position(|w| crate::subs::is_quality_tag(w)).filter(|i| *i > 0).unwrap_or(words.len());
    words[..end].join(" ")
}
fn file_card(p: &Path, store: &Store, section: usize) -> Card {
    let item = store.get(p).unwrap_or_default();
    Card {
        title: pretty(p),
        sub: String::new(),
        icon: match media::kind(p) {
            Some(Kind::Audio) => icon::NOTE,
            Some(Kind::Image) => icon::IMAGE,
            _ => icon::FILM,
        },
        act: Act::Play(p.to_path_buf()),
        pic: Some(p.to_path_buf()),
        progress: if item.done { 0.0 } else { item.progress() },
        done: item.done,
        section,
    }
}

impl Page {
    pub fn home(store: &Store) -> Page {
        let (mut sections, mut cards) = (vec![], vec![]);
        let cont = store.continue_list(4);
        if !cont.is_empty() {
            let s = sections.len();
            sections.push(tr("Continue watching").into());
            for (p, item) in cont {
                let mut c = file_card(&p, store, s);
                c.sub = match item {
                    Some(i) => trf("{} left", &[&crate::app::clock((i.dur - i.pos).max(0.0))]),
                    None if store.get(&p).is_some_and(|i| !i.done) => tr("Just started").into(),
                    None => tr("Next episode").into(),
                };
                cards.push(c);
            }
        }
        let s = sections.len();
        sections.push(tr("Browse").into());
        for (name, p) in paths::folders() {
            let i = match name.as_str() {
                "Videos" => icon::FILM,
                "Music" => icon::NOTE,
                "Pictures" => icon::IMAGE,
                _ => icon::DOWN,
            };
            cards.push(tile(tr(&name), i, Act::Open(p), s));
        }
        match &paths::drives()[..] {
            [] => {}
            [(_, only)] => cards.push(tile(tr("This PC"), icon::DISK, Act::Open(only.clone()), s)),
            _ => cards.push(tile(tr("This PC"), icon::DISK, Act::Open(PathBuf::new()), s)),
        }
        Page { title: "JFP".into(), dir: None, sections, cards, focus: 0, scroll: 0.0, free: false, empty: String::new() }
    }

    /// The empty path stands for the list of drives.
    pub fn folder(dir: &Path, store: &Store, focus: Option<&Path>) -> Page {
        if dir.as_os_str().is_empty() {
            let cards = paths::drives().iter().map(|(n, p)| tile(n, icon::DISK, Act::Open(p.clone()), 0)).collect();
            let sections = vec![String::new()];
            return Page {
                title: tr("This PC").into(),
                dir: Some(PathBuf::new()),
                sections,
                cards,
                focus: 0,
                scroll: 0.0,
                free: false,
                empty: String::new(),
            };
        }
        let (l, empty) = match media::list(dir) {
            Ok(l) => (l, tr("Nothing to play in this folder.")),
            Err(_) => (media::Listing::default(), tr("This folder can't be opened.")),
        };
        let (mut sections, mut cards) = (vec![], vec![]);
        if !l.dirs.is_empty() || !l.files.is_empty() {
            sections.push(String::new());
            cards.push(tile(tr("Play all"), icon::PLAY, Act::PlayAll(dir.to_path_buf()), 0));
            cards.extend(l.dirs.iter().map(|d| tile(&paths::label(d), icon::FOLDER, Act::Open(d.clone()), 0)));
        }
        if !l.files.is_empty() {
            sections.push(String::new());
            cards.extend(l.files.iter().map(|f| file_card(f, store, 1)));
        }
        let at = focus.and_then(|f| cards.iter().position(|c| matches!(&c.act, Act::Play(p) | Act::Open(p) if p == f)));
        Page {
            title: paths::label(dir),
            dir: Some(dir.to_path_buf()),
            sections,
            cards,
            focus: at.unwrap_or(0),
            scroll: 0.0,
            free: false,
            empty: empty.into(),
        }
    }

    /// Positions in page space (before scrolling) for a content width of `w`.
    pub fn layout(&self, w: f32) -> Layout {
        let mut out = Layout { cards: Vec::with_capacity(self.cards.len()), heads: vec![], height: 0.0 };
        let (mut y, mut i) = (0.0f32, 0);
        for s in 0..self.sections.len() {
            if !self.sections[s].is_empty() {
                out.heads.push((y + 16.0, s));
                y += 52.0;
            }
            let big = self.cards.get(i).is_some_and(|c| c.section == s && c.pic.is_some());
            let cols = ((w + GAP) / (if big { 390.0 } else { 300.0 } + GAP)).floor().max(2.0);
            let cw = (w - GAP * (cols - 1.0)) / cols;
            let ch = if big { cw * 9.0 / 16.0 + CAPTION } else { TILE };
            let (mut n, gap_y) = (0usize, 20.0);
            while i < self.cards.len() && self.cards[i].section == s {
                let (c, r) = (n % cols as usize, n / cols as usize);
                out.cards.push(Rect::new(c as f32 * (cw + GAP), y + r as f32 * (ch + gap_y), cw, ch));
                n += 1;
                i += 1;
            }
            let rows = n.div_ceil(cols as usize);
            y += rows as f32 * (ch + gap_y) + 24.0;
        }
        out.height = y;
        out
    }
    /// Move the focus. False when there is nowhere to go.
    pub fn go(&mut self, key: &str, l: &Layout) -> bool {
        let Some(cur) = l.cards.get(self.focus).copied() else { return false };
        let to = match key {
            "RIGHT" => Some(self.focus + 1).filter(|i| *i < self.cards.len()),
            "LEFT" => self.focus.checked_sub(1),
            "HOME" => Some(0),
            "END" => self.cards.len().checked_sub(1),
            "UP" | "DOWN" => {
                let down = key == "DOWN";
                let dy = |r: &Rect| if down { r.y - cur.y } else { cur.y - r.y };
                let near = l.cards.iter().map(dy).filter(|d| *d > 1.0).fold(f32::MAX, f32::min);
                l.cards
                    .iter()
                    .enumerate()
                    .filter(|(_, r)| (dy(r) - near).abs() < 1.0)
                    .min_by(|a, b| (a.1.cx() - cur.cx()).abs().total_cmp(&(b.1.cx() - cur.cx()).abs()))
                    .map(|(i, _)| i)
            }
            _ => None,
        };
        match to {
            Some(t) if t != self.focus => {
                self.focus = t;
                true
            }
            _ => false,
        }
    }
    /// The wheel moves the page and leaves the focus alone.
    pub fn wheel(&mut self, by: f32, l: &Layout, view: f32) {
        self.scroll = (self.scroll + by).clamp(0.0, (l.height - view).max(0.0));
        self.free = true;
    }
    /// Scroll so the focused card, and the heading above a first row, are on screen.
    pub fn follow(&mut self, l: &Layout, view: f32) {
        self.free = false;
        let Some(r) = l.cards.get(self.focus) else { return };
        let first_row = l.cards.iter().position(|c| c.y >= r.y - 1.0) == l.cards.iter().position(|c| c.y == l.cards[0].y);
        let top = if first_row { 0.0 } else { r.y - 68.0 };
        if top < self.scroll {
            self.scroll = top;
        }
        if r.y + r.h + 24.0 > self.scroll + view {
            self.scroll = r.y + r.h + 24.0 - view;
        }
        self.scroll = self.scroll.clamp(0.0, (l.height - view).max(0.0));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn page(tiles: usize, files: usize) -> Page {
        let mut cards: Vec<Card> = (0..tiles).map(|i| tile(&i.to_string(), "", Act::Open(PathBuf::new()), 0)).collect();
        cards.extend((0..files).map(|i| file_card(Path::new(&format!("/x/{i}.mkv")), &Store::default(), 1)));
        Page {
            title: "t".into(),
            dir: None,
            sections: vec!["a".into(), "b".into()],
            cards,
            focus: 0,
            scroll: 0.0,
            free: false,
            empty: String::new(),
        }
    }
    #[test]
    fn arrows_reach_every_card_and_stay_on_screen() {
        let mut p = page(3, 23);
        for w in [560.0, 1000.0, 1728.0, 2400.0] {
            let l = p.layout(w);
            assert_eq!(l.cards.len(), 26);
            assert!(l.cards.iter().all(|r| r.x >= 0.0 && r.x + r.w <= w + 0.5), "no card leaves the page at {w}");
            p.focus = 0;
            p.scroll = 0.0;
            let mut steps = 0;
            while p.go("DOWN", &l) {
                p.follow(&l, 700.0);
                let r = l.cards[p.focus];
                assert!(r.y - p.scroll >= 0.0 && r.y + r.h - p.scroll <= 700.0);
                steps += 1;
                assert!(steps < 40);
            }
            while p.go("UP", &l) {}
            assert!(l.cards[p.focus].y == l.cards[0].y);
            p.wheel(260.0, &l, 700.0);
            assert!(p.free && l.cards[p.focus].y == l.cards[0].y, "the wheel leaves the focus alone");
            p.focus = 0;
            while p.go("RIGHT", &l) {}
            assert_eq!(p.focus, 25);
        }
    }
    #[test]
    fn readable_titles() {
        assert_eq!(pretty(Path::new("/a/The.Big_Film.2020.mkv")), "The Big Film 2020");
        assert_eq!(pretty(Path::new("/a/Show.S01E02.Home.1080p.WEB-DL.x264.mkv")), "Show S01E02 Home");
        assert_eq!(pretty(Path::new("/a/1080p.mkv")), "1080p");
        assert_eq!(pretty(Path::new("/a/Mr. Nobody.mkv")), "Mr. Nobody");
    }
}
