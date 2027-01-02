//! Drawing on mpv's overlay with ASS: shapes, text with real font metrics, icons, and the palette.
use skrifa::{
    instance::{LocationRef, Size},
    FontRef, MetadataProvider,
};
use std::fmt::Write;

pub const BG: u32 = 0x0D0916;
pub const SURFACE: u32 = 0x191227;
pub const RAISED: u32 = 0x2C2145;
pub const LINE: u32 = 0x4A3B70;
pub const HI: u32 = 0xF4F1FA;
pub const MID: u32 = 0xB3A9C9;
/// Yellow: where you are. The focused thing and nothing else.
pub const ACCENT: u32 = 0xFFD93D;
/// Purple: what is going on. Progress, the active choice, the mark of a place.
pub const PURPLE: u32 = 0x8B5CF6;
/// The deeper purple of the icon, for large shapes.
pub const MARK: u32 = 0x6D3BEB;

pub const REGULAR: &[u8] = include_bytes!("../assets/fonts/JFPSans-Regular.ttf");
pub const SEMIBOLD: &[u8] = include_bytes!("../assets/fonts/JFPSans-Semibold.ttf");
/// Every bundled font. All have Latin and Hebrew, so a choice never turns someone's language into boxes.
pub const BUNDLED: [(&str, &[u8]); 11] = [
    ("JFPSans-Regular.ttf", REGULAR),
    ("JFPSans-Semibold.ttf", SEMIBOLD),
    ("Heebo.ttf", include_bytes!("../assets/fonts/Heebo.ttf")),
    ("Assistant.ttf", include_bytes!("../assets/fonts/Assistant.ttf")),
    ("VarelaRound.ttf", include_bytes!("../assets/fonts/VarelaRound.ttf")),
    ("Fredoka.ttf", include_bytes!("../assets/fonts/Fredoka.ttf")),
    ("MiriamLibre.ttf", include_bytes!("../assets/fonts/MiriamLibre.ttf")),
    ("FrankRuhlLibre.ttf", include_bytes!("../assets/fonts/FrankRuhlLibre.ttf")),
    ("SecularOne.ttf", include_bytes!("../assets/fonts/SecularOne.ttf")),
    ("SuezOne.ttf", include_bytes!("../assets/fonts/SuezOne.ttf")),
    ("AmaticSC.ttf", include_bytes!("../assets/fonts/AmaticSC.ttf")),
];
/// libass sizes text by ascent + descent; this turns an em size into that.
const LINE_EM: f32 = 1.532;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}
impl Rect {
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect { x, y, w, h }
    }
    pub fn has(&self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }
    pub fn grow(&self, d: f32) -> Rect {
        Rect::new(self.x - d, self.y - d, self.w + 2.0 * d, self.h + 2.0 * d)
    }
    pub fn cx(&self) -> f32 {
        self.x + self.w / 2.0
    }
    pub fn cy(&self) -> f32 {
        self.y + self.h / 2.0
    }
}
#[derive(Clone, Copy, PartialEq)]
pub enum Al {
    Left,
    Center,
    Right,
}
#[derive(Clone, Copy, PartialEq)]
pub enum W {
    Reg,
    Semi,
}

/// The family name inside a font file.
pub fn family(bytes: &[u8]) -> Option<String> {
    let f = FontRef::new(bytes).ok()?;
    f.localized_strings(skrifa::string::StringId::FAMILY_NAME).english_or_first().map(|s| s.to_string())
}

/// Where a line may break: between words, and between any two Chinese or Japanese signs unless the second closes something.
fn pieces(s: &str) -> Vec<(bool, &str)> {
    let wide = |c: char| matches!(c, '\u{2E80}'..='\u{9FFF}' | '\u{FF00}'..='\u{FFEF}');
    let mut out = Vec::new();
    for word in s.split_whitespace() {
        let (mut from, mut last, mut gap) = (0, ' ', true);
        for (i, c) in word.char_indices() {
            if i > 0
                && (wide(c) || wide(last))
                && !"。、，．！？：；）」』ー…ょゃゅっァィゥェォャュョッ".contains(c)
                && !"（「『".contains(last)
            {
                out.push((gap, &word[from..i]));
                (from, gap) = (i, false);
            }
            last = c;
        }
        out.push((gap, &word[from..]));
    }
    out
}
/// Width of a letter that comes from one of Windows' own fonts, in ems.
fn guess(c: char) -> f32 {
    match c {
        // Vowel signs sit on the letter before them.
        '\u{200B}'..='\u{200F}'
        | '\u{202A}'..='\u{202E}'
        | '\u{0941}'..='\u{0948}'
        | '\u{094D}'
        | '\u{0900}'..='\u{0902}'
        | '\u{064B}'..='\u{065F}' => 0.0,
        '\u{1100}'..='\u{11FF}' | '\u{2E80}'..='\u{D7AF}' | '\u{F900}'..='\u{FAFF}' | '\u{FF00}'..='\u{FF60}' => 1.0,
        _ => 0.62,
    }
}

