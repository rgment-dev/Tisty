//! A line as a person would read it: what a string of JSON, an address or a terminal writes escaped is one letter here,
//! and each place still leads to where it is in the line.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::ops::Range;

pub(super) struct View {
    pub text: String,
    // Where the distance between a place here and in the line changes.
    turns: Vec<(usize, usize)>,
    line: String,
    object: bool,
    unseen: bool,
    // What was looked for and from where, with where it was: a line with a thousand names is still read once.
    seen: RefCell<BTreeMap<What, (usize, Option<usize>)>>,
}

// A letter, or one that stands for something else to look for, and how many strings in.
type What = (char, u32);

const ESC: u8 = 0x1b;
pub(super) const NOTHING: char = '\u{2}';

impl View {
    pub fn plain(line: &str) -> Self {
        Self {
            text: line.to_owned(),
            turns: vec![(0, 0)],
            line: line.to_owned(),
            object: opens_an_object(line),
            unseen: false,
            seen: RefCell::default(),
        }
    }

    pub fn of(line: &str) -> Self {
        Self::read(line, false)
    }

    /// As it is seen: what shows nothing is not there, so the words it was in the middle of are one.
    pub fn joined(line: &str) -> Self {
        Self::read(line, true)
    }

    fn read(line: &str, joins: bool) -> Self {
        let mut unseen = false;
        let bytes = line.as_bytes();
        let mut text = String::with_capacity(line.len());
        let mut turns = vec![(0, 0)];
        let (mut at, mut from) = (0, 0);
        while at < bytes.len() {
            let read = match bytes[at] {
                b'\\' => {
                    let run = bytes[at..].iter().take_while(|one| **one == b'\\').count();
                    let read = escaped(bytes, at, run);
                    if read.is_none() {
                        at += run - 1;
                    }
                    read
                }
                b'%' => percent(bytes, at).map(|(one, next)| (at, one, next)),
                b'&' => entity(line, at).map(|(one, next)| (at, one, next)),
                ESC => Some((at, NOTHING, colour(bytes, at + 1))),
                0xc2 | 0xe2 | 0xef => UNSEEN
                    .iter()
                    .find(|one| bytes[at..].starts_with(one.as_bytes()))
                    .map(|one| (at, NOTHING, at + one.len())),
                _ => None,
            };
            let Some((start, one, next)) = read else {
                at += 1;
                continue;
            };
            text.push_str(&line[from..start]);
            unseen |= one == NOTHING;
            if one != NOTHING || !joins {
                text.push(one);
            }
            turns.push((text.len(), next));
            at = next;
            from = next;
        }
        text.push_str(&line[from..]);
        Self {
            object: opens_an_object(&text),
            text,
            turns,
            line: line.to_owned(),
            unseen,
            seen: RefCell::default(),
        }
    }

    pub fn escapes(&self) -> bool {
        self.turns.len() > 1
    }

    /// Whether something in it shows nothing: a colour, a space with no width.
    pub fn holds_unseen(&self) -> bool {
        self.unseen
    }

    /// Whether it is a string with line breaks of its own written out.
    pub fn holds_lines(&self) -> bool {
        self.text.contains('\n')
    }

    pub fn raw(&self, at: usize) -> usize {
        if at >= self.text.len() {
            return self.line.len();
        }
        let turn = self.turns.partition_point(|(here, _)| *here <= at) - 1;
        let (here, raw) = self.turns[turn];
        raw + (at - here)
    }

    pub fn span(&self, at: Range<usize>) -> Range<usize> {
        let (from, to) = (self.raw(at.start), self.raw(at.end));
        let said = &self.line.as_bytes()[from..to];
        let run = said.iter().rev().take_while(|one| **one == b'\\').count();
        // What a last backslash escapes would lose it.
        let halved = run % 2 == 1 && to < self.line.len();
        from..to - usize::from(halved)
    }

