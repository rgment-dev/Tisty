//! What a text says with its secrets under a mark. The mark carries a number only Tisty gives, so a text that holds one
//! is told apart from any other on every computer, and nothing of the secret can be worked out from it.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::veil_key::VeilKey;

mod commands;
mod links;
mod names;
mod open;
mod pairs;
mod pieces;
mod private_key;
mod reading;
mod table;
mod value;
mod variables;
mod view;

pub use reading::{says_more, text_of};

use open::Left;
use table::Rows;
use view::View;

const DOT: char = '•';
const DOTS: &str = "••••••••";
const NUMBER: usize = 10;
const CHECK: usize = 6;
const LETTERS: &[u8; 32] = b"0123456789abcdefghjkmnpqrstvwxyz";

/// What gives each mark its number: a key of this computer and where the text comes from, never what it hides.
#[derive(Clone, PartialEq, Eq)]
pub struct Seal {
    key: [u8; 32],
    about: String,
    hides: bool,
}

// Its key is never told, nor written where somebody looks for what broke.
impl std::fmt::Debug for Seal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Seal")
    }
}

impl Seal {
    pub fn new(key: [u8; 32], about: impl Into<String>) -> Self {
        Self {
            key,
            about: about.into(),
            hides: true,
        }
    }

    /// Hides nothing: only for what the person said may go as it is.
    pub fn open() -> Self {
        Self {
            hides: false,
            ..Self::new([0; 32], "")
        }
    }

    pub fn hides(&self) -> bool {
        self.hides
    }

    /// A print to go on with, which says nothing to whoever has not the key.
    pub(crate) fn print(&self) -> Sha256 {
        Sha256::new()
            .chain_update(b"tisty.print.v1\0")
            .chain_update(self.key)
            .chain_update((self.about.len() as u64).to_be_bytes())
            .chain_update(self.about.as_bytes())
    }

    // By its place in the text: the same file reads the same twice, and trying secrets one by one tells nothing.
    fn mark(&self, nth: usize) -> String {
        use hmac::{KeyInit, Mac};
        // As long as a block of the hash, which is what fills a shorter key anyway.
        let mut key = [0; 64];
        key[..self.key.len()].copy_from_slice(&self.key);
        let mut mac = hmac::Hmac::<Sha256>::new(&key.into());
        mac.update(self.about.as_bytes());
        mac.update(&[0]);
        mac.update(&(nth as u64).to_be_bytes());
        let number = lettered(&mac.finalize().into_bytes(), NUMBER);
        let check = check_of(&number);
        format!("{DOTS}{number}{check}")
    }
}

fn lettered(bytes: &[u8], many: usize) -> String {
    bytes
        .iter()
        .take(many)
        .map(|one| char::from(LETTERS[usize::from(one % 32)]))
        .collect()
}

fn check_of(number: &str) -> String {
    let said = Sha256::digest(format!("tisty.veil.v1\0{number}"));
    lettered(&said, CHECK)
}

fn marks_in(text: &str) -> impl Iterator<Item = Range<usize>> {
    // Dots typed right before a mark join its own, so only the last ones are looked at.
    let ends = text
        .match_indices(DOT)
        .map(|(at, _)| at + DOT.len_utf8())
        .filter(|at| !text[*at..].starts_with(DOT));
    ends.filter_map(|from| {
        let at = from.checked_sub(DOTS.len())?;
        let number = text.get(from..from + NUMBER)?;
        let ends = from + NUMBER + CHECK;
        let check = text.get(from + NUMBER..ends)?;
        (text.get(at..from)? == DOTS
            && check.eq_ignore_ascii_case(&check_of(&number.to_ascii_lowercase())))
        .then_some(at..ends)
    })
}

/// Whether the text holds a mark Tisty gave, its dots escaped or not. Dots typed by hand are only dots.
pub fn holds_a_mark(text: &str) -> bool {
    let escaped = ["\\u2022", "&#"].iter().any(|one| text.contains(one));
    marks_in(text).next().is_some() || (escaped && marks_in(&View::of(text).text).next().is_some())
}

