//! What is playing and what comes next. mpv only ever holds the current entry and the next one.
use std::collections::HashMap;
use std::path::PathBuf;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Repeat {
    Off,
    One,
    All,
}
#[derive(Clone, PartialEq, Debug)]
pub enum Source {
    File(PathBuf),
    Url(String),
}
impl Source {
    pub fn arg(&self) -> String {
        match self {
            Source::File(p) => p.to_string_lossy().into_owned(),
            Source::Url(u) => u.clone(),
        }
    }
    /// What to remember it by. Stream addresses lose their parameters, which often hold passwords.
    pub fn key(&self) -> PathBuf {
        match self {
            Source::File(p) => p.clone(),
            Source::Url(u) => PathBuf::from(decode(u.split(['?', '#']).next().unwrap_or(""))),
        }
    }
    pub fn path(&self) -> Option<&PathBuf> {
        if let Source::File(p) = self {
            Some(p)
        } else {
            None
        }
    }
}

fn decode(s: &str) -> String {
    let b = s.as_bytes();
    let (mut out, mut i) = (Vec::with_capacity(b.len()), 0);
    while i < b.len() {
        let hex = (b[i] == b'%').then(|| s.get(i + 1..i + 3)).flatten().and_then(|h| u8::from_str_radix(h, 16).ok());
        out.push(hex.unwrap_or(b[i]));
        i += if hex.is_some() { 3 } else { 1 };
    }
    String::from_utf8_lossy(&out).into_owned()
}

pub struct Queue {
    pub items: Vec<Source>,
    pub at: usize,
    pub repeat: Repeat,
    sorted: Option<Vec<Source>>,
    ids: HashMap<i64, usize>,
}
impl Default for Queue {
    fn default() -> Self {
        Queue { items: vec![], at: 0, repeat: Repeat::Off, sorted: None, ids: HashMap::new() }
    }
}
impl Queue {
    pub fn load(&mut self, items: Vec<Source>, at: usize) {
        self.at = at.min(items.len().saturating_sub(1));
        self.items = items;
        self.sorted = None;
        self.ids.clear();
    }
    pub fn now(&self) -> Option<&Source> {
        self.items.get(self.at)
    }
    /// What plays by itself when this one ends.
    pub fn next(&self) -> Option<usize> {
        match self.repeat {
            Repeat::One => Some(self.at),
            Repeat::All if !self.items.is_empty() => Some((self.at + 1) % self.items.len()),
            _ => Some(self.at + 1).filter(|i| *i < self.items.len()),
        }
    }
    /// Where the next / previous button goes.
    pub fn step(&self, d: isize) -> Option<usize> {
        let n = self.items.len() as isize;
        let i = self.at as isize + d;
        if self.repeat == Repeat::All && n > 0 {
            Some(i.rem_euclid(n) as usize)
        } else {
            (0..n).contains(&i).then_some(i as usize)
        }
    }
    pub fn remember(&mut self, id: i64, index: usize) {
        self.ids.insert(id, index);
    }
    /// mpv started entry `id`. True when it is one of ours.
    pub fn started(&mut self, id: i64) -> bool {
        self.ids.get(&id).map(|i| self.at = *i).is_some()
    }
    pub fn index_of(&self, id: i64) -> Option<usize> {
        self.ids.get(&id).copied()
    }
    pub fn shuffled(&self) -> bool {
        self.sorted.is_some()
    }
    pub fn shuffle(&mut self, seed: u64) {
        let Some(now) = self.now().cloned() else { return };
        let was = self.at;
        if let Some(s) = self.sorted.take() {
            self.items = s;
            self.at = self.items.iter().position(|i| *i == now).unwrap_or(0);
        } else {
            self.sorted = Some(self.items.clone());
            self.items.remove(self.at);
            let mut x = seed | 1;
            for i in (1..self.items.len()).rev() {
                // xorshift64: good enough to order songs.
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                self.items.swap(i, (x % (i as u64 + 1)) as usize);
            }
            self.items.insert(0, now);
            self.at = 0;
        }
        // mpv still plays the current entry, now at its new place.
        self.ids.retain(|_, i| *i == was);
        self.ids.values_mut().for_each(|i| *i = self.at);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn q(n: usize, at: usize) -> Queue {
        let mut q = Queue::default();
        q.load((0..n).map(|i| Source::Url(i.to_string())).collect(), at);
        q
    }
    #[test]
    fn stream_keys_hold_no_secrets() {
        assert_eq!(
            Source::Url("https://h.example/My%20Show/S01E02.mkv?token=abc#t=1".into()).key(),
            PathBuf::from("https://h.example/My Show/S01E02.mkv")
        );
        assert_eq!(Source::Url("https://h.example/100%.mkv".into()).key(), PathBuf::from("https://h.example/100%.mkv"));
    }
    #[test]
    fn order_and_repeat() {
        let mut x = q(3, 2);
        assert_eq!((x.next(), x.step(1), x.step(-1)), (None, None, Some(1)));
        x.repeat = Repeat::All;
        assert_eq!((x.next(), x.step(1)), (Some(0), Some(0)));
        x.repeat = Repeat::One;
        assert_eq!((x.next(), x.step(1)), (Some(2), None));
        assert_eq!(q(0, 0).next(), None);
    }
    #[test]
    fn shuffle_keeps_the_current_item_and_can_be_undone() {
        let mut x = q(50, 20);
        let (before, now) = (x.items.clone(), x.now().cloned());
        x.remember(7, 20);
        x.remember(8, 21);
        x.shuffle(12345);
        assert_eq!((x.index_of(7), x.index_of(8)), (Some(0), None), "the playing entry is still known");
        assert_eq!((x.at, x.now().cloned(), x.items.len()), (0, now.clone(), 50));
        assert_ne!(x.items, before);
        x.shuffle(1);
        assert_eq!((x.items.clone(), x.at, x.now().cloned()), (before, 20, now));
        assert_eq!(x.index_of(7), Some(20));
    }
}
