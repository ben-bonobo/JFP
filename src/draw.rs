//! Drawing on mpv's overlay with ASS: shapes, text with real font metrics, icons, and the palette.
use skrifa::{
    instance::{LocationRef, Size},
    FontRef, MetadataProvider,
};
use std::fmt::Write;

pub const BG: u32 = 0x0A0A0B;
pub const SURFACE: u32 = 0x161619;
pub const RAISED: u32 = 0x242429;
pub const LINE: u32 = 0x3A3A42;
pub const HI: u32 = 0xEDEDEF;
pub const MID: u32 = 0xA8A8B1;
/// Subtitle yellow: the one accent. It marks where you are and nothing else.
pub const ACCENT: u32 = 0xFFD83D;

pub const REGULAR: &[u8] = include_bytes!("../assets/fonts/JFPSans-Regular.ttf");
pub const SEMIBOLD: &[u8] = include_bytes!("../assets/fonts/JFPSans-Semibold.ttf");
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
        let adv = |c: char| map.map(c).and_then(|g| metrics.advance_width(g)).map_or(0.62, |a| a / 1000.0);
        s.chars().map(adv).sum::<f32>() * size
    }
    /// Cut to `max` with an ellipsis.
    pub fn cut(&self, s: &str, size: f32, w: W, max: f32) -> String {
        if self.width(s, size, w) <= max {
            return s.to_string();
        }
        let mut out: String = s.to_string();
        while !out.is_empty() && self.width(&out, size, w) + size > max {
            out.pop();
        }
        format!("{}…", out.trim_end())
    }
}