pub struct Fonts {
    reg: FontRef<'static>,
    semi: FontRef<'static>,
}
impl Fonts {
    pub fn new() -> Fonts {
        Fonts { reg: FontRef::new(REGULAR).expect("bundled font"), semi: FontRef::new(SEMIBOLD).expect("bundled font") }
    }
    pub fn width(&self, s: &str, size: f32, w: W) -> f32 {
        let f = if w == W::Reg { &self.reg } else { &self.semi };
        let (map, metrics) = (f.charmap(), f.glyph_metrics(Size::unscaled(), LocationRef::default()));
        let adv = |c: char| map.map(c).and_then(|g| metrics.advance_width(g)).map_or_else(|| guess(c), |a| a / 1000.0);
        s.chars().map(adv).sum::<f32>() * size
    }
    /// Break into lines of at most `max`. What doesn't fit in `lines` lines ends with an ellipsis.
    pub fn wrap(&self, s: &str, size: f32, w: W, max: f32, lines: usize) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        let mut line = String::new();
        for (gap, word) in pieces(s) {
            let longer = if line.is_empty() { word.to_string() } else { format!("{line}{}{word}", if gap { " " } else { "" }) };
            if line.is_empty() || self.width(&longer, size, w) <= max {
                line = longer;
            } else if out.len() + 1 >= lines {
                // The word that didn't fit is enough to end in an ellipsis.
                line = self.cut(&format!("{longer} …"), size, w, max);
                out.push(line);
                return out;
            } else {
                out.push(std::mem::replace(&mut line, word.to_string()));
            }
        }
        if !line.is_empty() {
            out.push(self.cut(&line, size, w, max));
        }
        out
    }
    /// Cut to `max` with an ellipsis.
    pub fn cut(&self, s: &str, size: f32, w: W, max: f32) -> String {
        if self.width(s, size, w) <= max {
            return s.to_string();
        }
        // One pass from the front. Trying ever shorter strings took seconds on a long story.
        let f = if w == W::Reg { &self.reg } else { &self.semi };
        let (map, metrics) = (f.charmap(), f.glyph_metrics(Size::unscaled(), LocationRef::default()));
        let (mut used, mut end) = (size, 0);
        for (i, c) in s.char_indices() {
            used += map.map(c).and_then(|g| metrics.advance_width(g)).map_or_else(|| guess(c), |a| a / 1000.0) * size;
            if used > max {
                break;
            }
            end = i + c.len_utf8();
        }
        format!("{}…", s[..end].trim_end())
    }
}

