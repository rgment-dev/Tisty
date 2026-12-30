//! The secrets of a text under marks, however a page would dress them.

use std::iter::repeat;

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
        let all = self.veiled_lines(text).into_iter();
        all.map(|one| one.text).collect()
    }

    /// Each line as it is written, or as it reads once drawn when only that shows a secret it still holds.
    fn veiled_lines(&self, text: &str) -> Vec<Line> {
        let dressed = text.contains(['\\', '[', '*', '<', '>', '&', '`'])
            || text.chars().any(|one| !one.is_whitespace() && hides(one));
        let mut written = Veiler::new(Hides::Known, self.seal());
        let mut drawn = dressed.then(|| Veiler::new(Hides::Known, self.seal()));
        let mut veil = |line: &str| {
            let one = written.part(line);
            let held = one.found.len().max(usize::from(one.text != line));
            let Some(drawn) = &mut drawn else {
                return Line {
                    text: one.text,
                    held,
                };
            };
            let bare = undressed(&one.text);
            let other = drawn.part(&bare);
            match other.text != bare {
                true => Line {
                    held: held + other.found.len().max(1),
                    text: other.text,
                },
                false => Line {
                    text: one.text,
                    held,
                },
            }
        };
        lines(text).map(&mut veil).collect()
    }

    /// Each line with nothing out of sight named and no secret. What names a secret can be what is out of sight, on its line
    /// or above it, and then the line goes whole: with its name gone, the secret would no longer read as one.
    pub(super) fn told_lines(&self, text: &str) -> Vec<String> {
        let told = self.veiled_out_of_sight(text).into_iter();
        // Undressed to hide a secret, a line may join an id that was written in two pieces.
        told.map(|one| self.nothing_left(one)).collect()
    }

    fn veiled_out_of_sight(&self, text: &str) -> Vec<String> {
        let shown = self.out_of_sight(text);
        let told = self.veiled_lines(&shown);
        if shown == text {
            return told.into_iter().map(|one| one.text).collect();
        }
        let before = self.veiled_lines(text);
        let held = before.iter().map(|one| one.held).chain(repeat(0));
        told.into_iter()
            .zip(lines(&shown))
            .zip(held)
            .map(|((told, shown), held)| match told.held < held {
                true => format!("{OUT_OF_SIGHT}{}", ends(shown)),
                false => told.text,
            })
            .collect()
    }
}

struct Line {
    text: String,
    /// How many secrets it holds, one that went on from a line above included.
    held: usize,
}

/// A line without what a page takes away on drawing it: tags, links, marks, escapes and what draws nothing.
fn undressed(line: &str) -> String {
    let shown = untagged(&labels::bare(unquoted(line)));
    plain(&shown)
        .chars()
        .filter(|one| one.is_whitespace() || !hides(*one) && !matches!(one, '*' | '`'))
        .collect()
}

fn untagged(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut from = 0;
    let mut shuts = 0;
    for (at, _) in line.match_indices('<') {
        if at < from {
            continue;
        }
        // Kept from one to the next, or a line of nothing but openings would be read again from each.
        if shuts < at {
            let Some(next) = line[at..].find('>') else {
                break;
            };
            shuts = at + next;
        }
        if line[at + 1..].starts_with(|one: char| one.is_ascii_alphabetic() || one == '/') {
            out.push_str(&line[from..at]);
            from = shuts + 1;
        }
    }
    out.push_str(&line[from..]);
    out
}

/// Past the marks of a quote or a heading. How far in the rest stands is kept, since that says what goes under what.
fn unquoted(line: &str) -> &str {
    let mut rest = line;
    while let Some(past) = rest.trim_start_matches(' ').strip_prefix(['>', '#']) {
        rest = past.strip_prefix(' ').unwrap_or(past);
    }
    rest
}