/// The text with only the dots of each mark, to set side by side two texts whose marks count from other places.
pub fn unnumbered(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut from = 0;
    for mark in marks_in(text) {
        out.push_str(&text[from..mark.start + DOTS.len()]);
        from = mark.end;
    }
    out.push_str(&text[from..]);
    out
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hides {
    /// What reads as a secret.
    Known,
    /// Every value, whatever it is.
    Every,
}

// What people add after `.env`, and after a name of their own.
const OF_VARIABLES: &[&str] = &[
    "local",
    "dev",
    "development",
    "prod",
    "production",
    "staging",
    "test",
    "example",
    "sample",
    "bak",
    "backup",
    "old",
    "dist",
];

impl Hides {
    /// A file of variables is there to keep secrets, so none of its values is judged.
    pub fn of(name: &str) -> Self {
        let name = name
            .rsplit(['/', '\\'])
            .next()
            .unwrap_or(name)
            .to_lowercase();
        let own = name.strip_prefix(".env").is_some_and(|rest| {
            rest == "rc" || !rest.starts_with(|one: char| one.is_alphanumeric())
        });
        let after = name
            .rsplit_once(".env.")
            .is_some_and(|(_, last)| OF_VARIABLES.contains(&last));
        match own || after || name.ends_with(".env") {
            true => Self::Every,
            false => Self::Known,
        }
    }
}

/// One thing under a mark: what it is called and its line, never what it says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub named: String,
    pub line: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Veiled {
    pub text: String,
    pub found: Vec<Found>,
}

/// The text with each secret under a mark.
pub fn veiled(text: &str, hides: Hides, seal: &Seal) -> Veiled {
    Veiler::new(hides, seal.clone()).part(text)
}

/// Each secret of a text by a name only this computer gives it: the same while it says the same in that very thing, and
/// nobody learns from it what it says.
pub fn prints(text: &str, hides: Hides, key: &VeilKey, about: &str) -> BTreeSet<String> {
    (secrets(text, hides).iter())
        .map(|one| key.print(about, one.as_bytes()))
        .collect()
}

/// How many secrets of a text another one does not say.
pub fn missing(text: &str, hides: Hides, from: &str) -> usize {
    let there: BTreeSet<String> = secrets(from, hides).into_iter().collect();
    let all = secrets(text, hides);
    all.iter().filter(|one| !there.contains(*one)).count()
}

/// The same of a text made from the other one: a format may write its quotes and its ends of line in another way.
pub fn missing_turned(text: &str, from: &str) -> usize {
    let there: BTreeSet<String> = (secrets(from, Hides::Known).iter())
        .map(|one| unspaced(one))
        .collect();
    let said =
        |one: &String| there.contains(&unspaced(one)) || there.contains(&unspaced(&unescaped(one)));
    let all = secrets(text, Hides::Known);
    all.iter().filter(|one| !said(one)).count()
}

fn unspaced(text: &str) -> String {
    text.split_whitespace().collect()
}

fn unescaped(text: &str) -> String {
    let mut plain = String::with_capacity(text.len());
    let mut all = text.chars();
    while let Some(one) = all.next() {
        let next = (one == '\\').then(|| all.next()).flatten();
        plain.push(match next {
            Some('n' | 'r' | 't') => '\n',
            Some(other) => other,
            None => one,
        });
    }
    plain
}

fn secrets(text: &str, hides: Hides) -> Vec<String> {
    let mut veiler = Veiler {
        said: Some(Vec::new()),
        ..Veiler::new(hides, Seal::new([0; 32], ""))
    };
    veiler.part(text);
    veiler.said.unwrap_or_default()
}

/// Each line that holds some of a secret, with what is shown in its place: how it is called where it begins, and only
/// dots where it goes on.
pub fn lines_veiled(text: &str) -> BTreeMap<String, String> {
    let mut veiler = Veiler::new(Hides::Known, Seal::new([0; 32], ""));
    let mut veils = BTreeMap::new();
    for line in text.split_inclusive('\n') {
        let before = veiler.holds.len();
        let found = veiler.part(line).found;
        let bare = line.strip_suffix('\n').unwrap_or(line);
        let bare = bare.strip_suffix('\r').unwrap_or(bare);
        if veiler.holds.len() > before && !bare.trim().is_empty() {
            let named = found.first().map_or("", |one| one.named.as_str());
            veils.insert(bare.to_owned(), format!("{named}{DOTS}"));
        }
    }
    veils
}

/// The same, asking between some lines and others whether whoever waits for it still does. None when nobody does.
pub fn veiled_while(text: &str, hides: Hides, seal: &Seal, stopped: Stopped<'_>) -> Option<Veiled> {
    Veiler::new(hides, seal.clone()).whole(text, stopped)
}

pub type Stopped<'a> = &'a dyn Fn() -> bool;

/// What reads as a secret in a file, named and by its line, with nothing hidden.
pub fn told(bytes: &[u8]) -> Vec<Found> {
    told_whole(bytes).found
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Told {
    pub found: Vec<Found>,
    /// Every line that holds some of one, those it only goes on in too.
    pub lines: Vec<usize>,
}

pub fn told_whole(bytes: &[u8]) -> Told {
    told_while(bytes, &|| false).unwrap_or_default()
}

/// The same, or none once nobody waits for it.
pub fn told_while(bytes: &[u8], stopped: Stopped<'_>) -> Option<Told> {
    let read = |text: &str| {
        let mut veiler = Veiler::new(Hides::Known, Seal::new([0; 32], ""));
        let found = veiler.whole(text, stopped)?.found;
        Some((found, veiler.holds))
    };
    let (mut found, mut lines) = read(&words(bytes))?;
    // An empty byte says that some letters take two, or only makes it look so: what any way of reading shows is told.
    if bytes.contains(&0) {
        let bare: Vec<u8> = bytes.iter().copied().filter(|one| *one != 0).collect();
        let mut more = vec![read(&letters(bytes))?];
        // Without them the names of a program run into each other and read as anything.
        if is_text(&bare) {
            more.push(read(&letters(&bare))?);
        }
        for (others, held) in more {
            for one in others {
                if !found.contains(&one) {
                    found.push(one);
                }
            }
            lines.extend(held);
        }
        found.sort_by_key(|one| one.line);
        lines.sort_unstable();
        lines.dedup();
    }
    // A key kept in binary has no words to read it by.
    if found.is_empty()
        && let Some(key) = crate::agent::a_key_in_binary(bytes)
    {
        found.push(Found {
            named: private_key::NAMED.into(),
            line: key.line,
        });
        lines.push(key.line);
    }
    Some(Told { found, lines })
}

fn is_text(bytes: &[u8]) -> bool {
    let odd = |one: &&u8| one.is_ascii_control() && !b"\t\n\r\x0c\x1b".contains(one);
    bytes.iter().filter(odd).count() * 20 <= bytes.len()
}

/// The words of a file, whether it takes one byte or two for a letter, without the mark some programs open it with.
pub fn words(bytes: &[u8]) -> Cow<'_, str> {
    let two = |bytes: &[u8], read: fn([u8; 2]) -> u16| {
        let all: Vec<u16> = bytes.as_chunks().0.iter().map(|two| read(*two)).collect();
        Cow::Owned(String::from_utf16_lossy(&all))
    };
    match bytes {
        [0xef, 0xbb, 0xbf, rest @ ..] => letters(rest),
        [0xff, 0xfe, rest @ ..] => two(rest, u16::from_le_bytes),
        [0xfe, 0xff, rest @ ..] => two(rest, u16::from_be_bytes),
        _ => {
            // Written in two with no mark: letters of ours leave every other byte empty.
            let near = &bytes[..bytes.len().min(512)];
            let empty = |odd: usize| {
                near.iter()
                    .skip(odd)
                    .step_by(2)
                    .filter(|one| **one == 0)
                    .count()
            };
            let (first, second) = (empty(0), empty(1));
            match near.len() / 4 {
                0 => letters(bytes),
                few if second > few && first < few => two(bytes, u16::from_le_bytes),
                few if first > few && second < few => two(bytes, u16::from_be_bytes),
                _ => letters(bytes),
            }
        }
    }
}

const OF_WINDOWS: [char; 32] = [
    '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž', '\u{8f}',
    '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9d}', 'ž', 'Ÿ',
];

// A byte that is no letter by itself is one of the old way of Windows, or the name it is in would not be read.
fn letters(bytes: &[u8]) -> Cow<'_, str> {
    if let Ok(text) = str::from_utf8(bytes) {
        return Cow::Borrowed(text);
    }
    let old = |one: &u8| match one {
        0x80..=0x9f => OF_WINDOWS[usize::from(one - 0x80)],
        _ => char::from(*one),
    };
    let mut text = String::with_capacity(bytes.len());
    for piece in bytes.utf8_chunks() {
        text.push_str(piece.valid());
        text.extend(piece.invalid().iter().map(old));
    }
    Cow::Owned(text)
}

