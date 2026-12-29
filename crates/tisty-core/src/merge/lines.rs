//! Two texts that come from one, put together line by line. What nobody touched keeps its bytes, and nothing either side
//! wrote goes unsaid: every piece tells who changed it and what it said before.
use std::collections::HashMap;
use std::ops::Range;

use super::Pick;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hand {
    Nobody,
    Mine,
    Theirs,
    /// Both, and they say the same.
    Alike,
    /// Both, and they say something else.
    Torn,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Piece<'a> {
    pub hand: Hand,
    pub was: &'a str,
    pub mine: &'a str,
    pub theirs: &'a str,
}

struct Text<'a> {
    whole: &'a str,
    lines: Vec<&'a str>,
    starts: Vec<usize>,
}

impl<'a> Text<'a> {
    fn of(whole: &'a str) -> Self {
        let mut starts = vec![0];
        let mut lines = Vec::new();
        let mut at = 0;
        for line in whole.split_inclusive('\n') {
            at += line.len();
            starts.push(at);
            lines.push(bare(line));
        }
        Self {
            whole,
            lines,
            starts,
        }
    }

    fn between(&self, lines: Range<usize>) -> &'a str {
        &self.whole[self.starts[lines.start]..self.starts[lines.end]]
    }
}

// How a line ends is no change of its words.
fn bare(line: &str) -> &str {
    let line = line.strip_suffix('\n').unwrap_or(line);
    line.strip_suffix('\r').unwrap_or(line)
}

fn worded(text: &str) -> impl Iterator<Item = &str> {
    text.split_inclusive('\n').map(bare)
}

#[derive(Debug, Clone)]
struct Edit {
    was: Range<usize>,
    now: Range<usize>,
}

// Too much to weigh is one edit from the first change to the last, which is true and only coarser.
fn edits(base: &[&str], other: &[&str]) -> Vec<Edit> {
    let alike = |(one, two): &(&&str, &&str)| one == two;
    let head = base.iter().zip(other).take_while(alike).count();
    let (a, b) = (&base[head..], &other[head..]);
    let tail = a.iter().rev().zip(b.iter().rev()).take_while(alike).count();
    let (a, b) = (&a[..a.len() - tail], &b[..b.len() - tail]);
    let mut out = Vec::new();
    let (mut i, mut j) = (0, 0);
    for (to_i, to_j) in crate::lcs::pairs(a, b)
        .into_iter()
        .chain(std::iter::once((a.len(), b.len())))
    {
        if to_i > i || to_j > j {
            out.push(Edit {
                was: head + i..head + to_i,
                now: head + j..head + to_j,
            });
        }
        (i, j) = (to_i + 1, to_j + 1);
    }
    out
}

struct Side<'a> {
    text: Text<'a>,
    edits: std::iter::Peekable<std::vec::IntoIter<Edit>>,
    at: usize,
}

impl<'a> Side<'a> {
    fn of(base: &Text<'a>, whole: &'a str) -> Self {
        let text = Text::of(whole);
        let edits = edits(&base.lines, &text.lines).into_iter().peekable();
        Self { text, edits, at: 0 }
    }

    fn next(&mut self) -> Option<usize> {
        self.edits.peek().map(|one| one.was.start)
    }

    fn taken(&mut self, many: usize) -> &'a str {
        let from = self.at;
        self.at += many;
        self.text.between(from..self.at)
    }
}

// Changes that touch are one place: which goes first is not for anybody to guess.
pub fn pieces<'a>(base: &'a str, mine: &'a str, theirs: &'a str) -> Vec<Piece<'a>> {
    let base = Text::of(base);
    let mut sides = [Side::of(&base, mine), Side::of(&base, theirs)];
    let mut out = Vec::new();
    let mut at = 0;
    loop {
        let first = sides.iter_mut().filter_map(Side::next).min();
        let from = first.unwrap_or(base.lines.len());
        if from > at {
            let [mine, theirs] = sides.each_mut().map(|one| one.taken(from - at));
            out.push(Piece {
                hand: Hand::Nobody,
                was: base.between(at..from),
                mine,
                theirs,
            });
        }
        if first.is_none() {
            return out;
        }
        let mut ends = from;
        let mut grown = [0_isize; 2];
        let mut touched = [false; 2];
        while let Some(which) = (0..2).find(|n| sides[*n].next().is_some_and(|one| one <= ends)) {
            if let Some(edit) = sides[which].edits.next() {
                ends = ends.max(edit.was.end);
                grown[which] += edit.now.len() as isize - edit.was.len() as isize;
                touched[which] = true;
            }
        }
        let long = |which: usize| (ends - from).saturating_add_signed(grown[which]);
        let (mine_long, theirs_long) = (long(0), long(1));
        let mine = sides[0].taken(mine_long);
        let theirs = sides[1].taken(theirs_long);
        out.push(Piece {
            hand: match touched {
                [true, false] => Hand::Mine,
                [false, _] => Hand::Theirs,
                _ if worded(mine).eq(worded(theirs)) => Hand::Alike,
                _ => Hand::Torn,
            },
            was: base.between(from..ends),
            mine,
            theirs,
        });
        at = ends;
    }
}

/// The whole text, with one pick for each torn piece, in order; none when they are not as many.
pub fn woven(pieces: &[Piece<'_>], picks: &[Pick]) -> Option<String> {
    let torn = pieces.iter().filter(|one| one.hand == Hand::Torn).count();
    if torn != picks.len() {
        return None;
    }
    let mut picks = picks.iter();
    let mut out = String::new();
    for one in pieces {
        let pick = match one.hand {
            Hand::Nobody | Hand::Mine | Hand::Alike => Pick::Mine,
            Hand::Theirs => Pick::Theirs,
            Hand::Torn => *picks.next()?,
        };
        if pick != Pick::Theirs {
            laid(&mut out, one.mine);
        }
        if pick != Pick::Mine {
            laid(&mut out, one.theirs);
        }
    }
    Some(out)
}

/// Whether some line comes fewer times than both sides say it, or more than either does: each took out another copy of
/// it, or put it in another place. No line is torn by that, so whoever reads the whole is told to look.
pub fn uneven(whole: &str, mine: &str, theirs: &str) -> bool {
    let tally = |text| {
        let mut many: HashMap<&str, usize> = HashMap::new();
        for line in worded(text).filter(|line| !line.trim().is_empty()) {
            *many.entry(line).or_default() += 1;
        }
        many
    };
    let (out, mine, theirs) = (tally(whole), tally(mine), tally(theirs));
    let of = |all: &HashMap<&str, usize>, line: &str| all.get(line).copied().unwrap_or_default();
    let more = |line: &&str| of(&out, line) > of(&mine, line).max(of(&theirs, line));
    let fewer = |line: &&str| of(&out, line) < of(&mine, line).min(of(&theirs, line));
    out.keys().any(more) || mine.keys().any(fewer)
}

// The last line of a text may end in nothing, and here something can come after it.
fn laid(out: &mut String, said: &str) {
    if !said.is_empty() && !out.is_empty() && !out.ends_with('\n') {
        out.push('\n');
    }
    out.push_str(said);
}

#[cfg(test)]
#[path = "lines_test.rs"]
mod tests;
