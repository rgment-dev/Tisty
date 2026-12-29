//! The secrets of a text under marks, however a page would dress them.

use super::gate::Gate;
use super::labels::{self, OUT_OF_SIGHT, plain};
use super::names::{ends, lines};
use crate::text::hides;
use crate::veiled::{Hides, Seal, Veiler};

impl Gate<'_> {
    fn seal(&self) -> Seal {
        let nth = self.given.replace(self.given.get() + 1);
        Seal::new(self.key, format!("agent context {} {nth}", self.about))
    }

    pub(super) fn veiled(&self, text: &str) -> String {
        self.veiled_lines(text).concat()
    }

    /// Each line as it is written, or as it reads once drawn when only that shows the secret it holds.
    fn veiled_lines(&self, text: &str) -> Vec<String> {
        let dressed = text.contains(['\\', '[', '*', '<', '>', '&', '`'])
            || text.chars().any(|one| !one.is_whitespace() && hides(one));
        let mut written = Veiler::new(Hides::Known, self.seal());
        let mut drawn = dressed.then(|| Veiler::new(Hides::Known, self.seal()));
        let mut veil = |line: &str| {
            let one = written.part(line);
            let Some(drawn) = &mut drawn else {
                return one.text;
            };
            let bare = undressed(line);
            let other = drawn.part(&bare);
            let more = one.text == line || other.found.len() > one.found.len();
            match other.text != bare && more {
                true => other.text,
                false => one.text,
            }
        };
        lines(text).map(&mut veil).collect()
    }

    /// Each line with nothing out of sight named and no secret. What names a secret can be what is out of sight, and then
    /// the line goes whole: with its name gone, the secret would no longer read as one.
    pub(super) fn told_lines(&self, text: &str) -> Vec<String> {
        let shown = self.out_of_sight(text);
        let told = self.veiled_lines(&shown);
        if shown == text {
            return told;
        }
        let before = self.veiled_lines(text);
        let held = lines(text)
            .zip(&before)
            .map(|(line, veiled)| line != veiled);
        let changed = lines(text).zip(lines(&shown)).map(|(was, now)| was != now);
        let missed: Vec<bool> = held.zip(changed).map(|(one, other)| one && other).collect();
        told.into_iter()
            .zip(lines(&shown))
            .enumerate()
            .map(|(nth, (told, shown))| {
                match told == shown && missed.get(nth).copied().unwrap_or(false) {
                    true => format!("{OUT_OF_SIGHT}{}", ends(shown)),
                    false => told,
                }
            })
            .collect()
    }
}

/// A line without what a page takes away on drawing it: tags, links, marks, escapes and what draws nothing.
fn undressed(line: &str) -> String {
    let line = line.trim_start_matches(['>', '#', ' ']);
    let mut shown = labels::bare(line);
    while let Some(at) = shown.rfind('<') {
        let ends = shown[at..].find('>').filter(|_| {
            shown[at + 1..].starts_with(|one: char| one.is_ascii_alphabetic() || one == '/')
        });
        match ends {
            Some(long) => shown.replace_range(at..at + long + 1, ""),
            None => break,
        }
    }
    plain(&shown)
        .chars()
        .filter(|one| one.is_whitespace() || !hides(*one) && !matches!(one, '*' | '`'))
        .collect()
}
