use std::borrow::Cow;
use std::path::Path;

use crate::Result;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Compared {
    Told(tisty_markdown::Compared),
    TooLong,
    /// Pruned since it was listed, or a version only another machine keeps.
    NotKept,
}

pub fn compared(data: &Path, id: &str, was: &str, now_or_today: Option<&str>) -> Result<Compared> {
    let docs = data.join("docs");
    crate::docs::resolve(&docs, id)?;
    let kept = |print: &str| String::from_utf8(super::named::read(data, id, print)?).ok();
    let Some(before) = kept(was) else {
        return Ok(Compared::NotKept);
    };
    let after = match now_or_today {
        Some(print) => kept(print),
        None => Some(crate::docs::read(&docs, id)?),
    };
    Ok(match after {
        Some(after) => {
            tisty_markdown::compared(&before, &after).map_or(Compared::TooLong, Compared::Told)
        }
        None => Compared::NotKept,
    })
}

pub const LINES_AT_MOST: usize = 2_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Same,
    Gone,
    Came,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    pub side: Side,
    pub text: String,
}

/// The part of a change that was too long to tell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LeftOut {
    /// How many of the lines told come before it.
    pub after: usize,
    pub gone: usize,
    pub came: usize,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Lines {
    pub lines: Vec<Line>,
    pub gone: usize,
    pub came: usize,
    /// What changed is longer than the lines told of it.
    pub cut: bool,
    pub left_out: Option<LeftOut>,
    /// The bytes differ where no line shows it: how the lines end, or what is no text.
    pub untold: bool,
}

/// Any two bodies, whatever they are of. Only what lies between the first change and the last is weighed, so a long
/// body with a small change is told whole.
pub fn by_lines(was: &[u8], now: &[u8]) -> Lines {
    let (a, b) = (apart(was), apart(now));
    let (head, tail) = alike(&a, &b);
    let (gone, came) = (&a[head..a.len() - tail], &b[head..b.len() - tail]);
    let mut out = Lines {
        cut: gone.len().max(came.len()) > LINES_AT_MOST,
        untold: ends(&a).zip(ends(&b)).is_some_and(|(was, now)| was != now),
        ..Lines::default()
    };
    out.same(&a[..head], &b[..head]);
    let most = |lines: &[Told<'_>]| lines.len().min(LINES_AT_MOST);
    out.weighed(&gone[..most(gone)], &came[..most(came)]);
    out.left_out = out.cut.then(|| LeftOut {
        after: out.lines.len(),
        gone: gone.len() - most(gone),
        came: came.len() - most(came),
    });
    out.same(&a[a.len() - tail..], &b[b.len() - tail..]);
    out
}

/// Every line between the first change and the last, of each body, however many they are.
pub fn between(was: &[u8], now: &[u8]) -> (Vec<String>, Vec<String>) {
    let (a, b) = (apart(was), apart(now));
    let (head, tail) = alike(&a, &b);
    let told = |all: &[Told<'_>]| {
        let changed = &all[head..all.len() - tail];
        changed.iter().map(|one| one.text.to_string()).collect()
    };
    (told(&a), told(&b))
}

// How many lines both begin with, and how many both end with.
fn alike(a: &[Told<'_>], b: &[Told<'_>]) -> (usize, usize) {
    let same = |(one, other): &(&Told<'_>, &Told<'_>)| one == other;
    let head = a.iter().zip(b).take_while(same).count();
    let ends = a[head..].iter().rev().zip(b[head..].iter().rev());
    (head, ends.take_while(same).count())
}

// Alike by what a person reads of it; its bytes tell what that leaves out.
struct Told<'a> {
    text: Cow<'a, str>,
    bytes: &'a [u8],
}

impl PartialEq for Told<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.text == other.text
    }
}

fn apart(body: &[u8]) -> Vec<Told<'_>> {
    body.split_inclusive(|byte| *byte == b'\n')
        .map(|bytes| {
            let bare = bytes
                .strip_suffix(b"\r\n")
                .or_else(|| bytes.strip_suffix(b"\n"));
            Told {
                text: String::from_utf8_lossy(bare.unwrap_or(bytes)),
                bytes,
            }
        })
        .collect()
}

// Whether some line ends in CRLF, and some in LF alone; none for a body with no line ended.
fn ends(lines: &[Told<'_>]) -> Option<(bool, bool)> {
    let crlf = lines.iter().any(|one| one.bytes.ends_with(b"\r\n"));
    let bare = |one: &Told<'_>| one.bytes.ends_with(b"\n") && !one.bytes.ends_with(b"\r\n");
    let lf = lines.iter().any(bare);
    (crlf || lf).then_some((crlf, lf))
}

impl Lines {
    fn same(&mut self, was: &[Told<'_>], now: &[Told<'_>]) {
        self.untold |= was.iter().zip(now).any(|(a, b)| a.bytes != b.bytes);
        self.told(Side::Same, was);
    }

    fn told(&mut self, side: Side, lines: &[Told<'_>]) {
        match side {
            Side::Same => {}
            Side::Gone => self.gone += lines.len(),
            Side::Came => self.came += lines.len(),
        }
        self.lines.extend(lines.iter().map(|one| Line {
            side,
            text: one.text.to_string(),
        }));
    }

    fn weighed(&mut self, a: &[Told<'_>], b: &[Told<'_>]) {
        let (mut i, mut j) = (0, 0);
        for (to_a, to_b) in crate::lcs::pairs(a, b) {
            self.told(Side::Gone, &a[i..to_a]);
            self.told(Side::Came, &b[j..to_b]);
            self.same(&a[to_a..=to_a], &b[to_b..=to_b]);
            (i, j) = (to_a + 1, to_b + 1);
        }
        self.told(Side::Gone, &a[i..]);
        self.told(Side::Came, &b[j..]);
    }
}

#[cfg(test)]
#[path = "compared_test.rs"]
mod tests;