pub struct Draw<'a> {
    pub out: String,
    pub fonts: &'a Fonts,
    /// Applied to everything drawn, for fades.
    pub alpha: f32,
    clip: String,
    /// Width of the view while drawing for a language written from right to left: left and right change places.
    pub mirror: Option<f32>,
}
/// The same place seen in a mirror as wide as the view.
pub fn flip(r: Rect, w: Option<f32>) -> Rect {
    w.map_or(r, |w| Rect::new(w - r.x - r.w, r.y, r.w, r.h))
}
fn bgr(c: u32) -> u32 {
    (c & 0xFF) << 16 | (c & 0xFF00) | c >> 16
}
impl<'a> Draw<'a> {
    pub fn new(fonts: &'a Fonts) -> Draw<'a> {
        Draw { out: String::new(), fonts, alpha: 1.0, clip: String::new(), mirror: None }
    }
    pub fn clip(&mut self, r: Option<Rect>) {
        self.clip = r
            .map(|r| flip(r, self.mirror))
            .map(|r| format!("\\clip({:.0},{:.0},{:.0},{:.0})", r.x, r.y, r.x + r.w, r.y + r.h))
            .unwrap_or_default();
    }
    fn head(&mut self, an: u8, x: f32, y: f32, color: u32, a: f32) {
        let a = 255 - ((a * self.alpha).clamp(0.0, 1.0) * 255.0) as u8;
        let _ = write!(self.out, "{{\\an{an}\\pos({x:.1},{y:.1})\\bord0\\shad0\\blur0\\1c&H{:06X}&\\1a&H{a:02X}&{}", bgr(color), self.clip);
    }
    fn shape(&mut self, color: u32, a: f32, path: &str) {
        self.head(7, 0.0, 0.0, color, a);
        let _ = writeln!(self.out, "\\fscx100\\fscy100\\p1}}{path}");
    }
    pub fn rect(&mut self, r: Rect, color: u32, a: f32) {
        self.round(r, 0.0, color, a);
    }
    pub fn round(&mut self, r: Rect, rad: f32, color: u32, a: f32) {
        if r.w > 0.0 && r.h > 0.0 {
            self.shape(color, a, &outline(flip(r, self.mirror), rad, true));
        }
    }
    /// A ring of thickness `t` whose inner edge is `r`.
    pub fn ring(&mut self, r: Rect, rad: f32, t: f32, color: u32) {
        let r = flip(r, self.mirror);
        let p = outline(r.grow(t), rad + t, true) + &outline(r, rad, false);
        self.shape(color, 1.0, &p);
    }
    /// Dark fade rising from the bottom edge, so white controls read on any picture.
    /// One blurred shape: bands of rising opacity leave visible lines between them.
    pub fn scrim(&mut self, w: f32, h: f32) {
        for (top, blur, a) in [(h - 130.0, 90.0, 0.62), (h - 40.0, 60.0, 0.45)] {
            self.head(7, 0.0, 0.0, 0, a);
            let _ =
                writeln!(self.out, "\\blur{blur}\\fscx100\\fscy100\\p1}}{}", outline(Rect::new(-400.0, top, w + 800.0, 700.0), 0.0, true));
        }
    }
    pub fn text(&mut self, x: f32, cy: f32, size: f32, w: W, color: u32, al: Al, s: &str) {
        self.text_in(if w == W::Reg { "JFP Sans" } else { "JFP Sans Semibold" }, x, cy, size, color, al, s);
    }
    /// Text in any installed or bundled font.
    pub fn text_in(&mut self, name: &str, x: f32, cy: f32, size: f32, color: u32, al: Al, s: &str) {
        let x = self.mirror.map_or(x, |w| w - x);
        let an = match al {
            Al::Center => 5,
            Al::Left if self.mirror.is_none() => 4,
            Al::Right if self.mirror.is_some() => 4,
            _ => 6,
        };
        self.head(an, x, cy + size * 0.05, color, 1.0);
        let name = name.replace(['{', '}', '\\'], "");
        let _ = write!(self.out, "\\q2\\b0\\fn{name}\\fs{:.1}}}", size * LINE_EM);
        // A line with words from both directions reads from the side its language starts on, one part after the other.
        let both;
        let mut s = s;
        if self.mirror.is_some() && s.chars().any(|c| matches!(c, '\u{590}'..='\u{8FF}')) {
            both = format!("\u{200F}{}", s.replace(" · ", "\u{200F} · \u{200F}"));
            s = &both;
        }
        for c in s.chars() {
            match c {
                // Keep file names from being read as styling commands.
                '{' => self.out.push_str("\\{"),
                '\\' => self.out.push_str("\\\u{2060}"),
                c if c.is_control() => self.out.push(' '),
                c => self.out.push(c),
            }
        }
        self.out.push('\n');
    }
    pub fn icon(&mut self, i: &str, cx: f32, cy: f32, size: f32, color: u32) {
        let cx = self.mirror.map_or(cx, |w| w - cx);
        // Only arrows that point along the text turn around. Play and skip point the same way everywhere.
        let turn = self.mirror.is_some() && [icon::BACK, icon::LESS, icon::MORE].contains(&i);
        let (k, ox, oy) = (size / 24.0, cx - size / 2.0, cy - size / 2.0);
        let mut path = String::new();
        let mut x = true;
        for t in i.split_ascii_whitespace() {
            match t.parse::<f32>() {
                Ok(n) => {
                    let _ = write!(
                        path,
                        "{:.2} ",
                        if !x {
                            oy + n * k
                        } else if turn {
                            ox + size - n * k
                        } else {
                            ox + n * k
                        }
                    );
                    x = !x;
                }
                Err(_) => {
                    path.push_str(t);
                    path.push(' ');
                }
            }
        }
        self.shape(color, 1.0, &path);
    }
}
fn outline(r: Rect, rad: f32, cw: bool) -> String {
    let rad = rad.min(r.w / 2.0).min(r.h / 2.0).max(0.0);
    let (x0, y0, x1, y1) = (r.x, r.y, r.x + r.w, r.y + r.h);
    if rad < 0.5 {
        return if cw {
            format!("m {x0:.1} {y0:.1} l {x1:.1} {y0:.1} l {x1:.1} {y1:.1} l {x0:.1} {y1:.1} ")
        } else {
            format!("m {x0:.1} {y0:.1} l {x0:.1} {y1:.1} l {x1:.1} {y1:.1} l {x1:.1} {y0:.1} ")
        };
    }
    let k = rad * 0.4477;
    let (a, b) = (rad, k);
    // Corner arcs clockwise from the top left; reversed for holes.
    let pts = [
        (x0 + a, y0),
        (x1 - a, y0),
        (x1 - b, y0),
        (x1, y0 + b),
        (x1, y0 + a),
        (x1, y1 - a),
        (x1, y1 - b),
        (x1 - b, y1),
        (x1 - a, y1),
        (x0 + a, y1),
        (x0 + b, y1),
        (x0, y1 - b),
        (x0, y1 - a),
        (x0, y0 + a),
        (x0, y0 + b),
        (x0 + b, y0),
        (x0 + a, y0),
    ];
    let pt = |p: (f32, f32)| format!("{:.1} {:.1} ", p.0, p.1);
    let seq: Vec<_> = if cw { pts.to_vec() } else { pts.iter().rev().copied().collect() };
    let mut s = format!("m {}", pt(seq[0]));
    let mut i = 1;
    // Clockwise order starts with a straight edge, reversed order starts with an arc.
    let mut line = cw;
    while i < seq.len() {
        if line {
            s += &format!("l {}", pt(seq[i]));
            i += 1;
        } else {
            s += &format!("b {}{}{}", pt(seq[i]), pt(seq[i + 1]), pt(seq[i + 2]));
            i += 3;
        }
        line = !line;
    }
    s
}

/// Filled icons on a 24 grid. Holes run counter-clockwise.
pub mod icon {
    pub const PLAY: &str = "m 7 4 l 20 12 l 7 20";
    /// The mark of JFP: a soft triangle.
    pub const MARK: &str = "m 6 6.2 b 6 4 8 3 9.8 4.2 l 19.6 10.2 b 21.2 11.2 21.2 12.8 19.6 13.8 l 9.8 19.8 b 8 21 6 20 6 17.8";
    pub const PAUSE: &str = "m 6 4 l 10 4 l 10 20 l 6 20 m 14 4 l 18 4 l 18 20 l 14 20";
    pub const NEXT: &str = "m 4 4 l 15 12 l 4 20 m 17 4 l 20 4 l 20 20 l 17 20";
    pub const PREV: &str = "m 20 4 l 20 20 l 9 12 m 4 4 l 7 4 l 7 20 l 4 20";
    pub const BACK10: &str = "m 12 5 l 12 12 l 21 5 l 21 19 l 12 12 l 12 19 l 3 12";
    pub const FWD10: &str = "m 3 5 l 12 12 l 12 5 l 21 12 l 12 19 l 12 12 l 3 19";
    pub const STOP: &str = "m 5 5 l 19 5 l 19 19 l 5 19";
    pub const CLOSE: &str =
        "m 5 6.5 l 6.5 5 l 12 10.5 l 17.5 5 l 19 6.5 l 13.5 12 l 19 17.5 l 17.5 19 l 12 13.5 l 6.5 19 l 5 17.5 l 10.5 12";
    pub const MINIMISE: &str = "m 5 11 l 19 11 l 19 13 l 5 13";
    pub const WINDOW: &str = "m 5 5 l 19 5 l 19 19 l 5 19 m 7 7 l 7 17 l 17 17 l 17 7";
    pub const BACK: &str = "m 11 4.5 l 12.5 6 l 7.5 11 l 20 11 l 20 13 l 7.5 13 l 12.5 18 l 11 19.5 l 3.5 12";
    /// One choice back, one choice on.
    pub const LESS: &str = "m 14.5 5.5 l 16 7 l 11 12 l 16 17 l 14.5 18.5 l 8 12";
    pub const MORE: &str = "m 9.5 5.5 l 16 12 l 9.5 18.5 l 8 17 l 13 12 l 8 7";
    pub const MINUS: &str = "m 5 11 l 19 11 l 19 13 l 5 13";
    pub const PLUS: &str = "m 11 5 l 13 5 l 13 11 l 19 11 l 19 13 l 13 13 l 13 19 l 11 19 l 11 13 l 5 13 l 5 11 l 11 11";
    pub const INFO: &str = "m 12 2 b 17.5 2 22 6.5 22 12 b 22 17.5 17.5 22 12 22 b 6.5 22 2 17.5 2 12 b 2 6.5 6.5 2 12 2 m 12 4 b 7.6 4 4 7.6 4 12 b 4 16.4 7.6 20 12 20 b 16.4 20 20 16.4 20 12 b 20 7.6 16.4 4 12 4 m 10.9 6.8 l 13.1 6.8 l 13.1 9 l 10.9 9 m 10.9 10.6 l 13.1 10.6 l 13.1 17.4 l 10.9 17.4";
    pub const LIST: &str = "m 3 4 l 21 4 l 21 7 l 3 7 m 3 10 l 21 10 l 21 13 l 3 13 m 3 16 l 12 16 l 12 19 l 3 19 m 15 15 l 21 18 l 15 21";
    pub const SUBS: &str = "m 2 4 l 22 4 l 22 20 l 2 20 m 5 14 l 5 16 l 13 16 l 13 14 m 15 14 l 15 16 l 19 16 l 19 14 m 5 10 l 5 12 l 9 12 l 9 10 m 11 10 l 11 12 l 19 12 l 19 10";
    /// Sound bars: which sound track.
    pub const AUDIO: &str =
        "m 3 9 l 6 9 l 6 15 l 3 15 m 8 5 l 11 5 l 11 19 l 8 19 m 13 8 l 16 8 l 16 16 l 13 16 m 18 3 l 21 3 l 21 21 l 18 21";
    pub const MUTED: &str = "m 2 9 l 6 9 l 12 4 l 12 20 l 6 15 l 2 15 m 14 9 l 15.5 7.5 l 18 10 l 20.5 7.5 l 22 9 l 19.5 11.5 l 22 14 l 20.5 15.5 l 18 13 l 15.5 15.5 l 14 14 l 16.5 11.5";
    /// Loudspeaker: how loud.
    pub const VOLUME: &str = "m 2 9 l 6 9 l 12 4 l 12 20 l 6 15 l 2 15 m 15 9 l 17 9 l 17 15 l 15 15 m 19 6 l 21 6 l 21 18 l 19 18";
    pub const GEAR: &str = "m 19.4 8.9 l 20.4 10.1 l 22.9 10.5 l 22.9 13.5 l 20.4 13.9 l 19.4 15.1 l 19.3 16.6 l 20.8 18.6 l 18.6 20.8 l 16.6 19.3 l 15.1 19.4 l 13.9 20.4 l 13.5 22.9 l 10.5 22.9 l 10.1 20.4 l 8.9 19.4 l 7.4 19.3 l 5.4 20.8 l 3.2 18.6 l 4.7 16.6 l 4.6 15.1 l 3.6 13.9 l 1.1 13.5 l 1.1 10.5 l 3.6 10.1 l 4.6 8.9 l 4.7 7.4 l 3.2 5.4 l 5.4 3.2 l 7.4 4.7 l 8.9 4.6 l 10.1 3.6 l 10.5 1.1 l 13.5 1.1 l 13.9 3.6 l 15.1 4.6 l 16.6 4.7 l 18.6 3.2 l 20.8 5.4 l 19.3 7.4 m 15.9 12.0 l 15.6 10.5 l 14.8 9.2 l 13.5 8.4 l 12.0 8.1 l 10.5 8.4 l 9.2 9.2 l 8.4 10.5 l 8.1 12.0 l 8.4 13.5 l 9.2 14.8 l 10.5 15.6 l 12.0 15.9 l 13.5 15.6 l 14.8 14.8 l 15.6 13.5";
    pub const FULL: &str = "m 3 3 l 10 3 l 10 5 l 5 5 l 5 10 l 3 10 m 14 3 l 21 3 l 21 10 l 19 10 l 19 5 l 14 5 m 21 14 l 21 21 l 14 21 l 14 19 l 19 19 l 19 14 m 10 21 l 3 21 l 3 14 l 5 14 l 5 19 l 10 19";
    pub const FOLDER: &str = "m 2 5 l 9 5 l 11 7 l 22 7 l 22 19 l 2 19";
    pub const FILM: &str = "m 2 5 l 22 5 l 22 19 l 2 19 m 4 7 l 4 9 l 6 9 l 6 7 m 4 11 l 4 13 l 6 13 l 6 11 m 4 15 l 4 17 l 6 17 l 6 15 m 18 7 l 18 9 l 20 9 l 20 7 m 18 11 l 18 13 l 20 13 l 20 11 m 18 15 l 18 17 l 20 17 l 20 15";
    pub const NOTE: &str =
        "m 9 4 l 20 2 l 20 16 b 20 20 13 20 13 16 b 13 13 17 13 18 14 l 18 7 l 11 8 l 11 18 b 11 22 4 22 4 18 b 4 15 8 15 9 16";
    pub const IMAGE: &str = "m 2 4 l 22 4 l 22 20 l 2 20 m 4 17 l 20 17 l 15 9 l 11 14 l 8 11 m 6 6 l 6 9 l 9 9 l 9 6";
    pub const DISK: &str = "m 2 7 l 22 7 l 22 17 l 2 17 m 16 11 l 16 13 l 19 13 l 19 11";
    pub const DOWN: &str = "m 10 3 l 14 3 l 14 10 l 19 10 l 12 17 l 5 10 l 10 10 m 4 19 l 20 19 l 20 21 l 4 21";
    pub const CHECK: &str = "m 4 12 l 6 10 l 10 14 l 18 6 l 20 8 l 10 18";
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn long_text_wraps_and_ends_cleanly() {
        let f = Fonts::new();
        let s = "one two three four five six seven eight nine ten";
        let all = f.wrap(s, 20.0, W::Reg, 120.0, 99);
        assert!(all.len() > 3 && all.join(" ") == s && all.iter().all(|l| f.width(l, 20.0, W::Reg) <= 120.0));
        let two = f.wrap(s, 20.0, W::Reg, 120.0, 2);
        assert!(two.len() == 2 && two[1].ends_with('…') && f.width(&two[1], 20.0, W::Reg) <= 120.0);
        let long = s.repeat(400);
        let t = std::time::Instant::now();
        assert_eq!(f.wrap(&long, 20.0, W::Reg, 400.0, 7).len(), 7);
        f.cut(&long, 20.0, W::Reg, 400.0);
        assert!(t.elapsed().as_millis() < 200, "a long story must not stop the player");
        assert!(f.wrap("", 20.0, W::Reg, 120.0, 3).is_empty());
        assert_eq!(f.wrap("Donaudampfschifffahrtsgesellschaft", 20.0, W::Reg, 60.0, 3).len(), 1);
    }
    /// A sign the font lacks shows as an empty box on some computers.
    #[test]
    fn the_interface_font_has_every_sign_the_interface_uses() {
        let f = Fonts::new();
        for src in [include_str!("app.rs"), include_str!("browse.rs"), include_str!("app/about.rs")] {
            for c in src.chars().filter(|c| !c.is_control()) {
                assert!(f.reg.charmap().map(c).is_some() && f.semi.charmap().map(c).is_some(), "no glyph for {c}");
            }
        }
    }
    #[test]
    fn file_names_cannot_inject_styling() {
        let f = Fonts::new();
        let mut d = Draw::new(&f);
        d.text(0.0, 0.0, 20.0, W::Reg, HI, Al::Left, "{\\fs200}x\\Ny\n{\\p1}m 0 0");
        assert_eq!(d.out.lines().count(), 1, "a name stays on one line");
        let body = d.out.split_once('}').unwrap().1;
        assert!(!body.replace("\\{", "").contains('{'));
        assert!(!body.contains("\\N") && !body.contains("\\f"));
    }
    #[test]
    fn every_bundled_font_speaks_hebrew_and_has_a_name() {
        for (file, bytes) in BUNDLED {
            let f = FontRef::new(bytes).expect(file);
            assert!("אבגדהוזחטיךכלםמןנסעףפץצקרשתAZaz09?!,.".chars().all(|c| f.charmap().map(c).is_some()), "{file}");
            assert!(family(bytes).is_some_and(|n| !n.is_empty()), "{file}");
        }
    }
    #[test]
    fn cutting_fits() {
        let f = Fonts::new();
        let s = f.cut("A very long file name that will not fit", 20.0, W::Semi, 150.0);
        assert!(s.ends_with('…') && f.width(&s, 20.0, W::Semi) <= 150.0);
        assert_eq!(f.cut("קצר", 20.0, W::Semi, 150.0), "קצר");
        assert_eq!(f.width("11:11", 20.0, W::Reg), f.width("48:20", 20.0, W::Reg), "clocks don't jitter");
    }
}