    /// How many strings inside each other the quote at this place belongs to.
    pub fn level(&self, at: usize) -> u32 {
        let said = &self.line.as_bytes()[self.raw(at)..self.raw(at + 1)];
        let run = said.iter().take_while(|one| **one == b'\\').count();
        match said.len() {
            1 => 0,
            long if long == run + 1 => (run + 1).ilog2(),
            _ => 1,
        }
    }

    /// The first place from this one on that `find` gives, which must not depend on where it starts.
    pub fn next(
        &self,
        what: What,
        at: usize,
        find: impl FnOnce() -> Option<usize>,
    ) -> Option<usize> {
        let before = self.seen.borrow().get(&what).copied();
        if let Some((from, to)) = before
            && from <= at
            && to.is_none_or(|to| at <= to)
        {
            return to;
        }
        let told = find();
        self.seen.borrow_mut().insert(what, (at, told));
        told
    }

    /// The next quote like this one, of the same string or of one around it.
    pub fn quote(&self, with: char, at: usize, level: u32) -> Option<usize> {
        self.next((with, level), at, || {
            self.text[at..]
                .match_indices(with)
                .map(|(long, _)| at + long)
                .find(|at| self.level(*at) <= level)
        })
    }

    /// Where the string that holds this place ends, when the line is an object written in one.
    pub fn string_ends(&self, at: usize, level: u32) -> Option<usize> {
        self.is_an_object().then_some(())?;
        self.next(('}', level), at, || {
            self.text[at..]
                .match_indices('"')
                .map(|(long, _)| at + long)
                .find(|quote| {
                    let after = self.text[quote + 1..].trim_start_matches(' ');
                    self.level(*quote) <= level
                        && (after.is_empty() || after.starts_with([',', '}', ']', ':', '\n']))
                })
        })
    }

    /// Where the string that holds the line break at this place opens.
    pub fn string_opens(&self, at: usize) -> usize {
        if !self.is_an_object() || at >= self.text.len() {
            return 0;
        }
        let depth = self.depth(at);
        self.text[..at]
            .rmatch_indices('"')
            .find(|(quote, _)| self.level(*quote) <= depth)
            .map_or(0, |(quote, _)| quote + 1)
    }

    /// Whether the line is an object written in one, and this quote is one of its own.
    pub fn closes_an_object(&self, at: usize) -> bool {
        self.is_an_object() && self.level(at) == 0
    }

    /// Whether the line is an object written in one, and not a piece of something else.
    pub fn is_an_object(&self) -> bool {
        self.object
    }

    /// Whether the line break at this place is one that a command says it goes on past.
    pub fn carries_on(&self, at: usize) -> bool {
        let said = &self.line.as_bytes()[self.raw(at)..self.raw(at + 1)];
        let run = said.iter().take_while(|one| **one == b'\\').count();
        // One of its own and one of the break, twice as many for each string around them.
        run > 0 && (run >> run.trailing_zeros()) == 3
    }

    /// Whether what ends here says that it goes on in the next line.
    pub fn goes_on_past(&self, ends: usize) -> bool {
        self.text[..ends].trim_end().ends_with('\\')
            || (ends < self.text.len() && self.carries_on(ends))
    }

    /// Whether these backslashes stand for a letter that this view shows as it is written.
    pub fn escapes_at(&self, at: usize) -> bool {
        if self.escapes() || !self.is_an_object() {
            return false;
        }
        let after = self.text[at..].trim_start_matches('\\');
        after.starts_with(['n', 'r', 't', 'u', '"', '\'', '/', 'b', 'f'])
    }

    /// How many strings hold the line break at this place.
    pub fn depth(&self, at: usize) -> u32 {
        let said = &self.line.as_bytes()[self.raw(at)..self.raw(at + 1)];
        let run = said.iter().take_while(|one| **one == b'\\').count();
        run.max(1).ilog2()
    }
}

fn opens_an_object(text: &str) -> bool {
    text.trim_start().starts_with(['{', '[', '"'])
}

