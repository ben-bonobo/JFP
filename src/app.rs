//! The player: one window, one event loop, two modes (browsing and playing).
use crate::browse::{pretty, Act, Page, CAPTION};
use crate::draw::{self, icon, Al, Draw, Fonts, Rect, W};
use crate::lang::{self, tr, trf};
use crate::media::{self, Kind};
use crate::mpv::{Event, Mpv};
use crate::queue::{Queue, Repeat, Source};
use crate::store::Store;
use crate::thumbs::{self, Done, Thumbs};
use crate::{episodes, info, online, pad, paths, platform, subs, update};
use image::RgbImage;
use serde_json::Value;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

mod about;

/// Keys JFP listens to. mpv drops names it does not know.
const KEYS: &[&str] = &[
    "UP",
    "DOWN",
    "LEFT",
    "RIGHT",
    "ENTER",
    "KP_ENTER",
    "SPACE",
    "ESC",
    "BS",
    "HOME",
    "END",
    "PGUP",
    "PGDWN",
    "TAB",
    "F1",
    "?",
    "F11",
    "PLAYPAUSE",
    "PLAY",
    "PAUSE",
    "STOP",
    "NEXT",
    "PREV",
    "FORWARD",
    "REWIND",
    "GO_BACK",
    "MENU",
    "MUTE",
    "VOLUME_UP",
    "VOLUME_DOWN",
    "MBTN_LEFT",
    "MBTN_LEFT_DBL",
    "MBTN_RIGHT",
    "MBTN_BACK",
    "MBTN_FORWARD",
    "WHEEL_UP",
    "WHEEL_DOWN",
    "+",
    "=",
    "-",
    "0",
    "[",
    "]",
    ",",
    ".",
    "a",
    "c",
    "e",
    "j",
    "k",
    "l",
    "f",
    "h",
    "i",
    "m",
    "n",
    "o",
    "p",
    "q",
    "r",
    "s",
    "v",
    "x",
    "z",
    "Ctrl+v",
    "Ctrl+q",
    "Ctrl+w",
];

