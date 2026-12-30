//! English and Vietnamese. The English words are the key, so the code stays readable;
//! a test makes sure that every one of them has its Vietnamese.
use std::{cell::Cell, collections::HashMap, sync::OnceLock};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, serde::Serialize, serde::Deserialize)]
pub enum Lang { #[default] En, Vi }

thread_local!(static NOW: Cell<Lang> = const { Cell::new(Lang::En) });
static ALL: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub fn set(l: Lang) { NOW.set(l); ALL.store(l == Lang::Vi, std::sync::atomic::Ordering::Relaxed); }
/// The language as other threads see it.
pub fn shared() -> Lang { if ALL.load(std::sync::atomic::Ordering::Relaxed) { Lang::Vi } else { Lang::En } }
pub fn now() -> Lang { NOW.get() }

pub fn tr(s: &'static str) -> &'static str {
    if now() == Lang::En { return s; }
    static MAP: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    MAP.get_or_init(|| table().collect()).get(s).copied().unwrap_or(s)
}
/// A pair is one English line and one Vietnamese line, separated from the
/// next pair by a blank line. str::lines handles both LF and CRLF without
/// copying the whole table or leaving a carriage return in a translation.
fn pairs(text: &str) -> impl Iterator<Item = (&str, &str)> {
    let mut lines = text.lines().peekable();
    std::iter::from_fn(move || loop {
        let a = lines.by_ref().find(|line| !line.trim().is_empty())?;
        let b = lines.next()?;
        if b.trim().is_empty() { continue; }
        // Ignore malformed blocks without shifting the following pairs.
        if lines.peek().is_some_and(|line| !line.trim().is_empty()) {
            while lines.peek().is_some_and(|line| !line.trim().is_empty()) { lines.next(); }
            continue;
        }
        return Some((a, b));
    })
}
/// Pairs from vi.txt. `\n` stands for a new line inside a label.
pub fn table() -> impl Iterator<Item = (&'static str, &'static str)> {
    fn un(s: &'static str) -> &'static str { if s.contains("\\n") { Box::leak(s.replace("\\n", "\n").into_boxed_str()) } else { s } }
    pairs(include_str!("vi.txt")).map(|(a, b)| (un(a), un(b)))
}
/// For words that are not known when the app is built, such as parts of a longer text.
pub fn find(s: &str) -> &str {
    if now() == Lang::En { return s; }
    static MAP: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    MAP.get_or_init(|| table().collect()).get(s).copied().unwrap_or(s)
}

#[cfg(test)]
mod test {
    #[test]
    fn translations_are_the_same_with_lf_and_crlf() {
        let lf = include_str!("vi.txt").replace("\r\n", "\n");
        let crlf = lf.replace('\n', "\r\n");
        let a: Vec<_> = super::pairs(&lf).collect();
        let b: Vec<_> = super::pairs(&crlf).collect();
        assert_eq!(a, b);
        assert!(a.len() > 550, "translation table unexpectedly truncated");
        assert!(b.iter().all(|(key, value)| !key.contains('\r') && !value.contains('\r')));
    }
    #[test]
    fn mixed_endings_and_malformed_blocks_do_not_shift_pairs() {
        let text = "Open\r\nMở\r\n\r\nmissing translation\n\nextra\nlines\nignored\n\nLight\nSáng\r\n";
        assert_eq!(super::pairs(text).collect::<Vec<_>>(), [("Open", "Mở"), ("Light", "Sáng")]);
    }
    /// Every text the interface asks for by name has its Vietnamese.
    #[test]
    fn all_there() {
        let have: std::collections::HashSet<_> = super::table().map(|t| t.0).collect();
        let mut missing = vec![];
        let mut dirs = vec![std::path::PathBuf::from("src")];
        while let Some(d) = dirs.pop() {
            for e in std::fs::read_dir(d).unwrap().flatten() {
                let p = e.path();
                if p.is_dir() { dirs.push(p); continue; }
                if p.extension().is_none_or(|e| e != "rs") || p.ends_with("i18n.rs") { continue; }
                let s = std::fs::read_to_string(&p).unwrap();
                for part in s.split("tr(\"").skip(1) { let t = part.split('"').next().unwrap(); if !have.contains(t) { missing.push(t.to_string()); } }
            }
        }
        assert!(missing.is_empty(), "no Vietnamese for {missing:?}");
    }
}