const UNSEEN: &[&str] = &[
    "\u{ad}", "\u{200b}", "\u{200c}", "\u{200d}", "\u{2060}", "\u{feff}",
];

// Where the escape starts, what it says and where what follows it does.
fn escaped(bytes: &[u8], at: usize, run: usize) -> Option<(usize, char, usize)> {
    let next = at + run;
    let one = *bytes.get(next)?;
    let letter = match one {
        // Of `\\\"` two are a backslash of the string itself, unless the string is inside another.
        b'"' | b'\'' | b'`' => {
            let own = (1usize << run.trailing_ones()) - 1;
            return (own > 0).then(|| (next - own, char::from(one), next + 1));
        }
        b'n' | b'r' => '\n',
        b't' => '\t',
        b'/' => '/',
        b'b' | b'f' | b'v' | b'a' => NOTHING,
        b'e' => return Some((at, NOTHING, colour(bytes, next + 1))),
        b'0' if bytes[next..].starts_with(b"033") => {
            return Some((at, NOTHING, colour(bytes, next + 3)));
        }
        b'u' => {
            let said = hex(bytes.get(next + 1..next + 5)?)?;
            return Some(shown(at, said, bytes, next + 5));
        }
        b'x' => {
            let said = hex(bytes.get(next + 1..next + 3)?)?;
            return Some(shown(at, said, bytes, next + 3));
        }
        _ => return None,
    };
    Some((at, letter, next + 1))
}

fn shown(at: usize, said: u32, bytes: &[u8], next: usize) -> (usize, char, usize) {
    if said == u32::from(ESC) {
        return (at, NOTHING, colour(bytes, next));
    }
    let one = char::from_u32(said).unwrap_or(NOTHING);
    (at, plain(one), next)
}

fn plain(one: char) -> char {
    match one {
        '\r' => '\n',
        '\n' | '\t' => one,
        one if one.is_control() => NOTHING,
        one => one,
    }
}

fn percent(bytes: &[u8], at: usize) -> Option<(char, usize)> {
    let one = u8::try_from(hex(bytes.get(at + 1..at + 3)?)?).ok()?;
    let told = one.is_ascii_graphic() || one.is_ascii_whitespace();
    told.then(|| (plain(char::from(one)), at + 3))
}

fn hex(said: &[u8]) -> Option<u32> {
    said.iter().try_fold(0, |all, one| {
        Some(all * 16 + char::from(*one).to_digit(16)?)
    })
}

const ENTITIES: &[(&str, char)] = &[
    ("quot", '"'),
    ("apos", '\''),
    ("amp", '&'),
    ("lt", '<'),
    ("gt", '>'),
    ("nbsp", ' '),
    ("equals", '='),
    ("colon", ':'),
];

fn entity(line: &str, at: usize) -> Option<(char, usize)> {
    let said = &line.as_bytes()[at + 1..];
    let long = said.iter().take(10).position(|one| *one == b';')?;
    let name = line.get(at + 1..at + 1 + long)?;
    let one = match name.strip_prefix('#') {
        Some(number) => {
            let number = match number.strip_prefix(['x', 'X']) {
                Some(hex) => u32::from_str_radix(hex, 16),
                None => number.parse(),
            };
            plain(char::from_u32(number.ok()?)?)
        }
        None => ENTITIES.iter().find(|(said, _)| *said == name)?.1,
    };
    Some((one, at + long + 2))
}

// Past the colour a terminal is told, when one follows.
fn colour(bytes: &[u8], at: usize) -> usize {
    if bytes.get(at) != Some(&b'[') {
        return at;
    }
    let told = bytes[at + 1..]
        .iter()
        .take(32)
        .take_while(|one| (b'0'..=b'?').contains(one))
        .count();
    match bytes.get(at + 1 + told) {
        Some(end) if end.is_ascii_alphabetic() => at + 2 + told,
        _ => at,
    }
}