/// Hides the secrets of a text that arrives in parts. Each line is judged by itself and by what the ones before it left
/// open, so the parts read the same as the whole would.
pub struct Veiler {
    hides: Hides,
    seal: Seal,
    key: Option<private_key::Open>,
    left: Left,
    variable: Option<variables::Open>,
    joined: Option<pieces::Goes>,
    given: usize,
    line: usize,
    holds: Vec<usize>,
    /// What each one says, for whoever has to tell one from another.
    said: Option<Vec<String>>,
}

/// Where a text can be taken up later as if all before had been read: how many marks it gave, and in how many lines.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rest {
    given: usize,
    line: usize,
    /// Three quotes that nothing closed yet, by the one they repeat. They may stay so to the end of a file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    quotes: Option<char>,
    /// The rows of a table that came right before.
    #[serde(default, skip_serializing_if = "Rows::none")]
    rows: Rows,
}

impl Veiler {
    pub fn new(hides: Hides, seal: Seal) -> Self {
        let start = Rest {
            given: 0,
            line: 0,
            quotes: None,
            rows: Rows::default(),
        };
        Self::after(start, hides, seal)
    }

    pub fn after(rest: Rest, hides: Hides, seal: Seal) -> Self {
        Self {
            hides,
            seal,
            key: None,
            left: Left::after(rest.quotes.and_then(open::three), rest.rows),
            variable: None,
            joined: None,
            given: rest.given,
            line: rest.line,
            holds: Vec::new(),
            said: None,
        }
    }