enum Msg {
    Thumb(Done),
    Key(&'static str),
    Open(String),
    Update(Upd),
    /// Subtitle search finished: for which video, what came back, and whether the person asked just now.
    Subs(PathBuf, Instant, Result<Option<(PathBuf, &'static str)>, String>, bool),
    /// The stream after this one exists.
    NextUrl(String, String),
    Found(info::Found),
}
#[derive(Clone)]
enum Upd {
    Idle,
    Found(update::Release),
    Working(u8),
    /// Installed next to the running copy; the next start uses it.
    Ready(String, PathBuf),
    Restart(PathBuf),
    Failed(String),
    Latest,
}
#[derive(Clone, Copy, PartialEq)]
enum PanelKind {
    Subs,
    Audio,
    Options,
    Settings,
    /// "Look things up online?"
    Ask,
    /// What is playing: story, cast, tropes, and what else it could be.
    About,
    Person,
    Tropes,
    Trope,
    Matches,
    List,
    Fonts,
    Looks,
    /// How subtitles look and when they show.
    SubStyle,
    /// Which subtitles to show, and where to get them.
    SubPrefs,
    /// Lists of languages: the interface, and the two subtitle choices.
    Speak,
    SubLang1,
    SubLang2,
    Help,
}
struct Panel {
    kind: PanelKind,
    focus: usize,
    /// How far the contents are scrolled. The wheel changes it, and never the focus.
    scroll: f32,
    /// Keys moved the focus: bring it into view.
    reveal: bool,
    expanded: bool,
    at: Instant,
}
impl Panel {
    fn new(kind: PanelKind, focus: usize) -> Option<Panel> {
        Some(Panel { kind, focus, scroll: 0.0, reveal: true, expanded: false, at: Instant::now() })
    }
}
/// Where the film is being moved to. Several notches or presses become one jump.
struct Goal {
    to: f64,
    at: Instant,
    sent: f64,
    sent_at: Instant,
    exact: bool,
}
#[derive(Clone, Copy, PartialEq, Debug)]
enum RowId {
    Go(usize),
    Font(usize),
    Look(usize),
    HelpOpen,
    Key,
    AboutOpen,
    AboutOnline,
    Story,
    Who(usize),
    Known(usize),
    TropesOpen,
    Trope(usize),
    Reveal,
    Matches,
    Match(usize),
    Web(about::Web),
    LangOpen,
    SubPrefsOpen,
    StyleOpen,
    SetLang(usize),
    SubFont,
    SubColor,
    SubLook,
    SubPlace,
    SubAlign,
    SubOff,
    Sub(i64),
    SubSize,
    SubDelay,
    Aud(i64),
    AudDelay,
    Volume,
    Speed,
    Fit,
    Rotate,
    Repeat,
    Shuffle,
    Chapter,
    Photo,
    Fullscreen,
    AutoNext,
    ResumeVideos,
    SubsOn,
    SubLang,
    SubLang2,
    SubOnline,
    SubFind,
    MoreLanguages,
    AskYes,
    AskLater,
    AskNever,
    Screen,
    AutoUpdate,
    UpdateNow,
    Share,
    DefaultApp,
    Info,
}
struct Row {
    id: RowId,
    label: String,
    value: String,
    how: How,
    on: bool,
}
/// What a row does, and so what it looks like.
#[derive(Clone, Copy, PartialEq)]
enum How {
    /// A choice, an action, or plain information.
    Plain,
    /// Leads to another menu.
    Open,
    /// A number between two buttons, minus and plus.
    Steps,
    /// One of a few choices, between two arrows.
    Turn,
    Switch(bool),
}
#[derive(Clone, Copy, PartialEq, Debug)]
enum Btn {
    Prev,
    Play,
    Stop,
    Next,
    Subs,
    Audio,
    Options,
    Full,
    Back10,
    Vol,
    Fwd10,
    List,
    Info,
}
/// Buttons in the upper corners.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Top {
    Back,
    Update,
    Settings,
    Minimise,
    Window,
    Close,
}
#[derive(Clone, Copy, PartialEq, Debug)]
enum Hit {
    Top(Top),
    Card(usize),
    Btn(usize),
    Bar,
    Row(usize),
    /// A button beside a value: one less, one more.
    Step(usize, i32),
    Offer,
    Vol,
}
#[derive(Clone, Copy, PartialEq)]
enum Focus {
    Bar,
    Btn(usize),
}
#[derive(Clone, Copy, PartialEq)]
enum Subs {
    Down,
    Up,
    Hidden,
}
/// A bitmap placed over the picture; compared with the previous frame so only changes are sent.
#[derive(Clone, PartialEq)]
struct Slot {
    key: String,
    x: i32,
    y: i32,
    w: usize,
    h: usize,
    /// Rows hidden above the page header.
    skip: usize,
}
#[derive(Default)]
struct Now {
    pause: bool,
    time: f64,
    dur: f64,
    volume: f64,
    mute: bool,
    speed: f64,
    full: bool,
    focused: bool,
    buffering: bool,
    kind: Option<Kind>,
    title: String,
    artist: String,
    album: String,
    cover: bool,
    audio_count: usize,
    sub_request: Option<Instant>,
    sub_chosen: bool,
    chapters: Vec<f64>,
    marks: Vec<(f64, String)>,
    fit: usize,
}

/// What the button in the corner does.
#[derive(Clone, Copy, PartialEq)]
enum Offer {
    Skip(episodes::Part, f64),
    Next,
}

struct App {
    m: Arc<Mpv>,
    about: about::About,
    fonts: Fonts,
    /// For measuring text while `fonts` is out drawing.
    type_: Fonts,
    store: Store,
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
    thumbs: Thumbs,
    pages: Vec<Page>,
    playing: bool,
    /// The file came from outside (Explorer, drop, paste), so "back" opens its folder.
    external: bool,
    q: Queue,
    now: Now,
    px: (f32, f32),
    mouse: (f32, f32),
    mouse_in: bool,
    press: Option<(f32, f32)>,
    /// When the pointer last moved, and whether it is hidden since.
    moved_at: Instant,
    pointer_hidden: bool,
    vol_drag: bool,
    /// The corner button under the remote, while browsing.
    top: Option<usize>,
    /// Shows the volume for a moment after a change.
    vol_at: Option<Instant>,
    scrub: bool,
    hits: Vec<(Rect, Hit)>,
    osc: bool,
    subs: Subs,
    squeezed: bool,
    osc_at: Instant,
    osc_until: Instant,
    focus: Focus,
    panel: Option<Panel>,
    share: bool,
    toast: Option<(String, Instant)>,
    flash: Option<(&'static str, Instant)>,
    pics: HashMap<PathBuf, Option<RgbImage>>,
    durs: HashMap<PathBuf, f64>,
    bitmaps: HashMap<String, Vec<u8>>,
    slots: Vec<Option<Slot>>,
    peek: Option<(f64, RgbImage)>,
    peek_asked: f64,
    seeks: (Instant, u32),
    goal: Option<Goal>,
    menu_closed: Instant,
    /// The shortcuts were opened from a menu, so Back returns there.
    help_from_menu: bool,
    /// When the film last moved on, and what was tried since it froze.
    alive: Instant,
    frozen: u8,
    hurt: Hurt,
    warned: (String, u32),
    offered: Option<Offer>,
    errors: u32,
    /// The last position the engine reported.
    was: f64,
    upd: Upd,
    dirty: bool,
    saved: Instant,
    drop_time: i64,
    window_title: String,
}

pub fn clock(s: f64) -> String {
    let t = s.max(0.0) as u64;
    let (h, m, s) = (t / 3600, t / 60 % 60, t % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}
fn unix() -> i64 {
    jiff::Timestamp::now().as_second()
}
pub fn run(target: Option<String>, script: Option<String>, windowed: bool) -> Result<i32, String> {
    let data = paths::data();
    std::fs::create_dir_all(data.join("fonts")).ok();
    for (name, bytes) in draw::BUNDLED {
        let p = data.join("fonts").join(name);
        if std::fs::metadata(&p).map(|m| m.len()).ok() != Some(bytes.len() as u64) {
            std::fs::write(&p, bytes).map_err(|e| format!("{}: {e}", p.display()))?;
        }
    }
    let store = Store::open(data.join("state.json"));
    lang::speak(&store.prefs.lang);
    let (fonts_dir, cfg) = (data.join("fonts").to_string_lossy().into_owned(), data.to_string_lossy().into_owned());
    let (full, vol) = (if store.prefs.fullscreen && !windowed { "yes" } else { "no" }, store.prefs.volume.to_string());
    let m = Arc::new(Mpv::new(&[
        // Picture: best renderer first, hardware decoding wherever it is known to be safe.
        ("vo", "gpu-next,gpu,"),
        ("hwdec", HWDEC),
        ("force-window", "immediate"),
        ("idle", "yes"),
        ("fullscreen", full),
        ("geometry", "70%x70%"),
        ("auto-window-resize", "no"),
        ("keepaspect-window", "no"),
        ("title", "JFP"),
        ("cursor-autohide", "1500"),
        // JFP draws its own interface and handles its own input.
        ("osc", "no"),
        ("osd-level", "0"),
        ("osd-bar", "no"),
        ("load-scripts", "no"),
        ("input-default-bindings", "no"),
        ("input-vo-keyboard", "yes"),
        ("input-builtin-dragging", "no"),
        ("window-dragging", "no"),
        ("input-builtin-drag-and-drop", "no"),
        ("media-controls", "yes"),
        ("input-doubleclick-time", "300"),
        ("osd-fonts-dir", &fonts_dir),
        ("sub-fonts-dir", &fonts_dir),
        ("sub-font", "JFP Sans Semibold"),
        ("sub-font-size", "48"),
        ("sub-shadow-offset", "0.6"),
        // Media files are untrusted: nothing in them may run a helper or pull in other files.
        ("ytdl", "no"),
        ("access-references", "no"),
        ("load-unsafe-playlists", "no"),
        ("autocreate-playlist", "no"),
        ("tls-verify", "yes"),
        ("sub-auto", "no"),
        ("audio-file-auto", "no"),
        ("prefetch-playlist", "yes"),
        ("gapless-audio", "weak"),
        ("audio-fallback-to-null", "yes"),
        ("volume-max", "130"),
        ("volume", &vol),
        ("reset-on-next-file", "pause,speed,sub-delay,audio-delay,video-rotate"),
        ("save-position-on-quit", "no"),
        // Optional expert settings: <data folder>/mpv.conf
        ("config", "yes"),
        ("config-dir", &cfg),
    ])?);
    for p in [
        "osd-dimensions",
        "pause",
        "time-pos",
        "duration",
        "mouse-pos",
        "fullscreen",
        "idle-active",
        "volume",
        "mute",
        "speed",
        "focused",
        "paused-for-cache",
        "dropped-files",
        "chapter-list",
        "track-list",
        "metadata",
        "media-title",
    ] {
        m.observe(p);
    }
    m.listen_to_warnings();
    m.hook("on_load");
    m.hook("on_preloaded");
    let binds: String = KEYS.iter().map(|k| format!("{k} script-binding main/{}\n", k.replace('+', "PLUS"))).collect();
    m.cmd(&["define-section", "jfp", &binds, "force"])?;
    m.cmd(&["enable-section", "jfp"])?;

    let (tx, rx) = channel();
    let (ttx, trx) = channel();
    let wake = {
        let m = Arc::downgrade(&m);
        move || {
            if let Some(m) = m.upgrade() {
                m.wake()
            }
        }
    };
    let cache = data.join("thumbs");
    thumbs::trim(&cache);
    let thumbs = Thumbs::start(cache, ttx, wake.clone());
    {
        // Thumbnails join the same queue as every other message.
        let (tx, wake) = (tx.clone(), wake.clone());
        std::thread::spawn(move || {
            for d in trx {
                if tx.send(Msg::Thumb(d)).is_err() {
                    break;
                }
                wake();
            }
        });
    }
    if script.is_none() {
        let (t, w) = (tx.clone(), wake.clone());
        platform::listen(move |s| {
            t.send(Msg::Open(s)).ok();
            w();
        });
        let (t, w) = (tx.clone(), wake.clone());
        pad::start(move |k| {
            t.send(Msg::Key(k)).ok();
            w();
        });
    }
    let t0 = Instant::now();
    let desk = {
        let (tx, wake) = (tx.clone(), wake.clone());
        info::start(move |f| {
            tx.send(Msg::Found(f)).ok();
            wake();
        })
    };
    let mut a = App {
        about: about::About::new(desk),
        fonts: Fonts::new(),
        type_: Fonts::new(),
        pages: vec![],
        playing: false,
        external: false,
        q: Queue::default(),
        now: Now { speed: 1.0, volume: store.prefs.volume, focused: true, ..Now::default() },
        store,
        m,
        tx,
        rx,
        thumbs,
        px: (0.0, 0.0),
        mouse: (0.0, 0.0),
        mouse_in: false,
        press: None,
        moved_at: t0,
        pointer_hidden: false,
        vol_drag: false,
        top: None,
        vol_at: None,
        scrub: false,
        hits: vec![],
        osc: false,
        subs: Subs::Down,
        squeezed: false,
        osc_at: t0.checked_sub(Duration::from_secs(1)).unwrap_or(t0),
        osc_until: t0,
        focus: Focus::Bar,
        panel: None,
        share: false,
        toast: None,
        flash: None,
        pics: HashMap::new(),
        durs: HashMap::new(),
        bitmaps: HashMap::new(),
        slots: vec![],
        peek: None,
        peek_asked: -1.0,
        seeks: (t0, 0),
        goal: None,
        menu_closed: t0.checked_sub(Duration::from_secs(5)).unwrap_or(t0),
        help_from_menu: false,
        alive: t0,
        frozen: 0,
        hurt: Hurt::default(),
        warned: (String::new(), 0),
        offered: None,
        errors: 0,
        was: 0.0,
        upd: Upd::Idle,
        dirty: true,
        saved: t0,
        drop_time: 0,
        window_title: String::new(),
    };
    a.pages.push(Page::home(&a.store));
    a.know_home();
    if a.store.prefs.fullscreen && !windowed {
        if let Some(s) = a.store.prefs.screen.filter(|s| *s < platform::screens() && platform::screens() > 1) {
            a.use_screen(s);
        }
    }
    if let Some(t) = target {
        a.open(&t);
    }
    if script.is_none() && a.store.prefs.auto_update {
        a.check_update(true);
    }
    let code = a.main_loop(script.map(Script::new));
    a.remember();
    a.store.save();
    Ok(code)
}

// ---- main loop -----------------------------------------------------------------------------------------------------

impl App {
    fn main_loop(&mut self, mut script: Option<Script>) -> i32 {
        loop {
            let busy = self.goal.is_some()
                || self.vol_at.is_some()
                || self.toast.is_some()
                || self.flash.is_some()
                || self.osc_at.elapsed() < Duration::from_millis(250);
            let mut wait = if busy {
                0.016
            } else if script.is_some() {
                0.05
            } else {
                0.5
            };
            if self.dirty {
                wait = 0.0;
            }
            loop {
                match self.m.wait(wait) {
                    Event::None => break,
                    Event::Shutdown => return 0,
                    e => self.event(e),
                }
                wait = 0.0;
            }
            while let Ok(msg) = self.rx.try_recv() {
                self.message(msg);
            }
            if let Some(s) = &mut script {
                match s.step(&self.m) {
                    Step::Wait => {}
                    Step::Open(t) => self.open(&t),
                    Step::AtVolume(k) => {
                        if let Some((r, _)) = self.hits.iter().find(|h| h.1 == Hit::Vol) {
                            let s = self.scale();
                            let at = |v: f32| ((v * s) as i64).to_string();
                            self.m.cmd(&["mouse", &at(r.x + r.w * k), &at(r.cy())]).ok();
                        }
                    }
                    Step::SubStyle => self.open_panel(PanelKind::SubStyle),
                    Step::Exit(c) => return c,
                }
            }
            self.tick();
            self.squeeze();
            if self.dirty || busy {
                self.dirty = false;
                self.draw();
            }
        }
    }

    fn event(&mut self, e: Event) {
        match e {
            Event::Message(a) if a.len() >= 3 && a[0] == "key-binding" => {
                let key = a[1].replace("PLUS", "+");
                self.input(&key, a[2].chars().next().unwrap_or('p'));
            }
            Event::StartFile(id) => {
                if !self.q.started(id) {
                    return;
                }
                let n = &mut self.now;
                (n.time, n.dur, n.title, n.artist, n.album, n.cover) = (0.0, 0.0, String::new(), String::new(), String::new(), false);
                n.sub_request = None;
                n.sub_chosen = false;
                n.audio_count = 0;
                n.chapters.clear();
                n.marks.clear();
                n.kind = match self.q.now() {
                    Some(Source::File(p)) => media::kind(p),
                    _ => Some(Kind::Video),
                };
                self.peek = None;
                self.goal = None;
                self.alive = Instant::now();
                if std::mem::take(&mut self.frozen) > 1 || self.hurt.returns > 0 {
                    self.m.set("hwdec", HWDEC);
                }
                self.hurt = Hurt::default();
                self.dirty = true;
            }
            Event::Hook(name, id) => {
                if name == "on_load" {
                    self.before_load();
                } else {
                    self.before_play();
                }
                self.m.hook_done(id);
            }
            Event::Log(l) => {
                if damaged(&l) {
                    self.hurt.at = Some(Instant::now());
                }
                // Enough to explain a problem, not enough to fill a disk.
                if l != self.warned.0 && self.warned.1 < 200 {
                    crate::log(&format!("engine: {l}"));
                    self.warned = (l, self.warned.1 + 1);
                }
            }
            Event::Seek => self.hurt.left = Some(Instant::now()),
            Event::Restart => self.hurt.back = Some(Instant::now()),
            Event::FileLoaded => self.loaded(),
            Event::EndFile { entry, reason } => self.ended(entry, reason),
            Event::Prop(name, v) => self.prop(&name, v),
            _ => {}
        }
    }

    fn prop(&mut self, name: &str, v: Value) {
        let f = v.as_f64();
        let n = &mut self.now;
        match name {
            "osd-dimensions" => {
                let g = |k: &str| v[k].as_f64().unwrap_or(0.0) as f32;
                if (g("w"), g("h")) != self.px {
                    self.px = (g("w"), g("h"));
                    self.slots.clear();
                    for i in 0..64 {
                        self.m.cmd(&["overlay-remove", &i.to_string()]).ok();
                    }
                    self.bitmaps.clear();
                }
            }
            "time-pos" => {
                let old = n.time as i64;
                if f.is_some_and(|t| t != self.was) {
                    self.was = f.unwrap_or(0.0);
                    self.alive = Instant::now();
                }
                if self.goal.is_none() {
                    n.time = f.unwrap_or(n.time);
                }
                // Redraw once a second, not once a frame.
                let tick = old != n.time as i64 && (self.osc || n.kind == Some(Kind::Audio));
                let offer = self.offer();
                if offer == self.offered && !tick {
                    return;
                }
                self.offered = offer;
            }
            "duration" => n.dur = f.unwrap_or(0.0),
            "pause" => {
                n.pause = v.as_bool().unwrap_or(false);
                self.alive = Instant::now();
            }
            "volume" => n.volume = f.unwrap_or(100.0),
            "mute" => n.mute = v.as_bool().unwrap_or(false),
            "speed" => n.speed = f.unwrap_or(1.0),
            "fullscreen" => n.full = v.as_bool().unwrap_or(false),
            "focused" => n.focused = v.as_bool().unwrap_or(true),
            "paused-for-cache" => {
                n.buffering = v.as_bool().unwrap_or(false);
                self.alive = Instant::now();
            }
            "chapter-list" => {
                let all = v.as_array().cloned().unwrap_or_default();
                n.marks = all.iter().filter_map(|c| Some((c["time"].as_f64()?, c["title"].as_str().unwrap_or("").to_string()))).collect();
                n.chapters = n.marks.iter().map(|m| m.0).collect();
            }
            "metadata" | "media-title" | "track-list" => self.describe(),
            "mouse-pos" => {
                let s = self.scale();
                let p = (v["x"].as_f64().unwrap_or(0.0) as f32 / s, v["y"].as_f64().unwrap_or(0.0) as f32 / s);
                // The first report is where the pointer happens to rest, not a movement.
                let known = self.mouse_in;
                let (inside, moved) =
                    (v["hover"].as_bool().unwrap_or(false), known && (p.0 - self.mouse.0).abs() + (p.1 - self.mouse.1).abs() > 2.0);
                (self.mouse, self.mouse_in) = (p, inside);
                if moved && inside {
                    self.mouse_moved();
                }
                return;
            }
            "dropped-files" => {
                let t = v["time"].as_i64().unwrap_or(0);
                if let (true, Some(files)) = (t != self.drop_time, v["files"].as_array()) {
                    self.drop_time = t;
                    let files: Vec<String> = files.iter().filter_map(|f| f.as_str().map(String::from)).collect();
                    self.open_many(files);
                }
            }
            _ => {}
        }
        self.dirty = true;
    }

    fn message(&mut self, msg: Msg) {
        self.dirty = true;
        match msg {
            Msg::Key(k) if self.now.focused => self.input(k, 'p'),
            Msg::Key(_) => {}
            Msg::Open(t) => {
                if let Some(w) = self.m.get("window-id").as_i64() {
                    platform::front(w);
                }
                if !t.is_empty() {
                    self.open(&t);
                }
            }
            Msg::Thumb(Done::Card(p, img, dur)) => {
                if self.pics.len() > 400 {
                    self.pics.clear();
                    self.about.reset_posters();
                }
                self.durs.insert(p.clone(), dur);
                self.pics.insert(p, img);
            }
            Msg::Thumb(Done::Peek(t, img)) => self.peek = Some((t, img)),
            Msg::Update(u) => {
                match &u {
                    Upd::Ready(v, _) => self.say(trf("JFP {} is installed and starts next time", &[&v])),
                    Upd::Restart(exe) => {
                        self.remember();
                        self.store.save();
                        if std::process::Command::new(exe).arg("--restarted").spawn().is_ok() {
                            self.m.cmd(&["quit"]).ok();
                        }
                    }
                    Upd::Failed(e) => self.say(trf("Update failed: {}", &[&e])),
                    Upd::Latest => self.say(tr("You have the latest version")),
                    _ => {}
                }
                self.upd = u;
                if !self.playing && self.pages.len() == 1 {
                    self.refresh();
                }
            }
            Msg::Subs(video, request, result, asked) => {
                if self.now.sub_request != Some(request) {
                    return;
                }
                self.now.sub_request = None;
                if self.q.now().map(Source::key) != Some(video) || !self.playing {
                    return;
                }
                match result {
                    Ok(Some((file, lang))) => {
                        let name = subs::lang_name(lang);
                        if !asked && self.store.prefs.sub_online != Some(true) {
                            return;
                        }
                        let select = asked || (self.store.prefs.subs_on && !self.now.sub_chosen && self.m.get("sid").as_i64().is_none());
                        let mode = if select { "select" } else { "auto" };
                        if self.m.cmd(&["sub-add", &file.to_string_lossy(), mode, "OpenSubtitles", lang]).is_ok() {
                            self.say(trf("{} subtitles downloaded", &[&name]));
                        }
                    }
                    Ok(None) if asked => self.say(tr("No subtitles found online for this video")),
                    Ok(None) => {}
                    Err(e) => {
                        crate::log(&format!("subtitles: {e}"));
                        if asked {
                            self.say(e);
                        }
                    }
                }
            }
            Msg::Found(f) => self.found(f),
            Msg::NextUrl(now, next) => {
                let last = self.q.at + 1 == self.q.items.len();
                if self.playing && last && self.q.now() == Some(&Source::Url(now)) {
                    self.q.items.push(Source::Url(next));
                    self.line_up();
                }
            }
        }
    }

    fn tick(&mut self) {
        if self.toast.as_ref().is_some_and(|t| t.1.elapsed() > Duration::from_millis(1800)) {
            self.toast = None;
            self.dirty = true;
        }
        if self.vol_at.is_some_and(|t| t.elapsed() > Duration::from_millis(1600)) {
            self.vol_at = None;
            self.dirty = true;
        }
        if !self.pointer_hidden && self.moved_at.elapsed() > Duration::from_secs(2) {
            self.pointer_hidden = true;
            self.m.set("cursor-autohide", "always");
        }
        if self.flash.is_some_and(|f| f.1.elapsed() > Duration::from_millis(450)) {
            self.flash = None;
            self.dirty = true;
        }
        if self.osc && Instant::now() > self.osc_until && !self.now.pause && !self.scrub && self.panel.is_none() {
            self.show_osc(false);
        }
        self.reach_goal();
        self.unfreeze();
        if self.playing && self.saved.elapsed() > Duration::from_secs(5) {
            self.saved = Instant::now();
            self.remember();
            self.store.save();
        }
    }

    /// A film that should run but stands still: say so in the log, nudge it, then decode it without the graphics card.
    fn unfreeze(&mut self) {
        let n = &self.now;
        let runs = self.playing && n.kind == Some(Kind::Video) && !n.pause && !n.buffering && n.dur > 0.0 && n.time < n.dur - 3.0;
        if !runs || self.goal.is_some() {
            return;
        }
        let still = self.alive.elapsed();
        if self.skip_damage(still) {
            return;
        }
        if self.frozen > 2 || still < Duration::from_secs(if self.frozen == 0 { 5 } else { 8 }) {
            return;
        }
        let facts =
            ["video-codec", "hwdec-current", "video-params/pixelformat", "seeking", "core-idle", "eof-reached", "demuxer-cache-duration"];
        let facts: Vec<String> = facts.iter().map(|f| format!("{f}={}", self.m.get(f))).collect();
        crate::log(&format!("frozen at {:.1} s, step {}: {}", self.now.time, self.frozen, facts.join(" ")));
        match self.frozen {
            0 => {
                self.m.cmd(&["seek", &format!("{:.2}", self.now.time), "absolute+keyframes"]).ok();
            }
            1 => {
                self.m.set("hwdec", "no");
                self.m.cmd(&["seek", &format!("{:.2}", self.now.time), "absolute+keyframes"]).ok();
                self.say(tr("This video froze. Trying without the graphics card"));
            }
            _ => self.say(tr("This video doesn't play on from here")),
        }
        self.frozen += 1;
        self.alive = Instant::now();
    }
    /// The file has a hole, as unfinished downloads do. Left alone, the picture would stand still for as long as the hole lasts,
    /// and go on smeared. So go to the next whole picture, until one comes without a complaint. True while looking.
    fn skip_damage(&mut self, still: Duration) -> bool {
        let h = &self.hurt;
        let settled = h.back.is_some_and(|b| b.elapsed() > Duration::from_millis(150));
        let hop = match (h.from, h.asked) {
            // Looking: the last jump has landed. Was the data whole from there on?
            (Some(_), Some(asked)) if h.back.is_some_and(|b| b > asked) => {
                if !settled {
                    return true;
                }
                h.at.is_some_and(|t| t > asked)
            }
            (Some(_), Some(asked)) => asked.elapsed() > Duration::from_secs(4),
            // Standing still on broken data, or a jump of the viewer's own that landed in it.
            _ => {
                let at_landing = h.back.zip(h.at).is_some_and(|(b, t)| t < b + Duration::from_millis(300));
                let landed_in_it = settled && at_landing && h.left.is_some() && h.at > h.left && h.back > h.left && h.back != h.judged;
                landed_in_it || still > Duration::from_millis(1200) && h.lately(still + Duration::from_secs(4))
            }
        };
        // Where little is whole, longer and longer steps; in the end take what there is, and start afresh at the next stop.
        if hop && h.hops < 12 {
            let step = [0.5, 0.5, 0.5, 3.0, 5.0, 8.0, 12.0][(h.hops as usize).min(6)];
            let from = *self.hurt.from.get_or_insert(self.now.time);
            crate::log(&format!("damaged at {from:.1} s, looking on from {:.1} s", self.now.time));
            self.hurt.hops += 1;
            self.hurt.asked = Some(Instant::now());
            // Forward and by key frames: the next whole picture, never one before the hole.
            self.m.cmd(&["seek", &step.to_string(), "relative+keyframes"]).ok();
            self.alive = Instant::now();
            return true;
        }
        if let Some(from) = self.hurt.from {
            if !hop && self.hurt.back <= self.hurt.asked {
                return true;
            }
            let gap = (self.now.time - from).max(0.0);
            (self.hurt.from, self.hurt.asked, self.hurt.hops, self.hurt.judged) = (None, None, 0, self.hurt.back);
            self.hurt.lost += gap;
            self.say(trf("This file is damaged here. Skipped {}", &[&clock(gap.max(1.0))]));
        }
        self.card_back();
        false
    }
    /// Take the graphics card back if the engine gave up on it over broken data.
    fn card_back(&mut self) {
        if self.hurt.checked.is_some_and(|t| t.elapsed() < Duration::from_secs(3)) {
            return;
        }
        self.hurt.checked = Some(Instant::now());
        let using = self.m.get("hwdec-current").as_str().unwrap_or("no").to_string();
        if using != "no" && !using.is_empty() {
            self.hurt.card = using;
        } else if !self.hurt.card.is_empty() && self.frozen < 2 && self.hurt.returns < 40 && !self.hurt.lately(Duration::from_secs(10)) {
            self.hurt.returns += 1;
            // A different wording each time, or the engine sees no change.
            let first = if self.hurt.returns % 2 == 1 { format!("{},{HWDEC}", self.hurt.card) } else { HWDEC.into() };
            crate::log(&format!("back to the graphics card: {first}"));
            self.m.set("hwdec", &first);
        }
    }
    fn say(&mut self, s: impl Into<String>) {
        self.toast = Some((s.into(), Instant::now()));
        self.dirty = true;
    }
    fn show_osc(&mut self, on: bool) {
        if self.osc != on {
            self.osc = on;
            self.osc_at = Instant::now();
            if !on {
                self.focus = Focus::Bar;
            }
        }
        self.osc_until = Instant::now() + Duration::from_millis(3200);
        self.lift_subs();
        self.dirty = true;
    }
    /// Apply the chosen subtitle look and place. Styled (ASS) subtitles keep their own.
    fn style_subs(&mut self) {
        let p = &self.store.prefs;
        let (_, side) = style::SIDES[p.sub_align % style::SIDES.len()];
        let (_, top, pos) = style::PLACES[p.sub_place % style::PLACES.len()];
        let pos = if self.subs != Subs::Down && !top { pos.min(79) } else { pos };
        let (_, color) = style::COLORS[p.sub_color % style::COLORS.len()];
        let look = style::LOOKS[p.sub_look % style::LOOKS.len()].options();
        self.m.set("sub-font", &p.sub_font);
        self.m.set("sub-color", color);
        self.m.set("sub-align-x", side);
        self.m.set("sub-align-y", if top { "top" } else { "bottom" });
        self.m.set("sub-pos", &pos.to_string());
        for (k, v) in look {
            self.m.set(k, &v);
        }
    }
    /// An open menu stands next to the film, not on it, so subtitle changes are visible at once.
    fn squeeze(&mut self) {
        let on = self.playing && self.panel.is_some() && self.now.kind == Some(Kind::Video);
        if on != self.squeezed {
            self.squeezed = on;
            let share = if on { self.panel_width() / self.view().0 } else { 0.0 };
            let (side, other) = if lang::now().rtl { ("left", "right") } else { ("right", "left") };
            self.m.set(&format!("video-margin-ratio-{side}"), &format!("{share:.4}"));
            self.m.set(&format!("video-margin-ratio-{other}"), "0");
            self.m.set("sub-use-margins", if on { "no" } else { "yes" });
        }
    }
    /// Subtitles move above the controls while those are on screen, and make room for the seek preview.
    fn lift_subs(&mut self) {
        let video = self.osc && self.panel.is_none() && self.now.kind == Some(Kind::Video);
        let to = match (video, self.mouse_in && self.hit() == Some(Hit::Bar)) {
            (false, _) => Subs::Down,
            (true, false) => Subs::Up,
            (true, true) => Subs::Hidden,
        };
        if to != self.subs {
            self.subs = to;
            self.style_subs();
            self.m.set("sub-visibility", if to == Subs::Hidden { "no" } else { "yes" });
        }
    }
}

// ---- opening and playing -------------------------------------------------------------------------------------------

impl App {
    /// Play anything: a file (with its folder), a folder, or a stream address.
    fn open(&mut self, target: &str) {
        let target = target.trim().trim_matches('"');
        self.external = true;
        if media::is_url(target) {
            return self.play(vec![Source::Url(target.into())], 0);
        }
        let p = PathBuf::from(target);
        if p.is_dir() {
            let files = media::walk(&p);
            if files.is_empty() {
                self.stop();
                self.pages.truncate(1);
                self.pages.push(Page::folder(&p, &self.store, None));
                return self.say(tr("Nothing to play in this folder"));
            }
            return self.play(files.into_iter().map(Source::File).collect(), 0);
        }
        if media::kind(&p).is_none() || !p.is_file() {
            return self.say(trf("JFP can't open {}", &[&paths::label(&p)]));
        }
        let (files, at) = media::around(&p);
        self.play(files.into_iter().map(Source::File).collect(), at);
    }
    fn open_many(&mut self, files: Vec<String>) {
        if files.len() == 1 {
            let p = Path::new(&files[0]);
            // A subtitle dropped on a playing film belongs to that film.
            let sub = p.extension().is_some_and(|e| ["srt", "ass", "ssa", "vtt", "sup", "idx"].iter().any(|x| e.eq_ignore_ascii_case(x)));
            if sub && self.playing {
                if self.m.cmd(&["sub-add", &files[0], "select"]).is_ok() {
                    self.say(trf("Subtitles: {}", &[&paths::label(p)]));
                }
                return;
            }
            return self.open(&files[0]);
        }
        let mut all: Vec<PathBuf> = Vec::new();
        for f in files.iter().map(PathBuf::from) {
            if f.is_dir() {
                all.extend(media::walk(&f))
            } else if media::kind(&f).is_some() {
                all.push(f)
            }
        }
        if !all.is_empty() {
            self.external = true;
            self.play(all.into_iter().map(Source::File).collect(), 0);
        }
    }
    fn play(&mut self, items: Vec<Source>, at: usize) {
        self.remember();
        self.q.load(items, at);
        (self.playing, self.panel, self.share, self.errors) = (true, None, false, 0);
        self.osc = false;
        self.lift_subs();
        self.start(at);
    }
    fn start(&mut self, index: usize) {
        let Some(src) = self.q.items.get(index) else { return };
        let arg = src.arg();
        match self.m.cmd_ret(&["loadfile", &arg, "replace"]) {
            Ok(v) => {
                self.q.at = index;
                if let Some(id) = v["playlist_entry_id"].as_i64() {
                    self.q.remember(id, index);
                }
                self.m.set("pause", "no");
            }
            Err(e) => self.say(trf("Can't play this: {}", &[&e])),
        }
        self.dirty = true;
    }
    /// Queue the following item inside mpv, so the change is instant and albums play without gaps.
    fn line_up(&mut self) {
        self.m.cmd(&["playlist-clear"]).ok();
        if !self.store.prefs.auto_next && self.now.kind != Some(Kind::Image) {
            return;
        }
        let Some(i) = self.q.next() else { return };
        if let Ok(v) = self.m.cmd_ret(&["loadfile", &self.q.items[i].arg(), "append"]) {
            if let Some(id) = v["playlist_entry_id"].as_i64() {
                self.q.remember(id, i);
            }
        }
    }
    /// Before mpv opens the file: where to start.
    fn before_load(&mut self) {
        let Some(p) = self.q.now().map(Source::key) else { return };
        self.m.set("image-display-duration", &self.store.prefs.photo_secs.to_string());
        if let Some(t) = self.store.resume(&p).filter(|_| media::kind(&p) != Some(Kind::Image)) {
            self.m.set("file-local-options/start", &format!("{t:.1}"));
            self.say(trf("Resumed at {}. Press 0 to start over", &[&clock(t)]));
        }
    }
    /// After the file is open, before tracks are chosen: attach subtitle files and pick.
    fn before_play(&mut self) {
        let Some(src) = self.q.now().cloned() else { return };
        if self.now.kind != Some(Kind::Video) {
            return;
        }
        if let Some(video) = src.path() {
            for (file, lang) in media::audio_files(video) {
                self.m.cmd(&["audio-add", &file.to_string_lossy(), "auto", &paths::label(&file), lang]).ok();
            }
        }
        let beside = src.path().map(|p| subs::find(p)).unwrap_or_default();
        for s in beside.into_iter().chain(online::cached(&src.key())) {
            if let Some(cp) = s.codepage {
                self.m.set("file-local-options/sub-codepage", cp);
            }
            self.m.cmd(&["sub-add", &s.path.to_string_lossy(), "auto", &paths::label(&s.path), s.lang.unwrap_or("")]).ok();
        }
        let id = if self.store.prefs.subs_on { subs::pick(&self.sub_tracks(), &self.store.prefs.sub_langs) } else { None };
        self.m.set("file-local-options/sid", &id.map_or("no".into(), |i| i.to_string()));
        self.m.set("sub-scale", &self.store.prefs.sub_scale.to_string());
        self.style_subs();
        if !self.store.prefs.audio_lang.is_empty() {
            self.m.set("alang", &self.store.prefs.audio_lang);
        }
    }
    fn tracks(&self, kind: &str) -> Vec<Value> {
        let v = self.m.get("track-list");
        v.as_array().map(|a| a.iter().filter(|t| t["type"] == kind).cloned().collect()).unwrap_or_default()
    }
    fn sub_tracks(&self) -> Vec<subs::Track> {
        let s = |v: &Value| v.as_str().unwrap_or("").to_string();
        let b = |v: &Value| v.as_bool().unwrap_or(false);
        self.tracks("sub")
            .iter()
            .map(|t| subs::Track {
                id: t["id"].as_i64().unwrap_or(0),
                lang: s(&t["lang"]),
                title: s(&t["title"]),
                external: b(&t["external"]),
                forced: b(&t["forced"]),
                default: b(&t["default"]),
            })
            .collect()
    }
    fn loaded(&mut self) {
        self.errors = 0;
        self.describe();
        let audio = self.now.kind == Some(Kind::Audio);
        // Music: cover on the left, words on the right.
        for (side, v) in [("left", "0.06"), ("right", "0.58"), ("top", "0.14"), ("bottom", "0.30")] {
            self.m.set(&format!("video-margin-ratio-{side}"), if audio { v } else { "0" });
        }
        self.line_up();
        if audio {
            self.show_osc(true);
        }
        self.now.dur = self.num("duration");
        if !self.store.prefs.hinted && self.now.kind == Some(Kind::Video) {
            self.store.prefs.hinted = true;
            self.say(tr("Press F1 for all shortcuts"));
        }
        self.look_online();
        self.find_next_url();
        let t = self.now.title.clone();
        self.set_title(&if t.is_empty() { "JFP".into() } else { format!("{t} - JFP") });
        self.dirty = true;
    }
    fn set_title(&mut self, t: &str) {
        if self.window_title != t {
            self.window_title = t.into();
            // The title option expands ${...}; a file name must not.
            self.m.set("title", &format!("$>{t}"));
        }
    }
    fn describe(&mut self) {
        if !self.playing {
            return;
        }
        let tag = |k: &str| self.m.get(&format!("metadata/by-key/{k}")).as_str().unwrap_or("").to_string();
        let (title, artist, album) = (tag("title"), tag("artist"), tag("album"));
        let name = match self.q.now() {
            Some(Source::File(p)) => pretty(p),
            Some(s @ Source::Url(_)) if episodes::id(&s.key()).is_some() => pretty(&s.key()),
            Some(Source::Url(u)) => {
                Some(self.m.get("media-title").as_str().unwrap_or("").to_string()).filter(|t| !t.is_empty()).unwrap_or_else(|| u.clone())
            }
            None => String::new(),
        };
        self.now.audio_count = self.tracks("audio").len();
        let cover = !self.tracks("video").is_empty();
        let video = self.now.kind == Some(Kind::Video);
        let known = self.q.now().filter(|_| video).and_then(|s| info::cached(&s.key())).map(|i| i.headline());
        let n = &mut self.now;
        n.title = if n.kind == Some(Kind::Audio) && !title.is_empty() { title } else { known.unwrap_or(name) };
        (n.artist, n.album, n.cover) = (artist, album, cover);
        self.dirty = true;
    }
    fn ended(&mut self, entry: i64, reason: i32) {
        let src = self.q.index_of(entry).and_then(|i| self.q.items.get(i).cloned());
        match (reason, src) {
            (0, Some(s)) if self.now.kind != Some(Kind::Image) && self.now.dur > 0.0 => {
                let p = s.key();
                let cut_short = self.hurt.lately(Duration::from_secs(15)) && self.now.time < self.now.dur * 0.9;
                if cut_short || self.hurt.from.is_some() || self.hurt.lost > self.now.dur * 0.1 {
                    // The rest of it is missing: that is not the same as watched.
                    self.say(tr("Much of that file is damaged"));
                } else if self.worth_remembering(&p) {
                    self.store.mark(&p, self.now.dur, self.now.dur, unix());
                }
            }
            (4, Some(s)) => {
                self.errors += 1;
                let name = s.path().map(|p| paths::label(p)).unwrap_or_else(|| s.arg());
                crate::log(&format!("could not play {name}"));
                self.remember();
                if let Some(p) = s.path() {
                    self.store.mark_failed(p, unix());
                }
                // Leaving must not record it as watched up to here.
                self.now.time = 0.0;
                self.say(trf("Can't play {}", &[&name]));
                // All decoders are built in, so a newer JFP is the only thing that could help.
                if self.store.prefs.auto_update && matches!(self.upd, Upd::Idle) && unix() - self.store.prefs.last_check > 3600 {
                    self.check_update(true);
                }
                // Skip what is broken, but never race through a whole dead folder.
                match self.q.next().filter(|i| *i != self.q.at && self.errors < 4) {
                    Some(i) => return self.start(i),
                    None => return self.leave(),
                }
            }
            _ => {}
        }
        // Nothing follows: back to browsing.
        if reason == 0
            && self.playing
            && self.m.get("playlist-count").as_i64().unwrap_or(0) <= 1
            && self.q.index_of(entry) == Some(self.q.at)
        {
            self.leave();
        }
    }
    /// Films and long recordings, not songs.
    fn worth_remembering(&self, p: &Path) -> bool {
        match media::kind(p).or(self.now.kind) {
            Some(Kind::Video) => true,
            Some(Kind::Audio) => self.now.dur > 900.0,
            _ => false,
        }
    }
    fn remember(&mut self) {
        if !self.playing || self.now.dur <= 0.0 || self.now.time <= 0.0 {
            return;
        }
        if let Some(p) = self.q.now().map(Source::key).filter(|p| self.worth_remembering(p)) {
            // Jumping over broken parts is not the same as having seen them.
            let seen = if self.hurt.lost > self.now.dur * 0.1 { self.now.time.min(self.now.dur * 0.9) } else { self.now.time };
            self.store.mark(&p, self.hurt.from.unwrap_or(seen), self.now.dur, unix());
        }
    }
    fn stop(&mut self) {
        self.remember();
        self.store.save();
        self.playing = false;
        self.m.cmd(&["stop"]).ok();
        self.set_title("JFP");
    }
    /// Keep the video loaded so Play starts it again. Back still leaves the player.
    fn stop_playback(&mut self) {
        if self.now.kind != Some(Kind::Video) {
            self.leave();
            self.pages.truncate(1);
            self.refresh();
            return;
        }
        self.panel = None;
        self.now.pause = true;
        self.m.set("pause", "yes");
        self.go_to(0.0, "absolute+exact");
        if let Some(key) = self.q.now().map(Source::key) {
            self.store.mark(&key, 0.0, self.now.dur, unix());
            self.store.save();
        }
    }
    /// Stop and show where the file lives.
    fn leave(&mut self) {
        let file = self.q.now().and_then(Source::path).cloned();
        self.stop();
        (self.panel, self.osc, self.peek) = (None, false, None);
        if let (true, Some(f)) = (self.external, &file) {
            self.pages.truncate(1);
            if let Some(d) = f.parent() {
                self.pages.push(Page::folder(d, &self.store, Some(f)));
            }
        }
        self.external = false;
        self.refresh();
        if let (Some(f), Some(pg)) = (file, self.pages.last_mut()) {
            if let Some(i) = pg.cards.iter().position(|c| c.act == Act::Play(f.clone())) {
                pg.focus = i;
            }
        }
        self.dirty = true;
    }
    /// Rebuild the current page with fresh progress, keeping the focus.
    fn refresh(&mut self) {
        let Some(old) = self.pages.pop() else { return };
        let act = old.cards.get(old.focus).map(|c| c.act.clone());
        let mut p = match &old.dir {
            Some(d) => Page::folder(d, &self.store, None),
            None => Page::home(&self.store),
        };
        p.focus = act.and_then(|a| p.cards.iter().position(|c| c.act == a)).unwrap_or(0);
        (p.scroll, p.free) = (old.scroll, old.free);
        // Something new to continue: that is what you most likely want next.
        if p.dir.is_none() && p.cards.first().map(|c| &c.act) != old.cards.first().map(|c| &c.act) {
            p.focus = 0;
        }
        self.pages.push(p);
        self.know_home();
        self.dirty = true;
    }
    fn jump(&mut self, d: isize) {
        // Like every player since the cassette deck: "previous" first goes back to the start.
        if d < 0 && self.now.time > 5.0 && self.now.kind != Some(Kind::Image) {
            return self.go_to(0.0, "absolute");
        }
        match self.q.step(d) {
            Some(i) => {
                self.remember();
                self.start(i);
            }
            None => self.say(if d > 0 { tr("This is the last one") } else { tr("This is the first one") }),
        }
    }
    fn seek(&mut self, dir: f64) {
        if self.now.kind == Some(Kind::Image) {
            return self.jump(dir as isize);
        }
        // Holding the key goes faster: 10 s, then 30 s, then a minute.
        let n = if self.seeks.0.elapsed() < Duration::from_millis(350) { self.seeks.1 + 1 } else { 0 };
        self.seeks = (Instant::now(), n);
        let by = if n < 6 {
            10.0
        } else if n < 16 {
            30.0
        } else {
            60.0
        };
        self.go_by(by * dir);
    }
    /// Go to a moment. What the viewer asks for last wins: steps still under way, and a search behind a hole, end here.
    fn go_to(&mut self, t: f64, how: &str) {
        self.goal = None;
        (self.hurt.from, self.hurt.asked, self.hurt.hops) = (None, None, 0);
        self.now.time = t;
        self.m.cmd(&["seek", &format!("{t:.2}"), how]).ok();
        self.show_osc(true);
    }
    /// Move by seconds from where the film is heading. mpv's own relative steps land on key frames, which can lie
    /// ten seconds apart: a small step forward could even go back.
    fn go_by(&mut self, by: f64) {
        let end = if self.now.dur > 0.0 { self.now.dur - 1.0 } else { f64::MAX };
        let from = self.goal.as_ref().map_or(self.now.time, |g| g.to);
        let to = (from + by).min(end.max(from)).max(0.0);
        let now = Instant::now();
        match &mut self.goal {
            Some(g) => (g.to, g.at) = (to, now),
            None => {
                self.go_to(to, "absolute+exact");
                self.goal = Some(Goal { to, at: now, sent: to, sent_at: now, exact: true });
            }
        }
        self.now.time = to;
        self.show_osc(true);
    }
    fn reach_goal(&mut self) {
        let Some(g) = &mut self.goal else { return };
        let (moved, over) = (g.to != g.sent, g.at.elapsed() > Duration::from_millis(220));
        if over {
            if moved || !g.exact {
                self.m.cmd(&["seek", &format!("{:.2}", g.to), "absolute+exact"]).ok();
            }
            self.goal = None;
        } else if moved && g.sent_at.elapsed() > Duration::from_millis(150) {
            self.m.cmd(&["seek", &format!("{:.2}", g.to), "absolute+keyframes"]).ok();
            (g.sent, g.sent_at, g.exact) = (g.to, Instant::now(), false);
        }
    }
    /// One notch of the wheel: five seconds.
    fn nudge(&mut self, d: f64) {
        self.go_by(5.0 * d);
    }
    fn volume_to_mouse(&mut self) {
        if let Some(r) = self.hits.iter().find(|h| h.1 == Hit::Vol).map(|h| h.0) {
            // The hit area is a little larger than the bar.
            let k = ((self.mouse.0 - r.x - 10.0) / (r.w - 20.0)).clamp(0.0, 1.0);
            self.volume((k as f64 * 100.0).round() - self.now.volume);
            self.show_osc(true);
        }
    }
    fn pause(&mut self) {
        let to = !self.now.pause;
        self.now.pause = to;
        self.m.set("pause", if to { "yes" } else { "no" });
        self.flash = Some((if to { icon::PAUSE } else { icon::PLAY }, Instant::now()));
        self.show_osc(true);
    }
    fn volume(&mut self, d: f64) {
        let v = (self.now.volume + d).clamp(0.0, 130.0);
        self.now.volume = v;
        self.store.prefs.volume = v;
        self.m.set("volume", &v.to_string());
        self.m.set("mute", "no");
        self.now.mute = false;
        self.vol_at = Some(Instant::now());
        self.dirty = true;
    }
    fn use_screen(&mut self, s: usize) {
        let was = self.m.get("fullscreen").as_bool().unwrap_or(false);
        // The window exists shortly after start-up.
        for _ in 0..40 {
            if let Some(w) = self.m.get("window-id").as_i64() {
                self.m.set("fullscreen", "no");
                std::thread::sleep(Duration::from_millis(80));
                platform::move_to(w, s);
                std::thread::sleep(Duration::from_millis(80));
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        if was {
            self.m.set("fullscreen", "yes");
        }
    }
    fn check_update(&mut self, quiet: bool) {
        self.store.prefs.last_check = unix();
        // Development builds must not replace themselves.
        let install = quiet && self.store.prefs.auto_update && !cfg!(debug_assertions);
        let (tx, m) = (self.tx.clone(), Arc::downgrade(&self.m));
        std::thread::spawn(move || {
            let u = match update::check() {
                Ok(Some(r)) if install => match update::apply(&r, |_| {}) {
                    Ok(exe) => {
                        // Unpack the new engine now, so the next start is as quick as any other.
                        std::process::Command::new(&exe).arg("--prepare").status().ok();
                        Upd::Ready(r.version, exe)
                    }
                    Err(e) => {
                        crate::log(&format!("update: {e}"));
                        Upd::Found(r)
                    }
                },
                Ok(Some(r)) => Upd::Found(r),
                Ok(None) if !quiet => Upd::Latest,
                Err(e) if !quiet => Upd::Failed(e),
                Err(e) => return crate::log(&format!("update check: {e}")),
                _ => return,
            };
            tx.send(Msg::Update(u)).ok();
            if let Some(m) = m.upgrade() {
                m.wake()
            }
        });
    }
    fn do_update(&mut self) {
        if let Upd::Ready(_, exe) = self.upd.clone() {
            return self.message(Msg::Update(Upd::Restart(exe)));
        }
        let Upd::Found(r) = self.upd.clone() else { return self.check_update(false) };
        self.upd = Upd::Working(0);
        let (tx, m) = (self.tx.clone(), Arc::downgrade(&self.m));
        std::thread::spawn(move || {
            let send = |u| {
                tx.send(Msg::Update(u)).ok();
                if let Some(m) = m.upgrade() {
                    m.wake()
                }
            };
            let last = std::cell::Cell::new(0);
            let r = update::apply(&r, |p| {
                if p != last.get() {
                    last.set(p);
                    send(Upd::Working(p))
                }
            });
            send(match r {
                Ok(exe) => Upd::Restart(exe),
                Err(e) => Upd::Failed(e),
            });
        });
    }
}

/// The help screen: what, and the keys or moves that do it.
const HELP: [(&str, &str); 26] = [
    ("Play or pause", "Space, click"),
    ("Stop", "Its button, media Stop key"),
    ("Back or forward 10 s", "Left Right, J L"),
    ("Back or forward 5 s", "Scroll on the video"),
    ("Volume", "+ −, scroll on its bar"),
    ("Mute", "M"),
    ("Show the controls", "Down, move the mouse"),
    ("Skip, or next episode", "Enter at the button"),
    ("Next or previous file", "N, H"),
    ("Episodes", "E"),
    ("Story, cast and tropes", "I"),
    ("Next subtitles", "S"),
    ("Subtitles on or off", "V"),
    ("Subtitles earlier or later", "Z X"),
    ("Next sound track", "A"),
    ("Options", "O, right-click"),
    ("Full screen", "F, double-click"),
    ("Start over", "0"),
    ("Slower or faster", "[ ]"),
    ("Frame by frame", ", ."),
    ("Rotate", "R"),
    ("Play a copied link", "Ctrl+V"),
    ("Back", "Esc"),
    ("Quit", "Q"),
    ("Gamepad: play, back, subtitles, options", "A B X Y"),
    ("This list", "F1"),
];

/// Broken places in the film that plays.
#[derive(Default)]
struct Hurt {
    /// When the engine last met broken data.
    at: Option<Instant>,
    /// When the last jump began, when the picture started again after it, and the last such landing found good.
    left: Option<Instant>,
    back: Option<Instant>,
    judged: Option<Instant>,
    /// Where the film stopped, while looking for the next whole picture; when that was last tried, and how often.
    from: Option<f64>,
    asked: Option<Instant>,
    hops: u32,
    /// Seconds skipped so far.
    lost: f64,
    /// How the graphics card decoded this film, and how often it was asked back.
    card: String,
    returns: u32,
    checked: Option<Instant>,
}
impl Hurt {
    fn lately(&self, d: Duration) -> bool {
        self.at.is_some_and(|t| t.elapsed() < d)
    }
}
/// Warnings that mean the data itself is broken, not that this computer can't decode it.
fn damaged(warning: &str) -> bool {
    [
        "Invalid NAL unit size",
        "splitting the input into NAL units",
        "error while decoding MB",
        "Corrupt file detected",
        "Packet corrupt",
        "invalid as first byte of an EBML number",
        "Invalid data found",
    ]
    .iter()
    .any(|w| warning.contains(w))
}

/// Words that are kept in lists and translated when they are shown.
#[cfg(test)]
pub fn shown_lists() -> Vec<String> {
    let keys = HELP.iter().map(|h| h.1).filter(|k| k.contains(' ') && k.chars().any(|c| c.is_ascii_lowercase()));
    let style = style::COLORS.iter().map(|c| c.0).chain(style::LOOKS.iter().map(|l| l.name)).chain(style::PLACES.iter().map(|p| p.0));
    let all = HELP.iter().map(|h| h.0).chain(keys).chain(style).chain(style::SIDES.iter().map(|s| s.0)).chain(FITS.iter().map(|f| f.0));
    all.chain(["Videos", "Music", "Pictures", "Downloads", info::SHUT, ASK]).map(String::from).collect()
}

/// What the subtitle menu offers.
mod style {
    pub const COLORS: [(&str, &str); 7] = [
        ("White", "#FFFFFF"),
        ("Yellow", "#FFD93D"),
        ("Soft gray", "#CFCBD8"),
        ("Lilac", "#D9C8FF"),
        ("Mint", "#B9F5D8"),
        ("Sky blue", "#BFE3FF"),
        ("Peach", "#FFD0B5"),
    ];
    /// One way to draw subtitles.
    pub struct Look {
        pub name: &'static str,
        /// Text on a box instead of an outline.
        boxed: bool,
        outline: (f32, &'static str),
        /// Distance of the shadow, or padding of the box.
        shadow: (f32, &'static str),
        blur: f32,
    }
    const fn look(name: &'static str, boxed: bool, outline: (f32, &'static str), shadow: (f32, &'static str), blur: f32) -> Look {
        Look { name, boxed, outline, shadow, blur }
    }
    pub const LOOKS: [Look; 10] = [
        look("Outline", false, (2.4, "#FF000000"), (0.6, "#90000000"), 0.0),
        look("Bold outline", false, (4.6, "#FF000000"), (0.0, "#00000000"), 0.0),
        look("Soft shadow", false, (0.8, "#70000000"), (2.2, "#D0000000"), 1.4),
        look("Comic", false, (2.0, "#FF000000"), (4.0, "#FF000000"), 0.0),
        look("Purple pop", false, (3.6, "#FF4A1FB8"), (0.0, "#00000000"), 0.0),
        look("Neon", false, (3.2, "#D08B5CF6"), (0.0, "#00000000"), 4.0),
        look("Dark box", true, (0.0, "#00000000"), (6.0, "#B8000000"), 0.0),
        look("Solid box", true, (0.0, "#00000000"), (6.0, "#FF000000"), 0.0),
        look("Purple box", true, (0.0, "#00000000"), (6.0, "#E0351A6B"), 0.0),
        look("Plain", false, (0.0, "#00000000"), (0.0, "#00000000"), 0.0),
    ];
    impl Look {
        pub fn options(&self) -> [(&'static str, String); 6] {
            [
                ("sub-border-style", if self.boxed { "background-box" } else { "outline-and-shadow" }.into()),
                ("sub-border-size", self.outline.0.to_string()),
                ("sub-border-color", self.outline.1.into()),
                ("sub-shadow-offset", self.shadow.0.to_string()),
                ("sub-back-color", self.shadow.1.into()),
                ("sub-blur", self.blur.to_string()),
            ]
        }
    }
    /// Name, measured from the top, distance as a percentage of the height.
    pub const PLACES: [(&str, bool, i32); 5] =
        [("Bottom", false, 100), ("Higher", false, 90), ("Lower middle", false, 72), ("Middle", false, 56), ("Top", true, 0)];
    pub const SIDES: [(&str, &str); 3] = [("Center", "center"), ("Left", "left"), ("Right", "right")];

    /// The bundled fonts, clear ones every Windows has, and any font file dropped into the data folder's `fonts`.
    pub fn fonts() -> Vec<String> {
        let mut all: Vec<String> = crate::draw::BUNDLED.iter().skip(1).filter_map(|(_, b)| crate::draw::family(b)).collect();
        if cfg!(windows) {
            all.extend(["Segoe UI", "Arial", "Tahoma", "Calibri", "Times New Roman", "Courier New"].map(String::from));
        }
        for f in std::fs::read_dir(crate::paths::data().join("fonts")).into_iter().flatten().flatten() {
            if let Some(name) = std::fs::read(f.path()).ok().and_then(|b| crate::draw::family(&b)) {
                if !all.contains(&name) && name != "JFP Sans" {
                    all.push(name);
                }
            }
        }
        all
    }
}

// ---- streaming comforts --------------------------------------------------------------------------------------------

impl App {
    fn episodic(&self) -> bool {
        self.q.now().is_some_and(|s| episodes::id(&s.key()).is_some())
    }
    /// The button that makes sense at this moment of the film.
    fn offer(&self) -> Option<Offer> {
        let n = &self.now;
        if n.kind != Some(Kind::Video) || !self.playing {
            return None;
        }
        let next = self.q.next().is_some_and(|i| i != self.q.at);
        if let Some(i) = n.marks.iter().rposition(|m| m.0 <= n.time + 0.05) {
            let end = n.marks.get(i + 1).map(|m| m.0);
            match episodes::part(&n.marks[i].1) {
                // Nothing but a short preview follows the credits.
                Some(episodes::Part::Credits) if next && end.is_none_or(|e| n.dur - e < 120.0) => return Some(Offer::Next),
                Some(p) => {
                    if let Some(e) = end.filter(|e| e - n.time > 1.5) {
                        return Some(Offer::Skip(p, e));
                    }
                }
                None => {}
            }
        }
        (next && n.dur > 180.0 && n.dur - n.time < 25.0).then_some(Offer::Next)
    }
    fn accept(&mut self) {
        match self.offer() {
            Some(Offer::Skip(_, to)) => {
                self.go_to(to, "absolute+exact");
            }
            Some(Offer::Next) => {
                let (src, dur) = (self.q.now().map(Source::key), self.now.dur);
                if let (Some(p), Some(i)) = (src, self.q.next()) {
                    self.store.mark(&p, dur, dur, unix());
                    self.start(i);
                }
            }
            None => {}
        }
        self.dirty = true;
    }
    fn missing_subs(&self) -> Vec<String> {
        subs::missing(&self.sub_tracks(), &self.store.prefs.sub_langs)
    }
    /// Download missing subtitles: after a one-time question, or right away when `asked`.
    fn hunt_subs(&mut self, asked: bool) {
        let Some(key) = self.q.now().map(Source::key) else { return };
        if !self.playing || self.now.kind != Some(Kind::Video) || online::key().is_none() || self.now.sub_request.is_some() {
            return;
        }
        let langs = self.missing_subs();
        if langs.is_empty() || (!asked && self.store.prefs.sub_online == Some(false)) {
            return;
        }
        if !asked && self.store.prefs.sub_online.is_none() {
            return self.ask_first();
        }
        let request = Instant::now();
        self.now.sub_request = Some(request);
        let (tx, m) = (self.tx.clone(), Arc::downgrade(&self.m));
        std::thread::spawn(move || {
            let r = online::fetch(&key, &langs);
            tx.send(Msg::Subs(key, request, r, asked)).ok();
            if let Some(m) = m.upgrade() {
                m.wake()
            }
        });
    }
    /// Ask the stream's own server whether the next episode is there.
    fn find_next_url(&mut self) {
        let Some(Source::Url(u)) = self.q.now().cloned() else { return };
        if self.q.next().is_some() || !self.store.prefs.auto_next {
            return;
        }
        let (tx, m) = (self.tx.clone(), Arc::downgrade(&self.m));
        std::thread::spawn(move || {
            if let Some(next) = episodes::next_urls(&u).into_iter().find(|n| online::playable(n)) {
                tx.send(Msg::NextUrl(u, next)).ok();
                if let Some(m) = m.upgrade() {
                    m.wake()
                }
            }
        });
    }
}

// ---- input ---------------------------------------------------------------------------------------------------------

impl App {
    fn hit(&self) -> Option<Hit> {
        self.hits.iter().rev().find(|(r, _)| r.has(self.mouse.0, self.mouse.1)).map(|h| h.1)
    }
    fn mouse_moved(&mut self) {
        self.dirty = true;
        self.moved_at = Instant::now();
        if self.pointer_hidden {
            self.pointer_hidden = false;
            self.m.set("cursor-autohide", "no");
        }
        if self.vol_drag {
            return self.volume_to_mouse();
        }
        if let Some(p) = self.press {
            if (p.0 - self.mouse.0).abs() + (p.1 - self.mouse.1).abs() > 10.0 {
                self.press = None;
                if !self.now.full {
                    self.m.cmd(&["begin-vo-dragging"]).ok();
                }
            }
        }
        if self.scrub {
            return self.scrub_to("absolute+keyframes");
        }
        let hit = self.hit();
        match hit {
            Some(Hit::Row(i)) => {
                if let Some(p) = &mut self.panel {
                    p.focus = i
                }
            }
            Some(Hit::Card(i)) => {
                if let Some(p) = self.pages.last_mut() {
                    p.focus = i
                }
            }
            Some(Hit::Btn(i)) => self.focus = Focus::Btn(i),
            _ => {}
        }
        if self.playing {
            self.show_osc(true);
            if hit == Some(Hit::Bar) {
                self.ask_peek();
            }
        }
    }
    fn bar_time(&self) -> f64 {
        let Some(r) = self.hits.iter().find(|h| h.1 == Hit::Bar).map(|h| h.0) else { return 0.0 };
        ((self.mouse.0 - r.x) / r.w).clamp(0.0, 1.0) as f64 * self.now.dur
    }
    fn ask_peek(&mut self) {
        let t = self.bar_time();
        let Some(p) = self.q.now().and_then(Source::path).filter(|_| self.now.kind == Some(Kind::Video)) else { return };
        if (t - self.peek_asked).abs() > self.now.dur / 300.0 {
            self.thumbs.peek(p, t);
            self.peek_asked = t;
        }
    }
    fn scrub_to(&mut self, how: &str) {
        self.go_to(self.bar_time(), how);
    }

    /// `state`: d down, u up, r repeat, p press without separate up.
    fn input(&mut self, key: &str, state: char) {
        self.dirty = true;
        if key == "MBTN_LEFT" {
            return self.click(state);
        }
        if state == 'u' {
            return;
        }
        let key = match key {
            "KP_ENTER" => "ENTER",
            "BS" | "GO_BACK" | "MBTN_BACK" => "ESC",
            "VOLUME_UP" | "=" => "+",
            "VOLUME_DOWN" => "-",
            "F11" => "f",
            "MUTE" => "m",
            "MENU" | "TAB" => "o",
            k => k,
        };
        // A held key must not race through a folder.
        if state == 'r'
            && self.playing
            && matches!(key, "n" | "h" | "NEXT" | "PREV" | "PGUP" | "PGDWN" | "MBTN_FORWARD" | "ESC" | "STOP")
            && self.panel.is_none()
        {
            return;
        }
        if key == "STOP" && self.playing {
            return self.stop_playback();
        }
        // Keys that mean the same everywhere.
        match key {
            "q" | "Ctrl+q" | "Ctrl+w" => {
                self.m.cmd(&["quit"]).ok();
                return;
            }
            "F1" | "?" => {
                if self.panel.as_ref().is_some_and(|p| p.kind == PanelKind::Help) {
                    self.close_panel();
                } else {
                    self.toast = None;
                    self.open_panel(PanelKind::Help);
                }
                return;
            }
            "f" => {
                self.m.cmd(&["cycle", "fullscreen"]).ok();
                return;
            }
            "MBTN_LEFT_DBL" => {
                if self.hit().is_none() && self.panel.is_none() {
                    self.m.cmd(&["cycle", "fullscreen"]).ok();
                }
                return;
            }
            "Ctrl+v" => {
                let t = self.m.get("clipboard/text").as_str().unwrap_or("").trim().to_string();
                if !t.is_empty() {
                    self.open(&t)
                }
                return;
            }
            "+" => return self.volume(5.0),
            "-" => return self.volume(-5.0),
            "m" => {
                self.m.cmd(&["cycle", "mute"]).ok();
                self.now.mute ^= true;
                self.vol_at = Some(Instant::now());
                return;
            }
            _ => {}
        }
        if self.share {
            self.share = false;
        } else if self.panel.is_some() {
            self.panel_key(key);
        } else if self.playing {
            self.player_key(key);
        } else {
            self.browse_key(key);
        }
    }
    fn click(&mut self, state: char) {
        if state == 'u' {
            if std::mem::take(&mut self.vol_drag) {
                return;
            }
            if self.scrub {
                self.scrub = false;
                return self.scrub_to("absolute+exact");
            }
            if self.press.take().is_some() && self.playing {
                self.pause();
            }
            return;
        }
        if state == 'r' {
            return;
        }
        let hit = self.hit();
        self.top = None;
        // The second half of a double click must not hit what the first half brought up.
        if self.panel.as_ref().is_some_and(|p| p.at.elapsed() < Duration::from_millis(300))
            && matches!(hit, Some(Hit::Row(_) | Hit::Step(..)))
        {
            return;
        }
        if let Some(Hit::Top(t)) = hit {
            self.push_top(t);
        } else if self.share {
            self.share = false;
        } else if self.panel.is_some() {
            match hit {
                Some(Hit::Row(i) | Hit::Step(i, _)) => {
                    if let Some(p) = &mut self.panel {
                        p.focus = i
                    }
                    let how = self.rows().get(i).map_or(How::Plain, |r| r.how);
                    match hit {
                        Some(Hit::Step(_, dir)) => self.act_row(dir),
                        // Values change by their two buttons, not by a click somewhere on the row.
                        _ if matches!(how, How::Steps | How::Turn) => {}
                        _ => self.act_row(0),
                    }
                }
                // Beside the menu means "away with it"; on the menu, between its rows, means nothing.
                _ if self.playing && self.at().0 < self.view().0 - self.panel_width() => {
                    for _ in 0..5 {
                        if self.panel.is_some() {
                            self.close_panel();
                        }
                    }
                }
                _ => {}
            }
        } else {
            match hit {
                Some(Hit::Card(i)) => {
                    if let Some(p) = self.pages.last_mut() {
                        p.focus = i
                    }
                    self.activate();
                }
                Some(Hit::Btn(i)) => self.push_button(i),
                Some(Hit::Offer) => self.accept(),
                Some(Hit::Vol) => {
                    self.vol_drag = true;
                    self.volume_to_mouse();
                }
                Some(Hit::Bar) => {
                    self.scrub = true;
                    self.scrub_to("absolute+keyframes");
                }
                _ => self.press = Some(self.mouse),
            }
        }
    }

    fn browse_key(&mut self, key: &str) {
        if key == "WHEEL_UP" || key == "WHEEL_DOWN" {
            let (w, h) = self.content();
            if let Some(p) = self.pages.last_mut() {
                let l = p.layout(w);
                p.wheel(if key == "WHEEL_UP" { -140.0 } else { 140.0 }, &l, h);
            }
            return;
        }
        let key = match Self::along(key) {
            "MBTN_RIGHT" => "ESC",
            k => k,
        };
        if let Some(i) = self.top {
            let b = self.top_buttons();
            match key {
                "LEFT" => self.top = Some(i.saturating_sub(1)),
                "RIGHT" => self.top = Some((i + 1).min(b.len().saturating_sub(1))),
                "DOWN" | "ESC" => self.top = None,
                "ENTER" | "SPACE" => {
                    self.top = None;
                    if let Some(t) = b.get(i) {
                        self.push_top(*t);
                    }
                }
                _ => {}
            }
            return;
        }
        match key {
            "ENTER" | "SPACE" => self.activate(),
            "PLAYPAUSE" | "PLAY" | "p" => {
                // Play what is under the focus, folders included.
                match self.pages.last().and_then(|p| p.cards.get(p.focus)).map(|c| c.act.clone()) {
                    Some(Act::Open(d)) => self.run(Act::PlayAll(d)),
                    Some(a) => self.run(a),
                    None => {}
                }
            }
            "ESC" => {
                if self.pages.len() > 1 {
                    self.pages.pop();
                    self.refresh();
                } else {
                    self.m.cmd(&["quit"]).ok();
                }
            }
            "o" => self.panel = Panel::new(PanelKind::Settings, 0),
            "PGUP" | "PGDWN" => {
                for _ in 0..3 {
                    self.browse_key(if key == "PGUP" { "UP" } else { "DOWN" })
                }
            }
            _ => {
                let (w, h) = self.content();
                if let Some(p) = self.pages.last_mut() {
                    let l = p.layout(w);
                    let moved = p.go(key, &l);
                    p.follow(&l, h);
                    if key == "UP" && !moved {
                        self.top = Some(0);
                    }
                }
            }
        }
    }
    /// Full screen has no title bar, so JFP brings its own buttons. A window has Windows' own.
    fn top_buttons(&self) -> Vec<Top> {
        let mut v = Vec::new();
        if !self.playing && self.panel.is_none() && !self.share {
            if matches!(self.upd, Upd::Found(_) | Upd::Ready(..)) {
                v.push(Top::Update);
            }
            v.push(Top::Settings);
        }
        if self.now.full {
            v.push(Top::Minimise);
            if !self.playing {
                v.push(Top::Window);
            }
            v.push(Top::Close);
        }
        v
    }
    fn push_top(&mut self, t: Top) {
        match t {
            Top::Back if self.share => self.share = false,
            Top::Back if self.panel.is_some() => self.close_panel(),
            Top::Back if self.playing => self.leave(),
            Top::Back => self.browse_key("ESC"),
            Top::Update => self.do_update(),
            Top::Settings => self.panel = Panel::new(PanelKind::Settings, 0),
            Top::Minimise => {
                self.m.set("window-minimized", "yes");
            }
            Top::Window => {
                self.m.set("fullscreen", "no");
            }
            Top::Close => {
                self.m.cmd(&["quit"]).ok();
            }
        }
        self.dirty = true;
    }
    fn activate(&mut self) {
        if let Some(a) = self.pages.last().and_then(|p| p.cards.get(p.focus)).map(|c| c.act.clone()) {
            self.run(a);
        }
    }
    fn run(&mut self, a: Act) {
        match a {
            Act::Open(d) => {
                let p = Page::folder(&d, &self.store, None);
                self.pages.push(p);
            }
            Act::PlayAll(d) => {
                let files = media::walk(&d);
                if files.is_empty() {
                    return self.say(tr("Nothing to play in this folder"));
                }
                self.external = false;
                self.play(files.into_iter().map(Source::File).collect(), 0);
            }
            Act::Play(f) => {
                let (files, at) = media::around(&f);
                self.external = false;
                self.play(files.into_iter().map(Source::File).collect(), at);
            }
        }
    }

    fn buttons(&self) -> Vec<Btn> {
        let image = self.now.kind == Some(Kind::Image);
        let mut b = if image {
            vec![Btn::Prev, Btn::Play, Btn::Stop, Btn::Next]
        } else {
            vec![Btn::Prev, Btn::Back10, Btn::Play, Btn::Stop, Btn::Fwd10, Btn::Next, Btn::Vol]
        };
        if self.view().0 < 1640.0 {
            b.retain(|b| !matches!(b, Btn::Back10 | Btn::Fwd10));
        }
        if self.q.items.len() > 1 && !image {
            b.push(Btn::List);
        }
        if self.now.kind == Some(Kind::Video) {
            b.push(Btn::Info);
        }
        if self.now.kind == Some(Kind::Video) {
            b.extend([Btn::Subs, Btn::Audio]);
        }
        b.extend([Btn::Options, Btn::Full]);
        b
    }
    fn push_button(&mut self, i: usize) {
        self.show_osc(true);
        match self.buttons().get(i) {
            Some(Btn::Prev) => self.jump(-1),
            Some(Btn::Play) => self.pause(),
            Some(Btn::Stop) => self.stop_playback(),
            Some(Btn::Next) => self.jump(1),
            Some(Btn::Back10) => self.seek(-1.0),
            Some(Btn::Vol) => {
                self.m.cmd(&["cycle", "mute"]).ok();
                self.now.mute ^= true;
            }
            Some(Btn::Fwd10) => self.seek(1.0),
            Some(Btn::List) => self.open_panel(PanelKind::List),
            Some(Btn::Info) => self.open_about(),
            Some(Btn::Subs) => self.open_panel(PanelKind::Subs),
            Some(Btn::Audio) => self.open_panel(PanelKind::Audio),
            Some(Btn::Options) => self.open_panel(PanelKind::Options),
            Some(Btn::Full) => {
                self.m.cmd(&["cycle", "fullscreen"]).ok();
            }
            None => {}
        }
    }
    /// The remote is on the volume button: up and down change it.
    fn on_volume(&self) -> bool {
        self.osc && matches!(self.focus, Focus::Btn(i) if self.buttons().get(i) == Some(&Btn::Vol))
    }
    fn player_key(&mut self, key: &str) {
        let image = self.now.kind == Some(Kind::Image);
        match key {
            "SPACE" | "p" | "k" | "PLAYPAUSE" => self.pause(),
            "PLAY" => {
                if self.now.pause {
                    self.pause()
                }
            }
            "PAUSE" => {
                if !self.now.pause {
                    self.pause()
                }
            }
            "ENTER" => match (self.osc, self.focus) {
                (true, Focus::Btn(i)) => self.push_button(i),
                _ if self.offer().is_some() => self.accept(),
                _ => self.pause(),
            },
            "LEFT" | "RIGHT" => {
                let d = if key == "LEFT" { -1 } else { 1 };
                match self.focus {
                    Focus::Btn(i) if self.osc => {
                        let n = self.buttons().len() as isize;
                        self.focus = Focus::Btn((i as isize + d).clamp(0, n - 1) as usize);
                        self.show_osc(true);
                    }
                    _ => self.seek(d as f64),
                }
            }
            "UP" | "DOWN" if self.on_volume() => {
                self.volume(if key == "UP" { 5.0 } else { -5.0 });
                self.show_osc(true);
            }
            "DOWN" => {
                if self.osc && (self.focus == Focus::Bar) {
                    self.focus = Focus::Btn(self.buttons().iter().position(|b| *b == Btn::Play).unwrap_or(0))
                }
                self.show_osc(true);
            }
            "UP" => {
                let hide = self.osc && self.focus == Focus::Bar && self.now.kind != Some(Kind::Audio) && !self.now.pause;
                self.focus = Focus::Bar;
                self.show_osc(!hide);
            }
            "WHEEL_UP" | "WHEEL_DOWN" | "PGUP" | "PGDWN" if self.menu_closed.elapsed() < Duration::from_millis(700) => {
                // Still scrolling the menu that just closed.
                self.menu_closed = Instant::now();
            }
            "ESC" => self.leave(),
            "FORWARD" | "l" => self.seek(1.0),
            "REWIND" | "j" => self.seek(-1.0),
            "i" => self.open_about(),
            "e" if self.q.items.len() > 1 => self.open_panel(PanelKind::List),
            "n" | "NEXT" | "PGDWN" | "MBTN_FORWARD" => self.jump(1),
            "h" | "PREV" | "PGUP" => self.jump(-1),
            "WHEEL_UP" if image => self.jump(-1),
            "WHEEL_DOWN" if image => self.jump(1),
            "WHEEL_UP" | "WHEEL_DOWN" => {
                let d = if key == "WHEEL_UP" { 1.0 } else { -1.0 };
                let near = matches!(self.hit(), Some(Hit::Vol))
                    || matches!(self.hit(), Some(Hit::Btn(i)) if self.buttons().get(i) == Some(&Btn::Vol));
                if near {
                    self.volume(5.0 * d);
                    self.show_osc(true);
                } else {
                    self.nudge(d);
                }
            }
            "0" | "HOME" => {
                self.go_to(0.0, "absolute");
            }
            "END" => {}
            "s" | "c" => self.cycle_subs(),
            "v" => {
                let on = self.m.get("sid").as_i64().is_some();
                if on {
                    self.choose_sub(None)
                } else {
                    self.cycle_subs()
                }
            }
            "a" => {
                self.m.cmd(&["cycle", "audio"]).ok();
                let id = self.m.get("aid").as_i64();
                let t = self.tracks("audio").into_iter().find(|t| t["id"].as_i64() == id);
                self.say(t.map_or(tr("No sound").into(), |t| trf("Sound: {}", &[&track_name(&t)])));
            }
            "z" | "x" => self.adjust(RowId::SubDelay, if key == "z" { -1 } else { 1 }),
            "[" | "]" => self.adjust(RowId::Speed, if key == "[" { -1 } else { 1 }),
            "," => {
                self.goal = None;
                self.m.cmd(&["frame-back-step"]).ok();
            }
            "." => {
                self.goal = None;
                self.m.cmd(&["frame-step"]).ok();
            }
            "r" => self.adjust(RowId::Rotate, 1),
            "o" | "MBTN_RIGHT" => self.open_panel(PanelKind::Options),
            _ => {}
        }
    }
    fn cycle_subs(&mut self) {
        let t = self.sub_tracks();
        if t.is_empty() {
            return self.say(tr("No subtitles found for this video"));
        }
        let cur = self.m.get("sid").as_i64();
        let i = cur.and_then(|c| t.iter().position(|t| t.id == c)).map_or(0, |i| i + 1);
        self.choose_sub(t.get(i).map(|t| t.id));
    }
    /// A choice made once is the choice for the next file too.
    fn choose_sub(&mut self, id: Option<i64>) {
        self.now.sub_chosen = true;
        self.m.set("sid", &id.map_or("no".into(), |i| i.to_string()));
        self.store.prefs.subs_on = id.is_some();
        let Some(t) = self.tracks("sub").into_iter().find(|t| id.is_some() && t["id"].as_i64() == id) else {
            return self.say(tr("Subtitles off"));
        };
        if let Some(c) = t["lang"].as_str().and_then(subs::lang_code) {
            self.store.prefs.sub_langs.retain(|l| l != c);
            self.store.prefs.sub_langs.insert(0, c.into());
        }
        self.say(trf("Subtitles: {}", &[&track_name(&t)]));
    }
}

fn track_name(t: &Value) -> String {
    let (lang, title) = (t["lang"].as_str().unwrap_or(""), t["title"].as_str().unwrap_or(""));
    let mut out = if lang.is_empty() { String::new() } else { subs::lang_name(lang) };
    if !title.is_empty() && !title.eq_ignore_ascii_case(&out) {
        out = if out.is_empty() { title.into() } else { format!("{out}, {title}") };
    }
    if out.is_empty() {
        out = trf("Track {}", &[&t["id"].as_i64().unwrap_or(0)]);
    }
    match t["demux-channel-count"].as_i64() {
        Some(n) if t["type"] == "audio" => format!(
            "{out} ({})",
            match n {
                1 => tr("mono").into(),
                2 => tr("stereo").into(),
                6 => "5.1".into(),
                8 => "7.1".into(),
                n => trf("{} channels", &[&n]),
            }
        ),
        _ => out,
    }
}

// ---- panels --------------------------------------------------------------------------------------------------------

const FITS: [(&str, &str, &str); 3] = [("Fit", "0", "yes"), ("Fill", "1", "yes"), ("Stretch", "0", "no")];

impl App {
    fn open_panel(&mut self, kind: PanelKind) {
        self.help_from_menu = false;
        self.panel = Panel::new(kind, 0);
        // Start on the active choice.
        let at = self.rows().iter().position(|r| r.on).unwrap_or(0);
        self.panel = Panel::new(kind, at);
        self.show_osc(true);
    }
    fn close_panel(&mut self) {
        let from = self.panel.take().map(|p| p.kind);
        self.store.save();
        // The two lists belong to the subtitle menu: go back to where they were opened.
        let parent = match from {
            Some(PanelKind::Fonts) => Some((PanelKind::SubStyle, RowId::SubFont)),
            Some(PanelKind::Looks) => Some((PanelKind::SubStyle, RowId::SubLook)),
            Some(PanelKind::SubStyle) if self.playing => Some((PanelKind::Subs, RowId::StyleOpen)),
            Some(PanelKind::SubStyle) => Some((PanelKind::SubPrefs, RowId::StyleOpen)),
            Some(PanelKind::SubLang1) => Some((PanelKind::SubPrefs, RowId::SubLang)),
            Some(PanelKind::SubLang2) => Some((PanelKind::SubPrefs, RowId::SubLang2)),
            Some(PanelKind::SubPrefs) => Some((PanelKind::Settings, RowId::SubPrefsOpen)),
            Some(PanelKind::Speak) => Some((PanelKind::Settings, RowId::LangOpen)),
            Some(PanelKind::Help) if self.help_from_menu => {
                Some((if self.playing { PanelKind::Options } else { PanelKind::Settings }, RowId::HelpOpen))
            }
            Some(PanelKind::Help) => None,
            Some(k) => self.about_parent(k),
            None => None,
        };
        if let Some((kind, row)) = parent {
            self.panel = Panel::new(kind, 0);
            let at = self.rows().iter().position(|r| r.id == row).unwrap_or(0);
            self.panel = Panel::new(kind, at);
            return;
        }
        self.menu_closed = Instant::now();
        if from == Some(PanelKind::Ask) {
            self.m.set("pause", "no");
        }
        if self.playing {
            self.show_osc(true);
        } else {
            self.refresh();
        }
    }
    /// Left and right on the remote, as seen in a mirrored interface.
    fn along(key: &str) -> &str {
        match key {
            "LEFT" if lang::now().rtl => "RIGHT",
            "RIGHT" if lang::now().rtl => "LEFT",
            k => k,
        }
    }
    /// Where the pointer is, in the same mirror.
    fn at(&self) -> (f32, f32) {
        (if lang::now().rtl { self.view().0 - self.mouse.0 } else { self.mouse.0 }, self.mouse.1)
    }
    fn panel_key(&mut self, key: &str) {
        let key = Self::along(key);
        let n = self.rows().len();
        let Some(p) = &mut self.panel else { return };
        match key {
            "WHEEL_UP" | "WHEEL_DOWN" => {
                p.scroll += if key == "WHEEL_UP" { -132.0 } else { 132.0 };
                return;
            }
            // Past the first or last row the text itself moves.
            "UP" if p.focus == 0 || n == 0 => p.scroll -= 132.0,
            "DOWN" if p.focus + 1 >= n => p.scroll += 132.0,
            "PGUP" | "PGDWN" if n == 0 => p.scroll += if key == "PGUP" { -500.0 } else { 500.0 },
            "UP" | "DOWN" | "PGUP" | "PGDWN" | "HOME" | "END" => {
                let to = match key {
                    "UP" => p.focus - 1,
                    "DOWN" => p.focus + 1,
                    "PGUP" => p.focus.saturating_sub(8),
                    "PGDWN" => p.focus + 8,
                    "HOME" => 0,
                    _ => n,
                };
                (p.focus, p.reveal) = (to.min(n.saturating_sub(1)), true);
            }
            "LEFT" => self.act_row(-1),
            "RIGHT" => self.act_row(1),
            "ENTER" | "SPACE" => self.act_row(0),
            "ESC" | "MBTN_RIGHT" | "o" | "s" | "i" => self.close_panel(),
            _ => {}
        }
        self.preview();
    }
    /// In the font and style lists, what is under the focus is on the film right away.
    fn preview(&mut self) {
        let Some(p) = &self.panel else { return };
        let (kind, i) = (p.kind, p.focus);
        match kind {
            PanelKind::Fonts => {
                if let Some(f) = style::fonts().into_iter().nth(i) {
                    self.store.prefs.sub_font = f;
                    self.style_subs();
                }
            }
            PanelKind::Looks => {
                self.store.prefs.sub_look = i;
                self.style_subs();
            }
            _ => {}
        }
    }
    fn num(&self, prop: &str) -> f64 {
        self.m.get(prop).as_f64().unwrap_or(0.0)
    }
    fn rows(&self) -> Vec<Row> {
        let mut v: Vec<Row> = Vec::new();
        let stem =
            self.q.now().and_then(Source::path).and_then(|p| p.file_stem()).map(|s| s.to_string_lossy().to_lowercase()).unwrap_or_default();
        let mut pick = |id, label: String, on| {
            let (label, mut value) = label
                .split_once('\u{1}')
                .or_else(|| label.split_once(", "))
                .map_or((label.clone(), String::new()), |(a, b)| (a.to_string(), b.to_string()));
            // "Film.2020.he.srt" next to "Film.2020.mkv" only needs to say "he.srt".
            if let Some(rest) = value.to_lowercase().strip_prefix(&stem).filter(|r| r.len() > 4 && !stem.is_empty()) {
                value = rest.trim_start_matches(['.', ' ', '-', '_']).to_string();
            }
            v.push(Row { id, label, value: value.chars().take(30).collect(), how: How::Plain, on })
        };
        let kind = self.panel.as_ref().map_or(PanelKind::Options, |p| p.kind);
        let pr = &self.store.prefs;
        let expanded = self.panel.as_ref().is_some_and(|p| p.expanded);
        let cur = |p: &str| self.m.get(p).as_i64();
        match kind {
            PanelKind::Subs => {
                let sid = cur("sid");
                pick(RowId::SubOff, tr("Off").into(), sid.is_none());
                let tracks = self.tracks("sub");
                let languages = tracks.iter().map(|t| t["lang"].as_str().unwrap_or("")).collect::<Vec<_>>();
                let active = tracks.iter().position(|t| t["id"].as_i64() == sid);
                let (order, more) = subs::menu(&languages, &pr.sub_langs, active, expanded);
                for i in order {
                    let t = &tracks[i];
                    let id = t["id"].as_i64().unwrap_or(0);
                    pick(RowId::Sub(id), track_name(t), sid == Some(id));
                }
                if more {
                    pick(RowId::MoreLanguages, tr("More").into(), false);
                }
                if online::key().is_some() && !self.missing_subs().is_empty() {
                    pick(RowId::SubFind, trf("Find {} online", &[&subs::lang_name(&self.missing_subs()[0])]), false);
                }
            }
            PanelKind::Audio => {
                let aid = cur("aid");
                for t in self.tracks("audio") {
                    let id = t["id"].as_i64().unwrap_or(0);
                    let name = track_name(&t);
                    let label = if self.now.audio_count > 1 { format!("{id} · {name}") } else { name };
                    pick(RowId::Aud(id), label, aid == Some(id));
                }
            }
            PanelKind::Fonts => {
                for (i, f) in style::fonts().into_iter().enumerate() {
                    pick(RowId::Font(i), f.trim_end_matches(" Semibold").to_string(), f == pr.sub_font);
                }
            }
            PanelKind::Looks => {
                for (i, l) in style::LOOKS.iter().enumerate() {
                    pick(RowId::Look(i), tr(l.name).into(), i == pr.sub_look);
                }
            }
            PanelKind::Help => {
                for (what, keys) in HELP {
                    pick(RowId::Key, format!("{}\u{1}{}", tr(what), tr(keys)), false);
                }
            }
            PanelKind::List => {
                for (i, s) in self.q.items.iter().enumerate() {
                    pick(RowId::Go(i), pretty(&s.key()).replace(", ", " "), i == self.q.at);
                }
            }
            PanelKind::Ask => {
                pick(RowId::AskYes, tr("Always").into(), false);
                pick(RowId::AskLater, tr("Not now").into(), false);
                pick(RowId::AskNever, tr("Never").into(), false);
            }
            PanelKind::Speak => {
                for (i, l) in lang::ALL.iter().enumerate() {
                    pick(RowId::SetLang(i), l.name.into(), l.code == lang::now().code);
                }
            }
            PanelKind::SubLang1 | PanelKind::SubLang2 => {
                let now = pr.sub_langs.get((kind == PanelKind::SubLang2) as usize).map_or("", |l| l);
                let choices = self.sub_lang_choices(kind);
                let start = usize::from(kind == PanelKind::SubLang2);
                if start == 1 {
                    pick(RowId::SetLang(0), tr("None").into(), now.is_empty());
                }
                let languages = &choices[start..];
                let active = languages.iter().position(|&c| c == now);
                let (order, more) = subs::menu(languages, &pr.sub_langs, active, expanded);
                for i in order {
                    pick(RowId::SetLang(i + start), subs::lang_name(languages[i]), languages[i] == now);
                }
                if more {
                    pick(RowId::MoreLanguages, tr("More").into(), false);
                }
            }
            k => v.extend(self.about_rows(k)),
        }
        let mut add = |id, how, label: &str, value: String| v.push(Row { id, label: label.into(), value, how, on: false });
        let (steps, turn, open) = (How::Steps, How::Turn, How::Open);
        // Neither on nor off until the question was answered.
        let maybe = |v: Option<bool>| (How::Switch(v == Some(true)), if v.is_none() { tr("Ask me").to_string() } else { String::new() });
        match kind {
            PanelKind::Subs => add(RowId::StyleOpen, open, tr("Size, font and position"), String::new()),
            PanelKind::SubStyle => {
                add(RowId::SubSize, steps, tr("Size"), format!("{:.0}%", pr.sub_scale * 100.0));
                add(RowId::SubFont, open, tr("Font"), pr.sub_font.trim_end_matches(" Semibold").into());
                add(RowId::SubLook, open, tr("Style"), tr(style::LOOKS[pr.sub_look % style::LOOKS.len()].name).into());
                add(RowId::SubColor, turn, tr("Color"), tr(style::COLORS[pr.sub_color % style::COLORS.len()].0).into());
                add(RowId::SubPlace, turn, tr("Position"), tr(style::PLACES[pr.sub_place % style::PLACES.len()].0).into());
                add(RowId::SubAlign, turn, tr("Side"), tr(style::SIDES[pr.sub_align % style::SIDES.len()].0).into());
                if self.playing {
                    add(RowId::SubDelay, steps, tr("Timing"), trf("{} s", &[&format!("{:+.1}", self.num("sub-delay"))]));
                }
            }
            PanelKind::Audio => {
                add(RowId::Volume, steps, tr("Volume"), format!("{:.0}", self.now.volume));
                add(RowId::AudDelay, steps, tr("Timing"), trf("{} s", &[&format!("{:+.1}", self.num("audio-delay"))]));
            }
            PanelKind::Options => {
                if self.now.kind == Some(Kind::Image) {
                    add(RowId::Photo, steps, tr("Time per photo"), trf("{} s", &[&pr.photo_secs]));
                } else {
                    add(RowId::Speed, steps, tr("Speed"), format!("{:.2}×", self.now.speed));
                }
                if self.now.chapters.len() > 1 {
                    let c = self.num("chapter") as i64 + 1;
                    add(RowId::Chapter, turn, tr("Chapter"), trf("{} of {}", &[&c.max(1), &self.now.chapters.len()]));
                }
                if self.now.kind != Some(Kind::Audio) {
                    add(RowId::Fit, turn, tr("Picture"), tr(FITS[self.now.fit].0).into());
                    add(RowId::Rotate, turn, tr("Rotate"), format!("{:.0}°", self.num("video-rotate")));
                }
                let repeat = match self.q.repeat {
                    Repeat::Off => tr("Off"),
                    Repeat::One => tr("This one"),
                    Repeat::All => tr("All"),
                };
                add(RowId::Repeat, turn, tr("Repeat"), repeat.into());
                add(RowId::Shuffle, How::Switch(self.q.shuffled()), tr("Shuffle"), String::new());
                add(RowId::AutoNext, How::Switch(pr.auto_next), tr("Play the next file"), String::new());
                if self.now.kind == Some(Kind::Video) {
                    add(RowId::AboutOpen, open, tr("What is this?"), "I".into());
                }
                add(RowId::HelpOpen, open, tr("All shortcuts"), "F1".into());
            }
            PanelKind::SubPrefs => {
                add(RowId::SubsOn, How::Switch(pr.subs_on), tr("Show subtitles"), String::new());
                add(RowId::SubLang, open, tr("Subtitle language"), pr.sub_langs.first().map_or("English".into(), |l| subs::lang_name(l)));
                let second = pr.sub_langs.get(1).map_or(tr("None").to_string(), |l| subs::lang_name(l));
                add(RowId::SubLang2, open, tr("Second choice"), second);
                if online::key().is_none() {
                    add(RowId::SubOnline, open, tr("Download missing subtitles"), tr("Needs a key").into());
                } else {
                    let (how, v) = maybe(pr.sub_online);
                    add(RowId::SubOnline, how, tr("Download missing subtitles"), v);
                }
                add(RowId::StyleOpen, open, tr("Size, font and position"), String::new());
            }
            PanelKind::Settings => {
                add(RowId::LangOpen, open, tr("Language"), lang::now().name.into());
                add(RowId::SubPrefsOpen, open, tr("Subtitles"), String::new());
                add(RowId::Fullscreen, How::Switch(pr.fullscreen), tr("Start full screen"), String::new());
                add(RowId::AutoNext, How::Switch(pr.auto_next), tr("Play the next file"), String::new());
                add(RowId::ResumeVideos, How::Switch(pr.resume_videos), tr("Resume videos"), String::new());
                let (how, v) = maybe(pr.info_online);
                add(RowId::AboutOnline, how, tr("Look up movies and shows"), v);
                add(RowId::Photo, steps, tr("Time per photo"), trf("{} s", &[&pr.photo_secs]));
                if platform::screens() > 1 {
                    let on = pr.screen.map_or(tr("Main display").to_string(), |s| trf("Display {}", &[&(s + 1)]));
                    add(RowId::Screen, turn, tr("Show on"), on);
                }
                add(RowId::AutoUpdate, How::Switch(pr.auto_update), tr("Update by itself"), String::new());
                let update = match &self.upd {
                    Upd::Found(r) => trf("Update to {}", &[&r.version]),
                    Upd::Working(p) => trf("Updating, {}%", &[&p]),
                    Upd::Ready(v, _) => trf("Restart into {}", &[&v]),
                    _ => tr("Check for updates now").into(),
                };
                let plain = How::Plain;
                add(RowId::UpdateNow, plain, &update, String::new());
                if cfg!(windows) {
                    add(RowId::DefaultApp, plain, tr("Make JFP the default player"), String::new());
                }
                add(RowId::HelpOpen, open, tr("All shortcuts"), "F1".into());
                add(RowId::Share, open, tr("Share JFP"), String::new());
                add(RowId::Info, plain, concat!("JFP ", env!("CARGO_PKG_VERSION")), tr("Free software, GPL-3.0").into());
            }
            _ => {}
        }
        v
    }
    fn act_row(&mut self, dir: i32) {
        let Some(i) = self.panel.as_ref().map(|p| p.focus) else { return };
        let Some(r) = self.rows().into_iter().nth(i) else { return };
        match r.how {
            // OK says nothing about which way.
            How::Steps if dir == 0 => return,
            How::Plain if dir != 0 => return,
            How::Open if dir < 0 => return,
            _ => {}
        }
        match r.id {
            RowId::MoreLanguages => {
                if let Some(panel) = &mut self.panel {
                    panel.expanded = true;
                    panel.reveal = true;
                }
            }
            RowId::SubOff => self.choose_sub(None),
            RowId::Sub(id) => self.choose_sub(Some(id)),
            RowId::Aud(id) => {
                self.m.set("aid", &id.to_string());
                if let Some(t) = self.tracks("audio").into_iter().find(|t| t["id"].as_i64() == Some(id)) {
                    self.store.prefs.audio_lang = t["lang"].as_str().unwrap_or("").into();
                }
            }
            RowId::UpdateNow => self.do_update(),
            RowId::Go(i) => {
                self.close_panel();
                if i != self.q.at {
                    self.remember();
                    self.start(i);
                }
            }
            RowId::SubFind => {
                self.close_panel();
                self.hunt_subs(true);
            }
            RowId::AskYes | RowId::AskNever | RowId::AskLater => {
                let yes = r.id == RowId::AskYes;
                if r.id != RowId::AskLater {
                    // One question for both. An earlier answer about subtitles stays.
                    self.store.prefs.info_online = Some(yes);
                    self.store.prefs.sub_online = self.store.prefs.sub_online.or(Some(yes));
                }
                self.close_panel();
                self.m.set("pause", "no");
                if yes {
                    self.look_online();
                }
            }
            RowId::Share => (self.panel, self.share) = (None, true),
            RowId::DefaultApp => {
                #[cfg(windows)]
                {
                    if !platform::registered() {
                        if let Err(e) = platform::register() {
                            return self.say(e);
                        }
                    }
                    // Windows only lets the person choose, on its own page.
                    platform::open_page("ms-settings:defaultapps?registeredAppUser=JFP");
                    self.m.set("fullscreen", "no");
                }
            }
            RowId::Info | RowId::Key => {}
            RowId::HelpOpen => {
                self.open_panel(PanelKind::Help);
                self.help_from_menu = true;
            }
            id if self.about_act(id) => {}
            RowId::Font(_) | RowId::Look(_) => {
                // A click lands here without passing over the row first.
                self.preview();
                self.close_panel();
            }
            RowId::SubFont => self.open_panel(PanelKind::Fonts),
            RowId::SubLook => self.open_panel(PanelKind::Looks),
            RowId::StyleOpen => self.open_panel(PanelKind::SubStyle),
            RowId::SubPrefsOpen => self.open_panel(PanelKind::SubPrefs),
            RowId::LangOpen => self.open_panel(PanelKind::Speak),
            RowId::SubLang => self.open_panel(PanelKind::SubLang1),
            RowId::SubLang2 => self.open_panel(PanelKind::SubLang2),
            RowId::SetLang(n) => self.set_lang(n),
            id => self.adjust(id, if dir == 0 { 1 } else { dir }),
        }
        self.dirty = true;
    }
    /// Languages on offer in the two subtitle lists. The second list starts with "none" and leaves out the first choice.
    fn sub_lang_choices(&self, k: PanelKind) -> Vec<&'static str> {
        let first = self.store.prefs.sub_langs.first().map_or("en", |l| l);
        let none = (k == PanelKind::SubLang2).then_some("");
        none.into_iter().chain(subs::codes().into_iter().filter(|c| k == PanelKind::SubLang1 || *c != first)).collect()
    }
    fn set_lang(&mut self, n: usize) {
        let Some(k) = self.panel.as_ref().map(|p| p.kind) else { return };
        if k == PanelKind::Speak {
            lang::speak(lang::ALL.get(n).map_or("en", |l| l.code));
            self.store.prefs.lang = lang::now().code.into();
            // Every page below was written in the old language.
            self.pages.truncate(1);
            self.refresh();
            self.bitmaps.clear();
        } else if let Some(c) = self.sub_lang_choices(k).get(n).copied() {
            let old = &self.store.prefs.sub_langs;
            let (first, second) = if k == PanelKind::SubLang1 {
                (c.to_string(), old.get(1).cloned().filter(|l| l != c))
            } else {
                (old.first().cloned().unwrap_or_else(|| "en".into()), (!c.is_empty()).then(|| c.to_string()))
            };
            self.store.prefs.sub_langs = std::iter::once(first).chain(second).collect();
        }
        self.close_panel();
    }
    fn adjust(&mut self, id: RowId, d: i32) {
        let df = d as f64;
        let quiet = self.panel.is_some();
        let text = match id {
            RowId::SubSize => {
                let s = ((self.store.prefs.sub_scale * 10.0).round() + df).clamp(4.0, 30.0) / 10.0;
                self.store.prefs.sub_scale = s;
                self.m.set("sub-scale", &s.to_string());
                String::new()
            }
            RowId::SubColor | RowId::SubPlace | RowId::SubAlign => {
                let p = &mut self.store.prefs;
                let (v, n) = match id {
                    RowId::SubColor => (&mut p.sub_color, style::COLORS.len()),
                    RowId::SubPlace => (&mut p.sub_place, style::PLACES.len()),
                    _ => (&mut p.sub_align, style::SIDES.len()),
                };
                *v = (*v as i32 + d).rem_euclid(n as i32) as usize;
                self.style_subs();
                String::new()
            }
            RowId::SubDelay | RowId::AudDelay => {
                let p = if id == RowId::SubDelay { "sub-delay" } else { "audio-delay" };
                let v = ((self.num(p) * 10.0).round() + df) / 10.0;
                self.m.set(p, &v.to_string());
                let v = format!("{v:+.1}");
                if id == RowId::SubDelay {
                    trf("Subtitle timing {} s", &[&v])
                } else {
                    trf("Sound timing {} s", &[&v])
                }
            }
            RowId::Volume => {
                self.volume(5.0 * df);
                return;
            }
            RowId::Speed => {
                let v = ((self.now.speed * 20.0).round() + df * if self.now.speed >= 2.0 { 10.0 } else { 5.0 }).clamp(5.0, 80.0) / 20.0;
                self.now.speed = v;
                self.m.set("speed", &v.to_string());
                trf("Speed {}×", &[&format!("{v:.2}")])
            }
            RowId::Fit => {
                self.now.fit = (self.now.fit as i32 + d).rem_euclid(3) as usize;
                let (_, pan, keep) = FITS[self.now.fit];
                self.m.set("panscan", pan);
                self.m.set("keepaspect", keep);
                String::new()
            }
            RowId::Rotate => {
                let v = (self.num("video-rotate") as i32 + 90 * d).rem_euclid(360);
                self.m.set("video-rotate", &v.to_string());
                trf("Rotated {}°", &[&v])
            }
            RowId::Repeat => {
                let all = [Repeat::Off, Repeat::One, Repeat::All];
                let i = all.iter().position(|r| *r == self.q.repeat).unwrap_or(0) as i32;
                self.q.repeat = all[(i + d).rem_euclid(3) as usize];
                self.line_up();
                String::new()
            }
            RowId::Shuffle => {
                self.q.shuffle(jiff::Timestamp::now().as_microsecond() as u64);
                self.line_up();
                String::new()
            }
            RowId::Chapter => {
                self.m.cmd(&["add", "chapter", &d.to_string()]).ok();
                String::new()
            }
            RowId::Photo => {
                let s = (self.store.prefs.photo_secs as i32 + d).clamp(1, 120);
                self.store.prefs.photo_secs = s as u32;
                self.m.set("image-display-duration", &s.to_string());
                String::new()
            }
            RowId::Fullscreen => {
                self.store.prefs.fullscreen ^= true;
                String::new()
            }
            RowId::ResumeVideos => {
                self.store.prefs.resume_videos ^= true;
                String::new()
            }
            RowId::AutoNext => {
                self.store.prefs.auto_next ^= true;
                if self.playing {
                    self.line_up()
                }
                String::new()
            }
            RowId::SubsOn => {
                self.store.prefs.subs_on ^= true;
                String::new()
            }
            RowId::AutoUpdate => {
                self.store.prefs.auto_update ^= true;
                String::new()
            }
            RowId::AboutOnline => {
                self.store.prefs.info_online = Some(self.store.prefs.info_online != Some(true));
                String::new()
            }
            RowId::SubOnline => {
                if online::key().is_none() {
                    let copied = self.m.get("clipboard/text").as_str().unwrap_or("").trim().to_string();
                    if online::save_key(&copied) {
                        self.store.prefs.sub_online = Some(true);
                        self.say(tr("Key saved. Missing subtitles are found from now on"));
                    } else if d > 0 {
                        self.say(tr("Copy your free API key from the page that opened, then press this again"));
                        platform::open_page("https://www.opensubtitles.com/en/consumers");
                        self.m.set("fullscreen", "no");
                    }
                } else {
                    self.store.prefs.sub_online = Some(self.store.prefs.sub_online != Some(true));
                }
                if self.store.prefs.sub_online == Some(true) {
                    self.hunt_subs(false);
                }
                String::new()
            }
            RowId::Screen => {
                let n = platform::screens() as i32;
                let s = (self.store.prefs.screen.map_or(0, |s| s as i32) + d).rem_euclid(n) as usize;
                self.store.prefs.screen = Some(s);
                self.use_screen(s);
                String::new()
            }
            _ => String::new(),
        };
        if !quiet && !text.is_empty() {
            self.say(text);
        }
    }
}

// ---- drawing -------------------------------------------------------------------------------------------------------

impl App {
    /// Screen pixels per design unit. Designed at 1080 lines; small windows keep text readable.
    fn scale(&self) -> f32 {
        (self.px.1 / 1080.0).clamp(0.5, 8.0).min((self.px.0 / 1000.0).max(0.4))
    }
    fn view(&self) -> (f32, f32) {
        let s = self.scale();
        ((self.px.0 / s).round(), (self.px.1 / s).round())
    }
    /// Margins keep clear of TV overscan.
    fn margin(&self) -> f32 {
        (self.view().0 * 0.05).max(32.0)
    }
    /// Size of the scrolling card area.
    fn content(&self) -> (f32, f32) {
        let (w, h) = self.view();
        (w - 2.0 * self.margin(), h - self.header(self.pages.last().is_some_and(|p| p.dir.is_none())))
    }
    /// Space above the cards. The home screen gets a large picture when there is room for one.
    fn header(&self, home: bool) -> f32 {
        if home && self.view().1 >= 880.0 {
            456.0
        } else {
            HEADER
        }
    }

    fn draw(&mut self) {
        if self.px.0 < 50.0 || self.px.1 < 50.0 {
            return;
        }
        let (w, h) = self.view();
        let fonts = std::mem::replace(&mut self.fonts, Fonts::new());
        let mut d = Draw::new(&fonts);
        let mut slots = Vec::new();
        self.hits.clear();
        if !self.playing {
            d.rect(Rect::new(0.0, 0.0, w, h), draw::BG, 1.0);
        }
        if self.share {
            self.draw_share(&mut d, w, h);
        } else if self.playing {
            self.draw_player(&mut d, w, h, &mut slots);
        } else if self.panel.is_some() {
            self.mirrored(&mut d, w, &mut slots, |a, d, s| a.draw_panel(d, w, h, true, s));
        } else {
            self.mirrored(&mut d, w, &mut slots, |a, d, s| a.draw_page(d, w, h, s));
        }
        self.mirrored(&mut d, w, &mut slots, |a, d, _| a.draw_top(d, w));
        self.mirrored(&mut d, w, &mut slots, |a, d, _| a.draw_toast(d, w));
        self.draw_volume(&mut d, w);
        let out = std::mem::take(&mut d.out);
        drop(d);
        self.fonts = fonts;
        self.m.cmd(&["osd-overlay", "1", "ass-events", &out, &format!("{w:.0}"), &format!("{h:.0}"), "0", "no", "no"]).ok();
        self.place(slots);
    }
    /// Draw, and turn everything around for a language written from right to left. What was drawn stays where the eye
    /// of its reader looks first, and so do the places that can be clicked. The player's own controls are never turned:
    /// time runs from left to right everywhere.
    fn mirrored(&mut self, d: &mut Draw, w: f32, slots: &mut Vec<Slot>, f: impl FnOnce(&mut App, &mut Draw, &mut Vec<Slot>)) {
        let (hits, pics) = (self.hits.len(), slots.len());
        d.mirror = lang::now().rtl.then_some(w);
        f(self, d, slots);
        if d.mirror.take().is_some() {
            for h in &mut self.hits[hits..] {
                h.0 = draw::flip(h.0, Some(w));
            }
            for s in &mut slots[pics..] {
                s.x = self.px.0 as i32 - s.x - s.w as i32;
            }
        }
    }
    /// Words on the update button, and how wide that makes it.
    fn update_button(&self) -> (&'static str, f32) {
        let label = if matches!(self.upd, Upd::Ready(..)) { tr("Restart to update") } else { tr("Update") };
        (label, self.type_.width(label, 24.0, W::Semi) + 78.0)
    }
    /// Back on the left, the window's buttons on the right.
    fn draw_top(&mut self, d: &mut Draw, w: f32) {
        let menu = self.playing && self.panel.is_some();
        if self.playing && !self.osc && !menu && self.now.kind != Some(Kind::Audio) {
            return;
        }
        // On a picture the buttons need ground to stand on.
        let ground = self.playing && !menu;
        let mut put = |app: &mut App, t: Top, r: Rect, far: Rect, on: bool| {
            let over = app.mouse_in && !app.pointer_hidden && far.has(app.at().0, app.at().1);
            if on {
                d.round(r, 12.0, draw::ACCENT, 1.0);
            } else if over {
                d.round(r, 12.0, draw::RAISED, 1.0);
            } else if ground {
                d.round(r, 12.0, draw::BG, 0.6);
            }
            let ink = if on { draw::BG } else { draw::HI };
            let ic = match t {
                Top::Back => icon::BACK,
                Top::Update => icon::DOWN,
                Top::Settings => icon::GEAR,
                Top::Minimise => icon::MINIMISE,
                Top::Window => icon::WINDOW,
                Top::Close => icon::CLOSE,
            };
            if t == Top::Update {
                let (label, _) = app.update_button();
                d.icon(ic, r.x + 30.0, r.cy(), 26.0, if on { ink } else { draw::ACCENT });
                d.text(r.x + 54.0, r.cy(), 24.0, W::Semi, ink, Al::Left, label);
            } else {
                d.icon(ic, r.cx(), r.cy(), 28.0, ink);
            }
            app.hits.push((far, Hit::Top(t)));
        };
        let (y, size) = (TOP - 28.0, 56.0);
        let b = self.top_buttons();
        let mut x = w - 24.0;
        for (i, t) in b.iter().enumerate().rev() {
            let bw = if *t == Top::Update { self.update_button().1 } else { size };
            x -= bw;
            let r = Rect::new(x, y, bw, size);
            // The last one reaches into the corner: throw the mouse there and click.
            let far = if i + 1 == b.len() {
                Rect::new(x - 4.0, 0.0, w - x + 4.0, y + size + 8.0)
            } else {
                Rect::new(x - 4.0, 0.0, bw + 8.0, y + size + 8.0)
            };
            put(self, *t, r, far, self.top == Some(i));
            x -= 8.0;
        }
        if (self.playing && !menu) || self.share || (!self.playing && (self.panel.is_some() || self.pages.len() > 1)) {
            let r = Rect::new(24.0, y, size, size);
            put(self, Top::Back, r, Rect::new(0.0, 0.0, 88.0, y + size + 8.0), false);
        }
        if menu {
            // Every menu has its way back in plain sight.
            let left = w - self.panel_width();
            put(self, Top::Back, Rect::new(left + 12.0, y, size, size), Rect::new(left, 0.0, 74.0, y + size + 8.0), false);
        }
    }
    /// Width the corner buttons take, for titles that share their line.
    fn top_width(&self) -> f32 {
        self.top_buttons().len() as f32 * 64.0 + 24.0
    }
    /// How loud, large enough to read from the sofa. The controls show it themselves when they are open.
    fn draw_volume(&self, d: &mut Draw, w: f32) {
        let Some(at) = self.vol_at.filter(|_| !self.osc || !self.playing) else { return };
        let age = at.elapsed().as_secs_f32();
        d.alpha = ((1.6 - age) / 0.25).clamp(0.0, 1.0);
        let r = Rect::new((w - 460.0) / 2.0, 40.0, 460.0, 76.0);
        d.round(r, 14.0, draw::RAISED, 1.0);
        let v = self.now.volume;
        d.icon(if self.now.mute || v < 1.0 { icon::MUTED } else { icon::VOLUME }, r.x + 42.0, r.cy(), 34.0, draw::HI);
        let bar = Rect::new(r.x + 80.0, r.cy() - 6.0, 290.0, 12.0);
        d.round(bar, 6.0, draw::LINE, 1.0);
        let k = if self.now.mute { 0.0 } else { (v / 100.0).clamp(0.0, 1.0) as f32 };
        d.round(Rect::new(bar.x, bar.y, bar.w * k, bar.h), 6.0, if v > 100.0 { draw::ACCENT } else { draw::PURPLE }, 1.0);
        d.text(r.x + r.w - 24.0, r.cy(), 28.0, W::Semi, draw::HI, Al::Right, &format!("{v:.0}"));
        d.alpha = 1.0;
    }
    fn draw_toast(&self, d: &mut Draw, w: f32) {
        let m = self.margin();
        if let Some((t, at)) = &self.toast {
            let age = at.elapsed().as_secs_f32();
            d.alpha = (age / 0.12).min(1.0).min(((1.8 - age) / 0.25).max(0.0));
            let t = d.fonts.cut(t, 28.0, W::Semi, w - 2.0 * m - 48.0);
            let tw = d.fonts.width(&t, 28.0, W::Semi);
            // Top right, clear of titles and subtitles.
            // An open menu keeps its title; the message stays on the film's side.
            let right = if self.playing && self.panel.is_some() { w - self.panel_width() - 24.0 } else { w - m };
            let y = if self.playing && self.panel.is_some() { 40.0 } else { 104.0 };
            let r = Rect::new((right - tw - 48.0).max(0.0), y, tw + 48.0, 64.0);
            d.round(r, 10.0, draw::RAISED, 1.0);
            d.text(r.x + 24.0, r.cy(), 28.0, W::Semi, draw::HI, Al::Left, &t);
            d.alpha = 1.0;
        }
    }

    fn draw_page(&mut self, d: &mut Draw, w: f32, h: f32, slots: &mut Vec<Slot>) {
        let (m, s) = (self.margin(), self.scale());
        let (cw, ch) = self.content();
        let Some(mut page) = self.pages.pop() else { return };
        let l = page.layout(cw);
        if !page.free {
            page.follow(&l, ch);
        }
        let head = self.header(page.dir.is_none());
        let hero = head > HEADER;
        if hero {
            self.draw_hero(d, &page, w, head, slots);
        }

        let time = jiff::ZonedDateTime::now().strftime("%H:%M").to_string();
        let b = self.top_buttons();
        let edge = w - self.top_width() - if b.contains(&Top::Update) { self.update_button().1 - 56.0 } else { 0.0 };
        d.text(edge - 20.0, TOP, 26.0, W::Reg, draw::MID, Al::Right, &time);
        if page.dir.is_none() {
            self.draw_logo(d, m, TOP);
        } else {
            let title = d.fonts.cut(&page.title, 40.0, W::Semi, edge - m - 130.0);
            d.text(m.max(104.0), TOP, 40.0, W::Semi, draw::HI, Al::Left, &title);
        }

        let clip = Rect::new(0.0, head - 8.0, w, h - head + 8.0);
        d.clip(Some(clip));
        for (y, i) in &l.heads {
            d.text(m, head + y - page.scroll, 24.0, W::Semi, draw::MID, Al::Left, &page.sections[*i]);
        }
        if page.cards.is_empty() {
            d.text(m, head + 30.0, 28.0, W::Reg, draw::MID, Al::Left, &page.empty);
        }
        let mut want = Vec::new();
        for (i, r) in l.cards.iter().enumerate() {
            let r = Rect::new(r.x + m, r.y + head - page.scroll, r.w, r.h);
            if r.y > h || r.y + r.h < head - 8.0 {
                continue;
            }
            let (c, on) = (&page.cards[i], i == page.focus);
            self.hits.push((r, Hit::Card(i)));
            let Some(pic) = &c.pic else {
                d.round(r, 12.0, if on { draw::RAISED } else { draw::SURFACE }, 1.0);
                if on {
                    d.ring(r, 12.0, 4.0, draw::ACCENT);
                }
                d.icon(c.icon, r.x + 46.0, r.cy(), 32.0, if on { draw::ACCENT } else { draw::PURPLE });
                let t = d.fonts.cut(&c.title, 26.0, W::Semi, r.w - 104.0);
                d.text(r.x + 84.0, r.cy(), 26.0, W::Semi, draw::HI, Al::Left, &t);
                continue;
            };
            let t = Rect::new(r.x, r.y, r.w, r.h - CAPTION);
            d.round(t, 12.0, draw::SURFACE, 1.0);
            if on {
                d.ring(t, 12.0, 4.0, draw::ACCENT);
            }
            let poster = Self::poster_key(pic);
            let image = if page.dir.is_none() && self.pics.get(&poster).is_some_and(Option::is_some) { &poster } else { pic };
            match self.pics.get(image) {
                Some(Some(_)) => slots.extend(self.card_slot(image, t, s, c.progress, c.done, head - 8.0, h)),
                known => {
                    d.icon(c.icon, t.cx(), t.cy(), 48.0, draw::LINE);
                    if known.is_none() {
                        want.push(pic.clone());
                    }
                }
            }
            let title = d.fonts.cut(&c.title, 24.0, W::Semi, r.w);
            d.text(r.x, t.y + t.h + 26.0, 24.0, W::Semi, if on { draw::HI } else { draw::MID }, Al::Left, &title);
            let dur = self.durs.get(pic).copied().unwrap_or(0.0);
            let sub = if !c.sub.is_empty() {
                c.sub.clone()
            } else if dur > 0.0 {
                clock(dur)
            } else {
                String::new()
            };
            if !sub.is_empty() {
                d.text(r.x, t.y + t.h + 56.0, 20.0, W::Reg, draw::MID, Al::Left, &sub);
            }
        }
        d.clip(None);
        self.thumbs.want(want);
        self.pages.push(page);
    }
    fn draw_logo(&self, d: &mut Draw, x: f32, cy: f32) {
        d.round(Rect::new(x, cy - 24.0, 48.0, 48.0), 12.0, draw::MARK, 1.0);
        d.icon(icon::MARK, x + 24.0, cy, 30.0, draw::ACCENT);
        d.text(x + 64.0, cy, 40.0, W::Semi, draw::HI, Al::Left, "JFP");
    }
    /// The top of the home screen: what you would most likely watch now, large.
    fn draw_hero(&mut self, d: &mut Draw, page: &Page, w: f32, head: f32, slots: &mut Vec<Slot>) {
        let (m, s) = (self.margin(), self.scale());
        let pick = page.cards.get(page.focus).filter(|c| c.pic.is_some()).or_else(|| page.cards.iter().find(|c| c.pic.is_some()));
        let Some((c, pic)) = pick.and_then(|c| Some((c, c.pic.clone()?))) else {
            // Nothing watched yet: the mark itself, in two shapes.
            let (cx, cy) = (w * 0.78, 250.0);
            d.round(Rect::new(cx - 170.0, cy - 170.0, 340.0, 340.0), 170.0, draw::MARK, 1.0);
            d.icon(icon::MARK, cx + 4.0, cy, 210.0, draw::ACCENT);
            d.text(m, 226.0, 76.0, W::Semi, draw::HI, Al::Left, "Just F* Play");
            d.text(m, 302.0, 30.0, W::Reg, draw::MID, Al::Left, tr("Drop a file, paste a link, or pick a place."));
            return;
        };
        // Pictures sit above drawn text, so this one starts below the top bar.
        let (bw, bh) = ((w * 0.58 * s) as usize, ((head - 36.0 - BAR) * s) as usize);
        let poster = Self::poster_key(&pic);
        if self.pics.get(&poster).is_some_and(Option::is_some) {
            let height = head - BAR - 36.0;
            let rect = Rect::new(w * 0.75 - height / 3.0, BAR, height * 2.0 / 3.0, height);
            slots.extend(self.card_slot(&poster, rect, s, 0.0, false, BAR, head));
        } else if let Some(Some(img)) = self.pics.get(&pic) {
            let key = format!("hero|{}|{bw}x{bh}", pic.display());
            if !self.bitmaps.contains_key(&key) {
                let b = backdrop(img, bw, bh, lang::now().rtl);
                self.bitmaps.insert(key.clone(), b);
            }
            slots.push(Slot { key, x: (w * s) as i32 - bw as i32, y: (BAR * s) as i32, w: bw, h: bh, skip: 0 });
        }
        let known = self.home_info(&pic);
        // With a story to tell, everything moves up a little.
        let (title, y) = known.map_or((c.title.as_str(), 212.0), |i| (i.title.as_str(), 168.0));
        let (room, mut size) = (w * 0.52 - m, 60.0);
        while size > 38.0 && d.fonts.width(title, size, W::Semi) > room {
            size -= 2.0;
        }
        let t = d.fonts.cut(title, size, W::Semi, room);
        d.text(m, y, size, W::Semi, draw::HI, Al::Left, &t);
        let sub = match known.map(|i| (i.episode.as_ref(), i.year)) {
            Some((Some(e), _)) if e.title.is_empty() => format!("S{} E{} · {}", e.season, e.number, c.sub),
            Some((Some(e), _)) => format!("S{} E{} · {} · {}", e.season, e.number, e.title, c.sub),
            Some((None, Some(year))) => format!("{year} · {}", c.sub),
            _ => c.sub.clone(),
        };
        d.text(m, y + 62.0, 28.0, W::Reg, draw::MID, Al::Left, &d.fonts.cut(&sub, 28.0, W::Reg, room));
        if let Some(i) = known {
            for (n, l) in d.fonts.wrap(i.plot(), 22.0, W::Reg, w * 0.42 - m, 2).iter().enumerate() {
                d.text(m, 274.0 + 32.0 * n as f32, 22.0, W::Reg, draw::HI, Al::Left, l);
            }
        }
        // The same yellow as the focus ring: OK does this.
        let label = if self.store.prefs.resume_videos && c.progress > 0.0 { tr("Resume") } else { tr("Play") };
        let on = page.cards.get(page.focus).is_some_and(|f| f.pic.is_some());
        let r = Rect::new(m, if known.is_some() { 340.0 } else { 322.0 }, d.fonts.width(label, 30.0, W::Semi) + 104.0, 68.0);
        d.round(r, 12.0, if on { draw::ACCENT } else { draw::RAISED }, 1.0);
        let ink = if on { draw::BG } else { draw::HI };
        d.icon(icon::PLAY, r.x + 40.0, r.cy(), 28.0, ink);
        d.text(r.x + 66.0, r.cy(), 30.0, W::Semi, ink, Al::Left, label);
    }

    /// Cut, round and tint a thumbnail for a card, and say where it goes.
    fn card_slot(&mut self, pic: &Path, r: Rect, s: f32, progress: f64, done: bool, top: f32, bottom: f32) -> Option<Slot> {
        let (w, h) = ((r.w * s).round() as usize, (r.h * s).round() as usize);
        let (x, y) = ((r.x * s).round() as i32, (r.y * s).round() as i32);
        let skip = ((top * s) as i32 - y).clamp(0, h as i32) as usize;
        let show = h.min(((bottom * s) as i32 - y).max(0) as usize).saturating_sub(skip);
        if show < 2 || w < 2 {
            return None;
        }
        let key = format!("{}|{w}x{h}|{:.0}|{done}", pic.display(), progress * 200.0);
        if !self.bitmaps.contains_key(&key) {
            if self.bitmaps.len() > 120 {
                let live: Vec<String> = self.slots.iter().flatten().map(|s| s.key.clone()).collect();
                self.bitmaps.retain(|k, _| live.contains(k));
            }
            let img = self.pics.get(pic)?.as_ref()?;
            self.bitmaps.insert(key.clone(), bitmap(img, w, h, 12.0 * s, progress as f32, done, s));
        }
        Some(Slot { key, x, y: y + skip as i32, w, h: show, skip })
    }
    /// Send changed bitmaps to mpv. It copies them during the call.
    fn place(&mut self, slots: Vec<Slot>) {
        let n = self.slots.len().max(slots.len()).min(63);
        self.slots.resize(n, None);
        for i in 0..n {
            let new = slots.get(i);
            if self.slots[i].as_ref() == new {
                continue;
            }
            match new.and_then(|s| Some((s, self.bitmaps.get(&s.key)?))) {
                Some((s, b)) => {
                    let stride = s.w * 4;
                    debug_assert!(b.len() >= stride * (s.skip + s.h));
                    let n = |v: usize| v.to_string();
                    let addr = format!("&{}", b.as_ptr() as usize);
                    self.m
                        .cmd(&[
                            "overlay-add",
                            &n(i),
                            &s.x.to_string(),
                            &s.y.to_string(),
                            &addr,
                            &n(s.skip * stride),
                            "bgra",
                            &n(s.w),
                            &n(s.h),
                            &n(stride),
                        ])
                        .ok();
                }
                None => {
                    self.m.cmd(&["overlay-remove", &i.to_string()]).ok();
                }
            }
            self.slots[i] = new.cloned();
        }
    }

    fn draw_player(&mut self, d: &mut Draw, w: f32, h: f32, slots: &mut Vec<Slot>) {
        let (m, s) = (self.margin(), self.scale());
        let audio = self.now.kind == Some(Kind::Audio);
        let image = self.now.kind == Some(Kind::Image);
        if audio {
            let (x, max) = (w * 0.47, w * 0.47 - 16.0);
            if !self.now.cover {
                let side = (h * 0.56).min(w * 0.36);
                let r = Rect::new(w * 0.06 + (w * 0.36 - side) / 2.0, h * 0.14 + (h * 0.56 - side) / 2.0, side, side);
                d.round(r, 16.0, draw::SURFACE, 1.0);
                d.icon(icon::NOTE, r.cx(), r.cy(), side * 0.3, draw::LINE);
            }
            let t = d.fonts.cut(&self.now.title, 56.0, W::Semi, max);
            d.text(x, h * 0.36, 56.0, W::Semi, draw::HI, Al::Left, &t);
            for (i, line) in [&self.now.artist, &self.now.album].into_iter().filter(|l| !l.is_empty()).enumerate() {
                let t = d.fonts.cut(line, 30.0, W::Reg, max);
                d.text(x, h * 0.36 + 68.0 + 46.0 * i as f32, 30.0, W::Reg, draw::MID, Al::Left, &t);
            }
        }
        let fade = (self.osc_at.elapsed().as_secs_f32() / 0.18).min(1.0);
        let a = if self.osc || audio {
            if audio {
                1.0
            } else {
                fade
            }
        } else {
            1.0 - fade
        };
        if a > 0.01 && (audio || self.panel.is_none()) {
            d.alpha = a;
            self.draw_osc(d, w, h, m, s, audio, image, slots);
            d.alpha = 1.0;
        }
        if let (Some(o), true) = (self.offer(), self.panel.is_none()) {
            let label = match o {
                Offer::Skip(episodes::Part::Intro, _) => tr("Skip intro").to_string(),
                Offer::Skip(episodes::Part::Recap, _) => tr("Skip recap").to_string(),
                Offer::Skip(episodes::Part::Credits, _) => tr("Skip credits").to_string(),
                Offer::Next => {
                    let next = self.q.next().and_then(|i| self.q.items.get(i)).map(|s| pretty(&s.key())).unwrap_or_default();
                    trf("Next: {}", &[&next])
                }
            };
            let t = d.fonts.cut(&label, 28.0, W::Semi, w * 0.4);
            let tw = d.fonts.width(&t, 28.0, W::Semi);
            // Above the controls when they show, just clear of the corner when they don't.
            let y = if self.osc { h - 300.0 } else { h - 190.0 };
            let r = Rect::new(w - m - tw - 96.0, y, tw + 96.0, 68.0);
            d.round(r, 12.0, draw::RAISED, 1.0);
            if !(self.osc && self.focus != Focus::Bar) {
                d.ring(r, 12.0, 4.0, draw::ACCENT);
            }
            d.icon(icon::NEXT, r.x + 38.0, r.cy(), 26.0, draw::HI);
            d.text(r.x + 66.0, r.cy(), 28.0, W::Semi, draw::HI, Al::Left, &t);
            self.hits.push((r, Hit::Offer));
        }
        if let Some((i, at)) = self.flash {
            let t = at.elapsed().as_secs_f32() / 0.45;
            if t < 1.0 && self.panel.is_none() {
                d.alpha = 1.0 - t * t;
                let size = 132.0 * (0.9 + 0.2 * (1.0 - (1.0 - t).powi(3)));
                d.round(Rect::new(w / 2.0 - size / 2.0, h / 2.0 - size / 2.0, size, size), size / 2.0, 0, 0.6);
                d.icon(i, w / 2.0, h / 2.0, size * 0.42, draw::HI);
                d.alpha = 1.0;
            }
        }
        if self.now.buffering {
            d.text(w / 2.0, h / 2.0, 30.0, W::Semi, draw::HI, Al::Center, tr("Loading…"));
        }
        if self.panel.is_some() {
            slots.clear();
            self.mirrored(d, w, slots, |a, d, s| a.draw_panel(d, w, h, false, s));
        }
    }

    fn draw_osc(&mut self, d: &mut Draw, w: f32, h: f32, m: f32, s: f32, audio: bool, image: bool, slots: &mut Vec<Slot>) {
        if !audio {
            d.scrim(w, h);
        }
        let (by, ty) = (h - 78.0, h - 150.0);
        let hover = self.mouse_in && self.hits_bar(w, ty, m).has(self.mouse.0, self.mouse.1) && !image && self.now.dur > 0.0;
        if !audio && !hover {
            let t = d.fonts.cut(&self.now.title, 36.0, W::Semi, w - 2.0 * m - if w < 1460.0 { 330.0 } else { 0.0 });
            d.text(m, ty - 52.0, 36.0, W::Semi, draw::HI, Al::Left, &t);
        }
        // Timeline
        let bar = Rect::new(m, ty - 4.0, w - 2.0 * m, 8.0);
        let active = self.focus == Focus::Bar;
        if !image {
            let k = if self.now.dur > 0.0 { (self.now.time / self.now.dur).clamp(0.0, 1.0) as f32 } else { 0.0 };
            d.round(bar, 4.0, 0xFFFFFF, 0.28);
            d.round(Rect::new(bar.x, bar.y, (bar.w * k).max(8.0), bar.h), 4.0, draw::PURPLE, 1.0);
            for c in self.now.chapters.iter().skip(1) {
                let x = bar.x + bar.w * (c / self.now.dur.max(1.0)) as f32;
                d.rect(Rect::new(x - 1.5, bar.y, 3.0, bar.h), 0, 0.75);
            }
            if active {
                let c = bar.x + bar.w * k;
                d.round(Rect::new(c - 12.0, ty - 12.0, 24.0, 24.0), 12.0, draw::ACCENT, 1.0);
            }
            if self.osc || audio {
                self.hits.push((self.hits_bar(w, ty, m), Hit::Bar));
            }
            if hover {
                let t = self.bar_time();
                let x = self.mouse.0.clamp(m, w - m);
                let mut ly = ty - 36.0;
                if let Some((_, img)) = self.peek.as_ref().filter(|_| !audio) {
                    let (iw, ih) = (img.width() as usize, img.height() as usize);
                    let (pw, ph) = ((iw as f32 * s * 0.5) as usize, (ih as f32 * s * 0.5) as usize);
                    let (vw, vh) = (pw as f32 / s, ph as f32 / s);
                    let r = Rect::new((x - vw / 2.0).clamp(m, (w - m - vw).max(m)), ty - 68.0 - vh, vw, vh);
                    d.round(r.grow(3.0), 10.0, 0, 0.9);
                    let key = format!("peek|{t:.1}|{pw}");
                    self.bitmaps.retain(|k, _| !k.starts_with("peek|"));
                    if pw > 2 && ph > 2 {
                        self.bitmaps.insert(key.clone(), bitmap(img, pw, ph, 8.0 * s, 0.0, false, s));
                        slots.push(Slot { key, x: (r.x * s) as i32, y: (r.y * s) as i32, w: pw, h: ph, skip: 0 });
                    }
                    ly = ty - 38.0;
                }
                let tw = d.fonts.width(&clock(t), 26.0, W::Semi) + 24.0;
                d.round(Rect::new(x - tw / 2.0, ly - 20.0, tw, 40.0), 8.0, 0, 0.75);
                d.text(x, ly, 26.0, W::Semi, draw::HI, Al::Center, &clock(t));
            }
        }
        // Buttons: transport on the left, choices on the right.
        let btns = self.buttons();
        let left = btns.iter().position(|b| *b == Btn::Vol).or_else(|| btns.iter().position(|b| *b == Btn::Next)).map_or(3, |i| i + 1);
        let episodic = self.episodic();
        let volume = if self.now.mute { tr("Muted").to_string() } else { trf("Volume {}", &[&format!("{:.0}", self.now.volume)]) };
        // Less room, tighter steps; in a small window the time moves up beside the title.
        let (tight, small) = (w < 1800.0, w < 1460.0);
        let step = if small {
            72.0
        } else if tight {
            76.0
        } else {
            84.0
        };
        let (mut x, size) = (m + 20.0, 32.0);
        let mut vol_room = 0.0;
        for (i, b) in btns.iter().enumerate() {
            if i == left {
                x = w - m - 20.0 - step * (btns.len() - left - 1) as f32;
            }
            let on = self.focus == Focus::Btn(i) && self.osc;
            let r = Rect::new(x - 34.0, by - 34.0, 68.0, 68.0);
            if on {
                d.round(r, 34.0, draw::ACCENT, 1.0);
            }
            let (ic, label) = match b {
                Btn::Prev => (icon::PREV, tr("Previous")),
                Btn::Play if self.now.pause => (icon::PLAY, tr("Play")),
                Btn::Play => (icon::PAUSE, tr("Pause")),
                Btn::Stop => (icon::STOP, tr("Stop")),
                Btn::Next => (icon::NEXT, tr("Next")),
                Btn::Back10 => (icon::BACK10, tr("Back 10 seconds")),
                Btn::Fwd10 => (icon::FWD10, tr("Forward 10 seconds")),
                Btn::List => (icon::LIST, if episodic { tr("Episodes") } else { tr("Up next") }),
                Btn::Info => (icon::INFO, tr("What is this?")),
                Btn::Subs => (icon::SUBS, tr("Subtitles")),
                Btn::Audio => (icon::AUDIO, tr("Sound track")),
                Btn::Vol => (if self.now.mute || self.now.volume < 1.0 { icon::MUTED } else { icon::VOLUME }, volume.as_str()),
                Btn::Options => (icon::GEAR, tr("Options")),
                Btn::Full => (icon::FULL, if self.now.full { tr("Window") } else { tr("Full screen") }),
            };
            d.icon(ic, x, by, size, if on { draw::BG } else { draw::HI });
            if *b == Btn::Audio && self.now.audio_count > 1 {
                let count = self.now.audio_count.to_string();
                let color = if on { draw::BG } else { draw::HI };
                d.text(x + 21.0, by - 17.0, 20.0, W::Semi, color, Al::Center, &count);
            }
            if on {
                let tw = d.fonts.width(label, 20.0, W::Semi);
                let lx = x.max(m + tw / 2.0 - 14.0).min(w - m - tw / 2.0 + 14.0);
                d.text(lx, by + 52.0, 20.0, W::Semi, draw::HI, Al::Center, label);
            }
            self.hits.push((r, Hit::Btn(i)));
            if *b == Btn::Vol {
                let v = Rect::new(x + 34.0, by - 5.0, if small { 84.0 } else { 150.0 }, 10.0);
                let k = if self.now.mute { 0.0 } else { (self.now.volume / 100.0).clamp(0.0, 1.0) as f32 };
                let hot = on || self.vol_drag || v.grow(24.0).has(self.mouse.0, self.mouse.1);
                d.round(v, 5.0, 0xFFFFFF, 0.28);
                d.round(Rect::new(v.x, v.y, (v.w * k).max(0.0), v.h), 5.0, draw::PURPLE, 1.0);
                let knob = if hot { 11.0 } else { 8.0 };
                d.round(
                    Rect::new(v.x + v.w * k - knob, by - knob, knob * 2.0, knob * 2.0),
                    knob,
                    if hot { draw::ACCENT } else { draw::HI },
                    1.0,
                );
                self.hits.push((Rect::new(v.x - 10.0, by - 34.0, v.w + 20.0, 68.0), Hit::Vol));
                vol_room = 176.0;
            }
            x += step;
        }
        // Where you are
        let tx = m + step * left as f32 + 8.0 + vol_room;
        let pos = if image || self.now.dur <= 0.0 { String::new() } else { format!("{} / {}", clock(self.now.time), clock(self.now.dur)) };
        let right = w - m - step * (btns.len() - left) as f32;
        let of = if self.q.items.len() > 1 { trf("{} of {}", &[&(self.q.at + 1), &self.q.items.len()]) } else { String::new() };
        if small && !image {
            if !hover {
                d.text(w - m, ty - 52.0, 26.0, W::Reg, draw::HI, Al::Right, &pos);
            }
            return;
        }
        d.text(tx, by, 26.0, W::Reg, draw::HI, Al::Left, &pos);
        // A narrow window keeps the time and drops the count. Two texts, so that each reads in its own direction.
        let after = if pos.is_empty() { tx } else { tx + d.fonts.width(&pos, 26.0, W::Reg) + 22.0 };
        if !of.is_empty() && after + d.fonts.width(&of, 26.0, W::Reg) < right - 30.0 {
            d.text(after, by, 26.0, W::Reg, draw::HI, Al::Left, &of);
        }
        if !image && self.now.dur > 600.0 && right - tx > 720.0 {
            let left = ((self.now.dur - self.now.time).max(0.0) / self.now.speed.max(0.1)) as i64;
            let end = jiff::ZonedDateTime::now().saturating_add(jiff::SignedDuration::from_secs(left));
            d.text(right - 20.0, by, 26.0, W::Reg, draw::MID, Al::Right, &trf("Ends {}", &[&end.strftime("%H:%M")]));
        }
    }
    fn hits_bar(&self, w: f32, ty: f32, m: f32) -> Rect {
        Rect::new(m, ty - 24.0, w - 2.0 * m, 48.0)
    }

    fn panel_width(&self) -> f32 {
        let w = self.view().0;
        (w * 0.5).clamp(460.0, 640.0).min(w)
    }
    fn draw_panel(&mut self, d: &mut Draw, w: f32, h: f32, page: bool, slots: &mut Vec<Slot>) {
        let rows = self.rows();
        let Some(p) = &self.panel else { return };
        let (p_kind, focus) = (p.kind, p.focus);
        let faces = (p_kind == PanelKind::Fonts).then(style::fonts);
        let m = self.margin();
        let pw = if page { (w - 2.0 * m).min(980.0) } else { self.panel_width() };
        let x = if page { m } else { w - pw };
        if !page {
            if self.now.kind != Some(Kind::Video) {
                d.rect(Rect::new(0.0, 0.0, w, h), 0, 0.35);
            }
            d.rect(Rect::new(x, 0.0, pw, h), draw::SURFACE, 1.0);
        }
        let (ix, iw) = if page { (x, pw) } else { (x + 24.0, pw - 48.0) };
        let mut about_title = None;
        let title = match p_kind {
            PanelKind::Subs => tr("Subtitles"),
            PanelKind::Audio => tr("Sound"),
            PanelKind::Options => tr("Options"),
            PanelKind::Settings => tr("Settings"),
            PanelKind::Ask => tr("Look things up online?"),
            PanelKind::List if self.episodic() => tr("Episodes"),
            PanelKind::List => tr("Up next"),
            PanelKind::SubStyle => tr("Subtitle settings"),
            PanelKind::SubPrefs => tr("Subtitles"),
            PanelKind::Speak => tr("Language"),
            PanelKind::SubLang1 => tr("Subtitle language"),
            PanelKind::SubLang2 => tr("Second choice"),
            PanelKind::Fonts => tr("Subtitle font"),
            PanelKind::Looks => tr("Subtitle style"),
            PanelKind::Help => tr("Shortcuts"),
            k => about_title.get_or_insert_with(|| self.about_title(k)).as_str(),
        };
        let room = iw - if page { 20.0 } else { 40.0 + self.top_width() };
        let mut size: f32 = if page { 40.0 } else { 36.0 };
        // Some languages need longer words for the same thing.
        while size > 26.0 && d.fonts.width(title, size, W::Semi) > room {
            size -= 2.0;
        }
        let title = d.fonts.cut(title, size, W::Semi, room);
        d.text(if page { ix.max(104.0) } else { ix + 52.0 }, TOP, size, W::Semi, draw::HI, Al::Left, &title);
        // Everything below the title scrolls as one.
        const RH: f32 = 66.0;
        let portrait = p_kind == PanelKind::Person;
        let inset = if portrait { 128.0 } else { 0.0 };
        let (words, top) = self.about_words(p_kind, iw - 40.0 - inset);
        let top = if portrait { top.max(248.0) } else { top };
        let (from, to) = (100.0, h - 16.0);
        let note = if p_kind == PanelKind::Ask { self.type_.wrap(tr(ASK), 24.0, W::Reg, iw - 40.0, 20) } else { vec![] };
        let end = top + rows.len() as f32 * RH + if note.is_empty() { 0.0 } else { 40.0 + 34.0 * note.len() as f32 };
        let most = (end - to).max(0.0);
        let Some(p) = &mut self.panel else { return };
        if std::mem::take(&mut p.reveal) && !rows.is_empty() {
            let y = top + focus as f32 * RH;
            if y + RH > to + p.scroll {
                p.scroll = y + RH - to;
            } else if y - RH < from + p.scroll {
                p.scroll = if focus == 0 && top + RH <= to { 0.0 } else { y - RH - from };
            }
        }
        p.scroll = p.scroll.clamp(0.0, most);
        let scroll = p.scroll;
        d.clip(Some(Rect::new(ix - 6.0, from, iw + 12.0, to - from)));
        if portrait {
            self.person_face(d, Rect::new(ix + 20.0, 116.0 - scroll, 108.0, 108.0), slots);
        }
        for (y, size, weight, ink, line) in &words {
            let y = y - scroll;
            if y > from - 30.0 && y < to + 30.0 {
                d.text(ix + 20.0 + inset, y, *size, *weight, *ink, Al::Left, line);
            }
        }
        if most > 0.0 {
            let (room, all) = (to - from, to - from + most);
            d.clip(None);
            d.round(Rect::new(ix + iw + 9.0, from + scroll / all * room, 5.0, room * room / all), 2.5, draw::LINE, 1.0);
            d.clip(Some(Rect::new(ix - 6.0, from, iw + 12.0, room)));
        }
        for (i, r) in rows.iter().enumerate() {
            let b = Rect::new(ix, top + i as f32 * RH - scroll, iw, RH - 6.0);
            if b.y + b.h < from || b.y > to {
                continue;
            }
            let on = i == focus;
            if on {
                d.round(b, 10.0, draw::RAISED, 1.0);
                d.ring(b, 10.0, 3.0, draw::ACCENT);
            }
            let mut lx = b.x + 20.0;
            if let RowId::Who(n) = r.id {
                self.about_face(d, n, Rect::new(lx - 8.0, b.cy() - 25.0, 50.0, 50.0), slots);
                lx += 58.0;
            }
            if matches!(
                r.id,
                RowId::SubOff
                    | RowId::Sub(_)
                    | RowId::Aud(_)
                    | RowId::Go(_)
                    | RowId::Font(_)
                    | RowId::Look(_)
                    | RowId::Match(_)
                    | RowId::SetLang(_)
            ) {
                if r.on {
                    d.icon(if matches!(r.id, RowId::Go(_)) { icon::PLAY } else { icon::CHECK }, lx + 12.0, b.cy(), 26.0, draw::PURPLE);
                }
                lx += 40.0;
            }
            // All rows share the same control columns, including their pointer targets.
            let room = (iw * 0.28).clamp(128.0, 200.0);
            let (end, y) = (b.x + b.w - 14.0, b.y.max(from));
            self.hits.push((Rect::new(b.x, y, b.w, (b.y + b.h).min(to) - y), Hit::Row(i)));
            let (val, vx, al) = match r.how {
                How::Steps | How::Turn => {
                    let pair = if r.how == How::Steps { (icon::MINUS, icon::PLUS) } else { (icon::LESS, icon::MORE) };
                    let val = d.fonts.cut(&r.value, 26.0, W::Reg, room - 16.0);
                    for (x, ic, dir) in [(end - 48.0, pair.1, 1), (end - 96.0 - room, pair.0, -1)] {
                        let k = Rect::new(x, b.cy() - 24.0, 48.0, 48.0);
                        let over = self.mouse_in && !self.pointer_hidden && k.has(self.at().0, self.at().1);
                        d.round(k, 10.0, if over { draw::ACCENT } else { draw::LINE }, 1.0);
                        d.icon(ic, k.cx(), k.cy(), 26.0, if over { draw::BG } else { draw::HI });
                        let top = k.y.max(from);
                        self.hits.push((Rect::new(k.x - 4.0, top, k.w + 8.0, ((k.y + k.h).min(to) - top).max(0.0)), Hit::Step(i, dir)));
                    }
                    (val, end - 48.0 - room / 2.0, Al::Center)
                }
                How::Switch(yes) => {
                    let k = Rect::new(end - 54.0, b.cy() - 17.0, 60.0, 34.0);
                    d.round(k, 17.0, if yes { draw::PURPLE } else { draw::LINE }, 1.0);
                    let x = if yes { k.x + k.w - 30.0 } else { k.x + 4.0 };
                    d.round(Rect::new(x, k.y + 4.0, 26.0, 26.0), 13.0, if yes { draw::HI } else { draw::MID }, 1.0);
                    (r.value.clone(), k.x - 16.0, Al::Right)
                }
                How::Open => {
                    d.icon(icon::MORE, end - 24.0, b.cy(), 24.0, if on { draw::HI } else { draw::MID });
                    let val = d.fonts.cut(&r.value, 26.0, W::Reg, room - 16.0);
                    (val, end - 48.0 - room / 2.0, Al::Center)
                }
                How::Plain => (r.value.clone(), b.x + b.w - 20.0, Al::Right),
            };
            let val = d.fonts.cut(&val, 26.0, W::Reg, (b.w - 60.0) * if matches!(r.id, RowId::Who(_)) { 0.42 } else { 0.6 });
            let vw = d.fonts.width(&val, 26.0, W::Reg);
            let until = match (r.how, val.is_empty()) {
                (How::Steps | How::Turn, _) => end - 96.0 - room,
                (How::Open, false) => end - 48.0 - room,
                (How::Open, true) => end - 48.0,
                (_, true) => vx,
                _ => vx - vw,
            };
            let label = d.fonts.cut(&r.label, 26.0, W::Semi, until - lx - 20.0);
            let ink = if on || r.on { draw::HI } else { draw::MID };
            match (&r.id, &faces) {
                // Each font's name is written in that font.
                (RowId::Font(n), Some(f)) => d.text_in(&f[*n], lx, b.cy(), 28.0, ink, Al::Left, &label),
                _ => d.text(lx, b.cy(), 26.0, W::Semi, ink, Al::Left, &label),
            }
            d.text(vx, b.cy(), 26.0, W::Reg, if on { draw::HI } else { draw::MID }, al, &val);
            // How they look is another matter than which ones show.
            if r.id == RowId::StyleOpen {
                d.rect(Rect::new(b.x + 20.0, b.y - 4.0, b.w - 40.0, 1.5), draw::LINE, 1.0);
            }
        }
        if p_kind == PanelKind::Ask {
            let y = top + RH * rows.len() as f32 + 40.0 - scroll;
            for (i, line) in note.iter().enumerate() {
                d.text(ix + 20.0, y + 34.0 * i as f32, 22.0, W::Reg, draw::MID, Al::Left, line);
            }
        }
        d.clip(None);
    }

    fn draw_share(&self, d: &mut Draw, w: f32, h: f32) {
        let Ok(qr) = qrcode::QrCode::new(update::PAGE.as_bytes()) else { return };
        let n = qr.width();
        let side = (h * 0.5).min(w * 0.6);
        let k = (side / (n as f32 + 8.0)).floor().max(1.0);
        let side = k * (n as f32 + 8.0);
        let (x, y) = (((w - side) / 2.0).round(), (h * 0.1).round());
        d.round(Rect::new(x, y, side, side), 12.0, 0xFFFFFF, 1.0);
        for r in 0..n {
            let mut c = 0;
            while c < n {
                let start = c;
                while c < n && qr[(c, r)] == qrcode::Color::Dark {
                    c += 1;
                }
                if c > start {
                    d.rect(Rect::new(x + k * (start as f32 + 4.0), y + k * (r as f32 + 4.0), k * (c - start) as f32, k), 0, 1.0);
                }
                c += 1;
            }
        }
        d.text(w / 2.0, y + side + 64.0, 44.0, W::Semi, draw::HI, Al::Center, tr("Scan to get JFP"));
        d.text(w / 2.0, y + side + 120.0, 28.0, W::Reg, draw::MID, Al::Center, update::PAGE.trim_start_matches("https://"));
        d.text(w / 2.0, y + side + 166.0, 28.0, W::Reg, draw::MID, Al::Center, tr("Free and open source. No ads, no account."));
    }
}
/// Decode on the graphics card wherever that is known to be safe.
const HWDEC: &str = "auto-safe";
/// What "Look things up online?" means.
const ASK: &str = "Story, cast and tropes of what you watch, and subtitles when a video has none for you. JFP sends its name to TVmaze, Wikipedia and All The Tropes. For subtitles, OpenSubtitles also gets a fingerprint of the file. Change it any time in Settings.";
const HEADER: f32 = 132.0;
/// Middle line of everything in the top bar.
const TOP: f32 = 56.0;

/// Height of the top bar.
const BAR: f32 = 92.0;

/// A large picture that melts into the background on its left, at its head and at its foot.
fn backdrop(img: &RgbImage, w: usize, h: usize, turned: bool) -> Vec<u8> {
    let k = (w as f32 / img.width() as f32).max(h as f32 / img.height() as f32);
    let (fw, fh) = ((img.width() as f32 * k).ceil() as u32, (img.height() as f32 * k).ceil() as u32);
    let big = image::imageops::resize(img, fw.max(w as u32), fh.max(h as u32), image::imageops::FilterType::CatmullRom);
    let (ox, oy) = ((big.width() - w as u32) / 2, (big.height() - h as u32) / 3);
    let ease = |t: f32| {
        let t = t.clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    let mut out = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        let fy = ease((h - y) as f32 / (h as f32 * 0.5)) * ease(y as f32 / (h as f32 * 0.22));
        for x in 0..w {
            let a = ease(if turned { w - 1 - x } else { x } as f32 / (w as f32 * 0.6)) * fy * 0.95;
            let c = big.get_pixel(x as u32 + ox, y as u32 + oy).0;
            out.extend([c[2], c[1], c[0], 255].map(|v| (v as f32 * a) as u8));
        }
    }
    out
}

/// Premultiplied BGRA with rounded corners, an optional progress strip and a "watched" mark.
fn bitmap(img: &RgbImage, w: usize, h: usize, rad: f32, progress: f32, done: bool, s: f32) -> Vec<u8> {
    let whole = (img.width() as f32 / img.height() as f32 - w as f32 / h as f32).abs() > 0.05;
    let (fw, fh) = if whole {
        let k = (w as f32 / img.width() as f32).min(h as f32 / img.height() as f32);
        (((img.width() as f32 * k) as u32).max(1), ((img.height() as f32 * k) as u32).max(1))
    } else {
        (w as u32, h as u32)
    };
    let r = image::imageops::resize(img, fw, fh, image::imageops::FilterType::Triangle);
    let (ox, oy) = ((w as u32 - fw.min(w as u32)) / 2, (h as u32 - fh.min(h as u32)) / 2);
    let mut out = vec![0u8; w * h * 4];
    let (strip, badge) = ((6.0 * s).max(3.0), 18.0 * s);
    for y in 0..h {
        for x in 0..w {
            let (xi, yi) = (x as u32, y as u32);
            let mut c =
                if xi >= ox && yi >= oy && xi - ox < fw && yi - oy < fh { r.get_pixel(xi - ox, yi - oy).0 } else { [0x19, 0x12, 0x27] };
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            if done {
                c = c.map(|v| (v as f32 * 0.45) as u8);
                // Tick in the corner
                let (cx, cy) = (w as f32 - badge * 1.5, badge * 1.5);
                let (dx, dy) = ((fx - cx) / badge, (fy - cy) / badge);
                let seg = |x0: f32, y0: f32, x1: f32, y1: f32| {
                    let t = (((dx - x0) * (x1 - x0) + (dy - y0) * (y1 - y0)) / ((x1 - x0).powi(2) + (y1 - y0).powi(2))).clamp(0.0, 1.0);
                    ((dx - x0 - t * (x1 - x0)).powi(2) + (dy - y0 - t * (y1 - y0)).powi(2)).sqrt()
                };
                if seg(-0.55, 0.05, -0.15, 0.45).min(seg(-0.15, 0.45, 0.6, -0.4)) < 0.14 {
                    c = [0xED, 0xED, 0xEF];
                }
            }
            if progress > 0.0 && fy > h as f32 - strip {
                c = if fx < w as f32 * progress { [0x8B, 0x5C, 0xF6] } else { c.map(|v| v / 4 + 40) };
            }
            // Anti-aliased rounded corner
            let dx = (rad - fx).max(fx - (w as f32 - rad)).max(0.0);
            let dy = (rad - fy).max(fy - (h as f32 - rad)).max(0.0);
            let a = (rad - (dx * dx + dy * dy).sqrt() + 0.5).clamp(0.0, 1.0);
            let i = (y * w + x) * 4;
            for (j, v) in [c[2], c[1], c[0], 255].into_iter().enumerate() {
                out[i + j] = (v as f32 * a) as u8;
            }
        }
    }
    out
}

// ---- scripted runs (smoke test) ------------------------------------------------------------------------------------

/// `wait 1; key DOWN; expect time-pos > 2; shot a.png; mouse 0.5 0.9; click; open /path; quit`
struct Script {
    steps: std::collections::VecDeque<String>,
    since: Instant,
}
enum Step {
    Wait,
    Open(String),
    /// Move the pointer to this part of the volume bar, wherever the window puts it.
    AtVolume(f32),
    /// Open this menu, wherever its button is in this window.
    SubStyle,
    Exit(i32),
}
impl Script {
    fn new(s: String) -> Script {
        Script { steps: s.split(';').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect(), since: Instant::now() }
    }
    fn step(&mut self, m: &Mpv) -> Step {
        let Some(s) = self.steps.front().cloned() else { return Step::Exit(0) };
        let (cmd, arg) = s.split_once(' ').unwrap_or((&s, ""));
        let age = self.since.elapsed().as_secs_f64();
        let mut out = Step::Wait;
        match cmd {
            "wait" if age < arg.parse().unwrap_or(1.0) => return Step::Wait,
            "expect" => {
                let p: Vec<&str> = arg.splitn(3, ' ').collect();
                let [name, op, want] = p[..] else { return Step::Exit(2) };
                let v = m.get(name);
                let text = match &v {
                    Value::String(s) => s.clone(),
                    v => v.to_string(),
                };
                let num = |f: fn(&f64, &f64) -> bool| matches!((text.parse(), want.parse()), (Ok(a), Ok(b)) if f(&a, &b));
                let ok = match op {
                    ">" => num(f64::gt),
                    "<" => num(f64::lt),
                    "has" => text.contains(want),
                    _ => text == want,
                };
                if !ok {
                    if age < 20.0 {
                        return Step::Wait;
                    }
                    crate::log(&format!("script: expected {arg}, got {text}"));
                    eprintln!("expected {arg}, got {text}");
                    return Step::Exit(1);
                }
            }
            "decodes" => {
                // Every codec named here must be in the engine.
                let list = m.get("decoder-list");
                let have: Vec<&str> = list.as_array().into_iter().flatten().filter_map(|d| d["codec"].as_str()).collect();
                let gone: Vec<&str> = arg.split(' ').filter(|c| !have.contains(c)).collect();
                if !gone.is_empty() {
                    let gone = gone.join(" ");
                    crate::log(&format!("script: no decoder for {gone}"));
                    eprintln!("no decoder for {gone}");
                    return Step::Exit(1);
                }
            }
            "key" => {
                m.cmd(&["keypress", arg]).ok();
            }
            "click" => {
                m.cmd(&["keydown", "MBTN_LEFT"]).ok();
                m.cmd(&["keyup", "MBTN_LEFT"]).ok();
            }
            "mouse" => {
                let d = m.get("osd-dimensions");
                let (x, y) = arg.split_once(' ').unwrap_or(("0", "0"));
                let at = |v: &str, k: &str| ((v.parse().unwrap_or(0.0) * d[k].as_f64().unwrap_or(0.0)) as i64).to_string();
                m.cmd(&["mouse", &at(x, "w"), &at(y, "h")]).ok();
            }
            // Say what a property is now, and how long ago the script's last step ran.
            "show" => {
                let line = format!("{arg} = {}", m.get(arg));
                eprintln!("{line}");
                crate::log(&format!("script: {line}"));
            }
            "do" => {
                m.cmd(&arg.split(' ').collect::<Vec<_>>()).ok();
            }
            "subtitle-settings" => out = Step::SubStyle,
            "at-volume" => out = Step::AtVolume(arg.parse().unwrap_or(0.5)),
            "shot" => {
                // mpv can't picture the window while nothing plays; that says nothing about JFP.
                if let Err(e) = m.cmd(&["screenshot-to-file", arg, "window"]) {
                    crate::log(&format!("script: no picture of {arg}: {e}"));
                }
            }
            "open" => out = Step::Open(arg.into()),
            "quit" => return Step::Exit(0),
            _ => {}
        }
        self.steps.pop_front();
        self.since = Instant::now();
        out
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn tells_broken_data_from_a_weak_decoder() {
        assert!(super::damaged("ffmpeg/video: hevc: Invalid NAL unit size (0 > 4500)."));
        assert!(super::damaged("mkv: Corrupt file detected. Trying to resync starting from position 1..."));
        assert!(!super::damaged("vd: Error while decoding frame (hardware decoding)!"));
        assert!(!super::damaged("ffmpeg/video: hevc: Multiple Dolby Vision RPUs found in one AU. Skipping previous."));
    }
}