pub struct Draw<'a> {
    pub out: String,
    pub fonts: &'a Fonts,
    /// Applied to everything drawn, for fades.
    pub alpha: f32,
    clip: String,
}
fn bgr(c: u32) -> u32 {
    (c & 0xFF) << 16 | (c & 0xFF00) | c >> 16
}
impl<'a> Draw<'a> {
    pub fn new(fonts: &'a Fonts) -> Draw<'a> {
        Draw { out: String::new(), fonts, alpha: 1.0, clip: String::new() }
    }
    pub fn clip(&mut self, r: Option<Rect>) {
        self.clip = r.map(|r| format!("\\clip({:.0},{:.0},{:.0},{:.0})", r.x, r.y, r.x + r.w, r.y + r.h)).unwrap_or_default();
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
            self.shape(color, a, &outline(r, rad, true));
        }
    }
    /// A ring of thickness `t` whose inner edge is `r`.
    pub fn ring(&mut self, r: Rect, rad: f32, t: f32, color: u32) {
        let p = outline(r.grow(t), rad + t, true) + &outline(r, rad, false);
        self.shape(color, 1.0, &p);
    }
    /// Dark fade rising from the bottom edge, so white controls read on any picture.
    pub fn scrim(&mut self, w: f32, top: f32, bottom: f32) {
        const N: usize = 32;
        let step = (bottom - top) / N as f32;
        for i in 0..N {
            let t = (i as f32 + 0.5) / N as f32;
            self.rect(Rect::new(0.0, (top + step * i as f32).floor(), w, step.ceil()), 0, 0.82 * t * t * (3.0 - 2.0 * t));
        }
    }
    pub fn text(&mut self, x: f32, cy: f32, size: f32, w: W, color: u32, al: Al, s: &str) {
        let an = match al {
            Al::Left => 4,
            Al::Center => 5,
            Al::Right => 6,
        };
        self.head(an, x, cy + size * 0.05, color, 1.0);
        let name = if w == W::Reg { "JFP Sans" } else { "JFP Sans Semibold" };
        let _ = write!(self.out, "\\q2\\b0\\fn{name}\\fs{:.1}}}", size * LINE_EM);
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
        let (k, ox, oy) = (size / 24.0, cx - size / 2.0, cy - size / 2.0);
        let mut path = String::new();
        let mut x = true;
        for t in i.split_ascii_whitespace() {
            match t.parse::<f32>() {
                Ok(n) => {
                    let _ = write!(path, "{:.2} ", if x { ox + n * k } else { oy + n * k });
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
    pub const PAUSE: &str = "m 6 4 l 10 4 l 10 20 l 6 20 m 14 4 l 18 4 l 18 20 l 14 20";
    pub const NEXT: &str = "m 4 4 l 15 12 l 4 20 m 17 4 l 20 4 l 20 20 l 17 20";
    pub const PREV: &str = "m 20 4 l 20 20 l 9 12 m 4 4 l 7 4 l 7 20 l 4 20";
    pub const SUBS: &str = "m 2 4 l 22 4 l 22 20 l 2 20 m 5 14 l 5 16 l 13 16 l 13 14 m 15 14 l 15 16 l 19 16 l 19 14 m 5 10 l 5 12 l 9 12 l 9 10 m 11 10 l 11 12 l 19 12 l 19 10";
    pub const AUDIO: &str = "m 2 9 l 6 9 l 12 4 l 12 20 l 6 15 l 2 15 m 15 9 l 17 9 l 17 15 l 15 15 m 19 6 l 21 6 l 21 18 l 19 18";
    pub const TUNE: &str = "m 3 6 l 13 6 l 13 4 l 16 4 l 16 6 l 21 6 l 21 8 l 16 8 l 16 10 l 13 10 l 13 8 l 3 8 m 3 16 l 8 16 l 8 14 l 11 14 l 11 16 l 21 16 l 21 18 l 11 18 l 11 20 l 8 20 l 8 18 l 3 18";
    pub const FULL: &str = "m 3 3 l 10 3 l 10 5 l 5 5 l 5 10 l 3 10 m 14 3 l 21 3 l 21 10 l 19 10 l 19 5 l 14 5 m 21 14 l 21 21 l 14 21 l 14 19 l 19 19 l 19 14 m 10 21 l 3 21 l 3 14 l 5 14 l 5 19 l 10 19";
    pub const FOLDER: &str = "m 2 5 l 9 5 l 11 7 l 22 7 l 22 19 l 2 19";
    pub const FILM: &str = "m 2 5 l 22 5 l 22 19 l 2 19 m 4 7 l 4 9 l 6 9 l 6 7 m 4 11 l 4 13 l 6 13 l 6 11 m 4 15 l 4 17 l 6 17 l 6 15 m 18 7 l 18 9 l 20 9 l 20 7 m 18 11 l 18 13 l 20 13 l 20 11 m 18 15 l 18 17 l 20 17 l 20 15";
    pub const NOTE: &str =
        "m 9 4 l 20 2 l 20 16 b 20 20 13 20 13 16 b 13 13 17 13 18 14 l 18 7 l 11 8 l 11 18 b 11 22 4 22 4 18 b 4 15 8 15 9 16";
    pub const IMAGE: &str = "m 2 4 l 22 4 l 22 20 l 2 20 m 4 17 l 20 17 l 15 9 l 11 14 l 8 11 m 6 6 l 6 9 l 9 9 l 9 6";
    pub const DISK: &str = "m 2 7 l 22 7 l 22 17 l 2 17 m 16 11 l 16 13 l 19 13 l 19 11";
    pub const DOWN: &str = "m 10 3 l 14 3 l 14 10 l 19 10 l 12 17 l 5 10 l 10 10 m 4 19 l 20 19 l 20 21 l 4 21";
    pub const QR: &str = "m 3 3 l 11 3 l 11 11 l 3 11 m 5 5 l 5 9 l 9 9 l 9 5 m 13 3 l 21 3 l 21 11 l 13 11 m 15 5 l 15 9 l 19 9 l 19 5 m 3 13 l 11 13 l 11 21 l 3 21 m 5 15 l 5 19 l 9 19 l 9 15 m 13 13 l 16 13 l 16 16 l 13 16 m 18 13 l 21 13 l 21 16 l 18 16 m 13 18 l 16 18 l 16 21 l 13 21 m 18 18 l 21 18 l 21 21 l 18 21";
    pub const CHECK: &str = "m 4 12 l 6 10 l 10 14 l 18 6 l 20 8 l 10 18";
}

#[cfg(test)]
mod tests {
    use super::*;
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
    fn cutting_fits() {
        let f = Fonts::new();
        let s = f.cut("A very long file name that will not fit", 20.0, W::Semi, 150.0);
        assert!(s.ends_with('…') && f.width(&s, 20.0, W::Semi) <= 150.0);
        assert_eq!(f.cut("קצר", 20.0, W::Semi, 150.0), "קצר");
        assert_eq!(f.width("11:11", 20.0, W::Reg), f.width("48:20", 20.0, W::Reg), "clocks don't jitter");
    }
}