    /// `None` while something of a secret is open that the next lines may go on with.
    pub fn rest(&self) -> Option<Rest> {
        let shut = self.key.is_none()
            && self.variable.is_none()
            && self.joined.is_none()
            && self.left.is_shut();
        shut.then_some(Rest {
            given: self.given,
            line: self.line,
            quotes: self.left.quotes.and_then(|with| with.chars().next()),
            rows: self.left.rows,
        })
    }

    fn whole(&mut self, text: &str, stopped: Stopped<'_>) -> Option<Veiled> {
        let mut all = Veiled {
            text: String::with_capacity(text.len()),
            found: Vec::new(),
        };
        let mut rest = text;
        while !rest.is_empty() {
            if stopped() {
                return None;
            }
            let most = rest.floor_char_boundary(AT_A_TIME);
            let ends = rest[most..].find('\n').map(|long| most + long + 1);
            let (lines, then) = rest.split_at(ends.unwrap_or(rest.len()));
            let said = self.part(lines);
            all.text.push_str(&said.text);
            all.found.extend(said.found);
            rest = then;
        }
        Some(all)
    }

    /// The next lines, whole ones: a secret cut in the middle of a line would not read as one.
    pub fn part(&mut self, lines: &str) -> Veiled {
        if !self.seal.hides {
            return Veiled {
                text: lines.to_owned(),
                found: Vec::new(),
            };
        }
        let mut said = Veiled {
            text: String::with_capacity(lines.len()),
            found: Vec::new(),
        };
        for line in lines.split_inclusive('\n').flat_map(returned) {
            self.line += 1;
            let body = line.trim_end_matches(['\n', '\r']);
            let hidden = self.hidden(body);
            if !hidden.is_empty() {
                self.holds.push(self.line);
            }
            let from = said.text.len();
            self.write(body, &hidden, &mut said);
            // A line that only went on with what another opened leaves nothing behind it.
            let gone = hidden.iter().any(|one| one.more) && said.text[from..].trim().is_empty();
            match gone {
                true => said.text.truncate(from),
                false => said.text.push_str(&line[body.len()..]),
            }
        }
        said
    }

    fn hidden(&mut self, body: &str) -> Vec<Hidden> {
        let mut bare = blanked(body, marks_in(body));
        let mut all = Vec::new();
        let quotes = self.left.quotes;
        let mut new = self.first_look(&bare);
        self.left.quotes = open::quotes_after(quotes, &bare);
        self.left.rows.past(&bare);
        let before = self.joined.take();
        self.joined = look_joined(&bare, before, &mut new);
        // With one thing hidden the rest may read another way, so it is looked at until nothing new shows.
        for _ in 0..MOST_LOOKS {
            new.retain(|one| !is_hidden(&bare[one.at.clone()]));
            if new.is_empty() {
                return joined(all);
            }
            bare = blanked(&bare, new.iter().map(|one| one.at.clone()));
            all.append(&mut new);
            private_key::find(&View::of(&bare), &mut None, &mut new);
            if self.hides == Hides::Every {
                variables::find(&bare, &mut None, &mut new);
            }
            look(&bare, &mut new, &mut Left::within(quotes));
            self.joined = look_joined(&bare, before, &mut new).or(self.joined);
        }
        // Past that nobody knows what is left of it, so it goes whole.
        let named = all.first().map_or("", |one| one.named.as_str());
        vec![Hidden::new(0..body.len(), named)]
    }

