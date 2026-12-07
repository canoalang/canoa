// Lab runtime for the hand-written "generated" Rust. Stands for `canoa_rt` (TGT3).
// Only what the eight programs need. No `unsafe`.
#![allow(dead_code)]

use std::collections::HashMap;
use std::fmt::Write as _;
use std::hash::Hash;

/// `${int}` inside a template: decimal digits, no `fmt` machinery.
pub fn push_int(s: &mut String, v: i64) {
    let mut buf = [0u8; 20];
    let mut i = buf.len();
    let mut n = v.unsigned_abs();
    loop {
        i -= 1;
        buf[i] = b'0' + (n % 10) as u8;
        n /= 10;
        if n == 0 {
            break;
        }
    }
    if v < 0 {
        s.push('-');
    }
    for &b in &buf[i..] {
        s.push(b as char);
    }
}

/// `${float}` inside a template. Display of f64 equals ECMAScript for the values of this lab (NUM5).
pub fn push_float(s: &mut String, v: f64) {
    let _ = write!(s, "{}", v);
}

/// `s.length`: the number of scalars (STR2).
pub fn str_len(s: &str) -> i64 {
    s.chars().count() as i64
}

/// `s.slice(from)`: positions count scalars (STR2).
pub fn str_slice_from(s: &str, from: i64) -> String {
    s.chars().skip(from as usize).collect()
}

/// `TextWriter` of the prelude (STR4): text built across functions.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TextWriter {
    pub buf: String,
}

impl TextWriter {
    pub fn new() -> TextWriter {
        TextWriter { buf: String::new() }
    }
    pub fn write(&mut self, s: &str) {
        self.buf.push_str(s);
    }
    /// `toString(self)`: read-only receiver, owned result: a copy of the buffer.
    pub fn to_text(&self) -> String {
        self.buf.clone()
    }
    /// `toString(self)` with an owned receiver at its last use: a move.
    pub fn into_text(self) -> String {
        self.buf
    }
}

/// `Map<K, V>` that keeps insertion order (TYP5). Enough for the lab: no delete.
#[derive(Clone, Debug, PartialEq)]
pub struct Map<K: Hash + Eq + Clone, V> {
    index: HashMap<K, usize>,
    entries: Vec<(K, V)>,
}

impl<K: Hash + Eq + Clone, V> Map<K, V> {
    pub fn new() -> Map<K, V> {
        Map { index: HashMap::new(), entries: Vec::new() }
    }
    /// `map.set(key, value)`: both parameters are owned.
    pub fn set(&mut self, key: K, value: V) {
        match self.index.get(&key) {
            Some(&i) => self.entries[i].1 = value,
            None => {
                self.index.insert(key.clone(), self.entries.len());
                self.entries.push((key, value));
            }
        }
    }
    /// `map.get(key)`: a projection. It gives a view, not a copy.
    pub fn get<Q: ?Sized + Hash + Eq>(&self, key: &Q) -> Option<&V>
    where
        K: std::borrow::Borrow<Q>,
    {
        self.index.get(key).map(|&i| &self.entries[i].1)
    }
    pub fn get_mut<Q: ?Sized + Hash + Eq>(&mut self, key: &Q) -> Option<&mut V>
    where
        K: std::borrow::Borrow<Q>,
    {
        match self.index.get(key) {
            Some(&i) => Some(&mut self.entries[i].1),
            None => None,
        }
    }
    pub fn has<Q: ?Sized + Hash + Eq>(&self, key: &Q) -> bool
    where
        K: std::borrow::Borrow<Q>,
    {
        self.index.contains_key(key)
    }
    pub fn size(&self) -> i64 {
        self.entries.len() as i64
    }
    pub fn iter(&self) -> impl Iterator<Item = (&K, &V)> {
        self.entries.iter().map(|(k, v)| (k, v))
    }
}

/// `Set<T>` that keeps insertion order (TYP5).
#[derive(Clone, Debug, PartialEq)]
pub struct Set<T: Hash + Eq + Clone> {
    index: HashMap<T, usize>,
    items: Vec<T>,
}

impl<T: Hash + Eq + Clone> Set<T> {
    pub fn new() -> Set<T> {
        Set { index: HashMap::new(), items: Vec::new() }
    }
    pub fn from_items(items: Vec<T>) -> Set<T> {
        let mut s = Set::new();
        for it in items {
            s.add(it);
        }
        s
    }
    /// `set.add(item)`: the parameter is owned.
    pub fn add(&mut self, item: T) {
        if !self.index.contains_key(&item) {
            self.index.insert(item.clone(), self.items.len());
            self.items.push(item);
        }
    }
    pub fn has<Q: ?Sized + Hash + Eq>(&self, item: &Q) -> bool
    where
        T: std::borrow::Borrow<Q>,
    {
        self.index.contains_key(item)
    }
    pub fn size(&self) -> i64 {
        self.items.len() as i64
    }
    pub fn iter(&self) -> impl Iterator<Item = &T> {
        self.items.iter()
    }
}

/// One part of a template (STR4). `template!(a, b, c)` prints as one `String` and one push per part.
pub trait Push {
    fn push_to(&self, s: &mut String);
}
impl Push for str {
    fn push_to(&self, s: &mut String) {
        s.push_str(self)
    }
}
impl Push for String {
    fn push_to(&self, s: &mut String) {
        s.push_str(self)
    }
}
impl Push for i64 {
    fn push_to(&self, s: &mut String) {
        push_int(s, *self)
    }
}
impl Push for f64 {
    fn push_to(&self, s: &mut String) {
        push_float(s, *self)
    }
}
impl Push for bool {
    fn push_to(&self, s: &mut String) {
        s.push_str(if *self { "true" } else { "false" })
    }
}
impl<T: Push + ?Sized> Push for &T {
    fn push_to(&self, s: &mut String) {
        (**self).push_to(s)
    }
}

/// Short form of the code the emitter prints for a template: `String::new()` and one push per part.
#[allow(unused_macros)]
macro_rules! template {
    ($($part:expr),* $(,)?) => {{
        let mut t = String::new();
        $( Push::push_to(&$part, &mut t); )*
        t
    }};
}

/// Refined rule for a template that is written to a `TextWriter`: one push per part into the
/// writer, no temporary `String`.
#[allow(unused_macros)]
macro_rules! write_template {
    ($w:expr, $($part:expr),* $(,)?) => {{
        $( Push::push_to(&$part, &mut $w.buf); )*
    }};
}