    fn first_look(&mut self, bare: &str) -> Vec<Hidden> {
        let mut found = Vec::new();
        let within = self.key.is_some();
        private_key::find(&View::of(bare), &mut self.key, &mut found);
        let of_the_key = within && !found.is_empty();
        open::goes_on(
            &View::plain(bare),
            0..bare.len(),
            &mut self.left,
            &mut found,
        );
        if self.hides == Hides::Every {
            if of_the_key {
                found.push(Hidden {
                    at: 0..bare.len(),
                    named: private_key::NAMED.into(),
                    more: true,
                });
                // The quote around the key closes in its last line.
                if self.variable.is_some() {
                    variables::find(bare, &mut self.variable, &mut Vec::new());
                }
            } else {
                variables::find(bare, &mut self.variable, &mut found);
            }
        }
        look(bare, &mut found, &mut self.left);
        found
    }

    fn write(&mut self, body: &str, hidden: &[Hidden], said: &mut Veiled) {
        let mut from = 0;
        for one in hidden {
            said.text.push_str(&body[from..one.at.start]);
            from = one.at.end;
            if let Some(all) = &mut self.said {
                match all.last_mut().filter(|_| one.more) {
                    Some(last) => last.push('\n'),
                    None => all.push(String::new()),
                }
                if let Some(last) = all.last_mut() {
                    last.push_str(&body[one.at.clone()]);
                }
            }
            if one.more {
                continue;
            }
            said.text.push_str(&self.seal.mark(self.given));
            self.given += 1;
            said.found.push(Found {
                named: one.named.clone(),
                line: self.line,
            });
        }
        said.text.push_str(&body[from..]);
    }
}

const MOST_LOOKS: usize = 6;
const AT_A_TIME: usize = 64 * 1024;

// Stands for what is hidden while the rest is looked at, a byte for each of its own.
const HIDDEN: char = '\u{1}';

fn blanked(text: &str, all: impl Iterator<Item = Range<usize>>) -> String {
    let mut bytes = text.as_bytes().to_vec();
    for at in all {
        bytes[at].fill(HIDDEN as u8);
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

fn is_hidden(text: &str) -> bool {
    text.chars().all(|one| one == HIDDEN || one.is_whitespace())
}

// As it is written and as it would be read: a secret can show in only one of them.
fn look(bare: &str, found: &mut Vec<Hidden>, left: &mut Left) {
    let read = View::of(bare);
    let written = View::plain(bare);
    let before = std::mem::take(&mut left.commands);
    // What a string with its own lines opens is told by reading it.
    match read.holds_lines() && read.is_an_object() {
        true => pairs::find(&written, found, &mut Left::within(left.quotes)),
        false => pairs::find(&written, found, left),
    }
    links::find(&written, found);
    left.commands = commands::find(&written, found, &before);
    if read.escapes() {
        pairs::find(&read, found, left);
        links::find(&read, found);
        left.also(commands::find(&read, found, &before));
    }
    // A colour in the middle of a word cuts it for a program, never for who reads it.
    if read.holds_unseen() {
        let joined = View::joined(bare);
        pairs::find(&joined, found, &mut Left::within(left.quotes));
        links::find(&joined, found);
        commands::find(&joined, found, &before);
    }
}

fn look_joined(
    bare: &str,
    before: Option<pieces::Goes>,
    found: &mut Vec<Hidden>,
) -> Option<pieces::Goes> {
    let read = View::of(bare);
    if read.escapes() {
        pieces::find(&read, None, found);
    }
    pieces::find(&View::plain(bare), before, found)
}

// The lines of an old computer end with only half of what others put.
fn returned(line: &str) -> impl Iterator<Item = &str> {
    let long = line.trim_end_matches(['\n', '\r']).len();
    let mut from = 0;
    std::iter::from_fn(move || {
        (from < line.len()).then(|| {
            let to = match line[from..long].find('\r') {
                Some(at) => from + at + 1,
                None => line.len(),
            };
            let one = &line[from..to];
            from = to;
            one
        })
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Hidden {
    at: Range<usize>,
    named: String,
    // It goes on with a secret that already has its mark.
    more: bool,
}

impl Hidden {
    fn new(at: Range<usize>, named: &str) -> Self {
        Self {
            at,
            named: named.to_owned(),
            more: false,
        }
    }
}

fn joined(mut all: Vec<Hidden>) -> Vec<Hidden> {
    all.sort_by_key(|one| (one.at.start, std::cmp::Reverse(one.at.end)));
    let mut out: Vec<Hidden> = Vec::with_capacity(all.len());
    for one in all {
        match out.last_mut() {
            Some(last) if one.at.start < last.at.end => {
                last.at.end = last.at.end.max(one.at.end);
                last.more &= one.more;
                if last.named.is_empty() {
                    last.named = one.named;
                }
            }
            _ => out.push(one),
        }
    }
    out
}

#[cfg(test)]
#[path = "veiled_test.rs"]
mod tests;
