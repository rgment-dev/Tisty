//! A secret that no name stands beside: the flag of a command, what a header carries, a file with its own order.

use std::ops::Range;

use super::open::MOST_QUOTED;
use super::pairs::is_quote;
use super::value;
use super::view::{NOTHING, View};
use super::{HIDDEN, Hidden};

const FARTHEST: usize = 1024;

enum Flag {
    /// The next word is one: -p one.
    Next(&'static str),
    /// It is stuck to the flag: -pOne.
    Stuck(&'static str),
    /// The next word is somebody and their password: -u me:one.
    Somebody,
}

const COMMANDS: &[(&str, Flag)] = &[
    ("curl", Flag::Somebody),
    ("http", Flag::Somebody),
    ("mysql", Flag::Stuck("-p")),
    ("mariadb", Flag::Stuck("-p")),
    ("sshpass", Flag::Next("-p")),
    ("docker login", Flag::Next("-p")),
    ("podman login", Flag::Next("-p")),
    ("redis-cli", Flag::Next("-a")),
    ("sqlcmd", Flag::Next("-P")),
    ("SecureString", Flag::Next("")),
    ("IDENTIFIED BY", Flag::Next("")),
    ("identified by", Flag::Next("")),
];

// What a statement goes on with past the password it gives.
const AFTER_A_PASSWORD: &[&str] = &[
    "account",
    "container",
    "default",
    "password",
    "profile",
    "quota",
    "replace",
    "require",
    "temporary",
    "with",
];

// What only a sentence says: rows are identified by, or identified by their.
const BEFORE_IN_A_SENTENCE: &[&str] = &["is", "are", "was", "were", "be", "been", "being"];
const AFTER_IN_A_SENTENCE: &[&str] = &[
    "a", "an", "the", "its", "their", "his", "her", "my", "our", "your", "this", "that", "these",
    "those",
];

/// A command that goes on in the next line, and whether what it last said is still to come.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Going {
    nth: usize,
    due: bool,
    quoted: Option<Quoted>,
}

/// Quotes that a command left open, for so many lines more.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Quoted {
    with: char,
    // What they hold is the secret itself.
    hidden: bool,
    left: usize,
}

impl Going {
    /// The same one seen twice goes on once, as far as the one that goes farthest.
    pub fn join(self, all: &mut Vec<Self>) {
        let left = |one: &Self| one.quoted.map(|quoted| quoted.left);
        let bare = |one: &Self| {
            let quoted = one.quoted.map(|quoted| Quoted { left: 0, ..quoted });
            Self { quoted, ..*one }
        };
        match all.iter_mut().find(|one| bare(one) == bare(&self)) {
            Some(one) if left(one) < left(&self) => *one = self,
            Some(_) => {}
            None => all.push(self),
        }
    }
}

pub(super) fn find(view: &View, found: &mut Vec<Hidden>, before: &[Going]) -> Vec<Going> {
    let text = view.text.as_str();
    let carried = goes_on(text);
    let mut going: Vec<Going> = Vec::new();
    for one in before {
        let from = match one.quoted {
            Some(quoted) => match still_quoted(view, one, quoted, found) {
                Ok(from) => {
                    said_by(view, from, one.nth, false, found, &mut going, carried);
                    continue;
                }
                Err(next) => {
                    next.into_iter().for_each(|next| next.join(&mut going));
                    continue;
                }
            },
            None => 0,
        };
        said_by(view, from, one.nth, one.due, found, &mut going, carried);
    }
    for (nth, (command, _)) in COMMANDS.iter().enumerate() {
        let mut done = 0;
        for (at, _) in text.match_indices(command) {
            if at >= done {
                let from = at + command.len();
                done = said_by(view, from, nth, false, found, &mut going, carried);
            }
        }
    }
    let mut hide = |at: Range<usize>, named: &str| found.push(Hidden::new(view.span(at), named));
    basic(text, &mut hide);
    cookies(text, &mut hide);
    password_file(text, &mut hide);
    going
}

// Where the quotes a line before left open close in this one, or else what is left for the next.
fn still_quoted(
    view: &View,
    one: &Going,
    quoted: Quoted,
    found: &mut Vec<Hidden>,
) -> Result<usize, Option<Going>> {
    let text = view.text.as_str();
    let shuts = text
        .match_indices(quoted.with)
        .map(|(at, _)| at)
        .find(|at| quoted.with == '\'' || !text[..*at].ends_with('\\'));
    let said = text[..shuts.unwrap_or(text.len())].trim();
    let from = said.as_ptr() as usize - text.as_ptr() as usize;
    let at = from..from + said.len();
    let (command, flag) = &COMMANDS[one.nth];
    // The flag was the last thing before the quote, so what it holds is what the flag gives.
    let begins = one.due && !quoted.hidden && !said.is_empty();
    let given = match flag {
        _ if quoted.hidden => Some(at).filter(|at| !at.is_empty()),
        _ if !begins => None,
        Flag::Somebody => of_somebody(text, at),
        _ => value::was_chosen(said).then_some(at),
    };
    let hidden = quoted.hidden || given.is_some();
    found.extend(given.map(|at| Hidden {
        more: quoted.hidden,
        ..Hidden::new(view.span(at), command)
    }));
    shuts.map(|at| at + 1).ok_or_else(|| {
        let left = quoted.left.checked_sub(1)?;
        Some(Going {
            due: one.due && !begins,
            quoted: Some(Quoted {
                hidden,
                left,
                ..quoted
            }),
            ..*one
        })
    })
}

// Hides what a command gives from here on, and leaves what the next line has to finish. Where it was read up to.
fn said_by(
    view: &View,
    from: usize,
    nth: usize,
    due: bool,
    found: &mut Vec<Hidden>,
    going: &mut Vec<Going>,
    carried: bool,
) -> usize {
    let text = view.text.as_str();
    let (command, flag) = &COMMANDS[nth];
    let (mut at, mut due, mut last) = (from, due, None);
    loop {
        let (said, cut) = after_a_flag(view, at, flag, due);
        due = cut;
        let Some(said) = said else {
            break;
        };
        if *command == "identified by" && is_a_sentence(text, from, command, &said) {
            break;
        }
        found.push(Hidden::new(view.span(said.clone()), command));
        at = said.end;
        last = Some(said);
        // It may give another: one for the place, and one for what stands in between.
        if !matches!(flag, Flag::Somebody) || cut {
            break;
        }
        at += usize::from(text[at..].starts_with(is_quote));
    }
    let ends = reach(view, from);
    let quoted = left_open(&text[from..ends])
        // One with nothing after it is the sign that the command goes on.
        .filter(|(quote, _)| !is_only_a_sign(&text[from + quote..]))
        .filter(|_| text[ends..].trim_start().is_empty())
        .map(|(quote, with)| Quoted {
            with,
            // Hidden before: whoever hid it knew how far it went.
            hidden: last.is_some_and(|said| {
                let new = text[said.clone()]
                    .chars()
                    .any(|one| one != HIDDEN && one != ' ');
                new && from + quote < said.start && said.end >= ends
            }),
            left: MOST_QUOTED,
        });
    if quoted.is_some() || carried {
        Going { nth, due, quoted }.join(going);
    }
    at
}

// rows are identified by title and not by place: it has to read as a sentence, since a statement may begin lines before.
fn is_a_sentence(text: &str, from: usize, command: &str, said: &Range<usize>) -> bool {
    let after = text[said.end..].strip_prefix(' ').unwrap_or_default();
    let next: String = after
        .chars()
        .take_while(|one| one.is_alphabetic())
        .take(FARTHEST)
        .collect();
    if text[from..said.start].contains(is_quote)
        || !text[said.clone()].chars().all(char::is_lowercase)
        || next.is_empty()
        || AFTER_A_PASSWORD.contains(&next.to_lowercase().as_str())
    {
        return false;
    }
    let near = &text[text.floor_char_boundary(from.saturating_sub(FARTHEST))..from];
    let line = near.rsplit('\n').next().unwrap_or_default().to_lowercase();
    let before = line.strip_suffix(command).unwrap_or_default();
    let last = before.split_whitespace().next_back().unwrap_or_default();
    BEFORE_IN_A_SENTENCE.contains(&last) || AFTER_IN_A_SENTENCE.contains(&&text[said.clone()])
}

// How far a command may go: the string it is in, or as much as is looked at.
fn reach(view: &View, from: usize) -> usize {
    let text = view.text.as_str();
    let far = text.floor_char_boundary(from + FARTHEST);
    let mut ends = view.string_ends(from, u32::MAX).unwrap_or(text.len());
    // A quote of what the command is given does not close the string that holds the command.
    while ends < far && left_open(&text[from..ends]).is_some_and(|(_, with)| with == '\'') {
        let Some(level) = view.level(ends).checked_sub(1) else {
            break;
        };
        ends = view.string_ends(from, level).unwrap_or(text.len());
    }
    ends.min(far)
}

// The quote that nothing closes, as a shell reads them.
fn left_open(text: &str) -> Option<(usize, char)> {
    let (mut open, mut escaped, mut starts) = (None, false, None);
    for (at, one) in text.char_indices() {
        let was = escaped;
        escaped = one == '\\' && !was;
        match open {
            Some((_, with)) if with == one && (with == '\'' || !was) => open = None,
            Some(_) => {}
            None if one.is_whitespace() || one == NOTHING => starts = None,
            None => {
                let start = *starts.get_or_insert(at);
                if is_quote(one) && !was && opens(text, start, at) {
                    open = Some((at, one));
                }
            }
        }
    }
    open
}

// The one of don't opens nothing, but that of -p'one' does.
fn opens(text: &str, start: usize, at: usize) -> bool {
    !text[start..at].ends_with(char::is_alphanumeric) || text[start..].starts_with('-')
}

// With the sign each shell has for it.
fn goes_on(text: &str) -> bool {
    let text = text.trim_end();
    text.ends_with('\\') || text.ends_with(" `") || text.ends_with(" ^")
}

fn is_a_sign(word: &str) -> bool {
    matches!(word, "\\" | "`" | "^" | "")
}

fn is_only_a_sign(text: &str) -> bool {
    let bare = text.trim_start();
    let past = bare.strip_prefix(['\\', '`', '^']).unwrap_or(bare);
    past.trim_start().is_empty()
}

// The next word as a shell reads it: what is between quotes is not cut, wherever in the word they open.
fn word(view: &View, from: usize, to: usize, listed: bool) -> Option<Range<usize>> {
    let text = &view.text[..to];
    let (mut starts, mut quote, mut escaped, mut carried) = (None, None, false, false);
    for (long, one) in text[from..].char_indices() {
        let at = from + long;
        carried = one == '\n' && (carried || view.carries_on(at));
        let was = escaped;
        escaped = one == '\\' && !was;
        if quote.is_some() {
            if quote == Some(one) && !was {
                quote = None;
            }
            continue;
        }
        if one == '|' || (one == '\n' && !carried) {
            return starts.map(|start| start..at);
        }
        if one.is_whitespace() || one == NOTHING || (listed && one == ',') {
            match starts {
                Some(start) => return Some(start..at),
                None => continue,
            }
        }
        let start = *starts.get_or_insert(at);
        if is_quote(one) && !was && opens(text, start, at) && text[at + 1..].contains(one) {
            quote = Some(one);
        }
    }
    starts.map(|start| start..to)
}

// Without the quotes around it; with one that never closes, as far as the line goes.
fn unquoted(text: &str, at: Range<usize>) -> Range<usize> {
    let said = &text[at.clone()];
    let Some(quote) = said.chars().next().filter(|one| is_quote(*one)) else {
        return at;
    };
    let inner = at.start + 1;
    match text[inner..at.end].strip_suffix(quote) {
        Some(whole) => inner..inner + whole.len(),
        None if said[1..].contains(quote) => inner..at.end,
        None => {
            let left = &text[inner..];
            inner..inner + left.find('\n').unwrap_or(left.len())
        }
    }
}

// Each of its words has quotes of its own, so only those of a string around it end it.
fn list_ends(view: &View, from: usize) -> usize {
    let around = match view.text[from..].starts_with('"') {
        true => view.level(from).checked_sub(1),
        false => Some(u32::MAX),
    };
    let ends = around.and_then(|level| view.string_ends(from, level));
    let far = view.text.floor_char_boundary(from + FARTHEST);
    ends.unwrap_or(view.text.len()).min(far)
}

// What the flag gives, and whether it is only in the next line.
fn after_a_flag(view: &View, from: usize, flag: &Flag, due: bool) -> (Option<Range<usize>>, bool) {
    // ['curl', '-u', 'me:one']
    let listed = ["',", "\","]
        .iter()
        .any(|one| view.text[from..].starts_with(one));
    let ends = match listed {
        true => list_ends(view, from),
        false => reach(view, from),
    };
    let text = &view.text[..ends];
    let mut at = from + usize::from(listed);
    let mut next = || {
        let mut word = word(view, at, ends, listed)?;
        at = word.end;
        if listed {
            let bare = text[word.clone()].trim_end_matches([']', ')', '}', ';']);
            word.end = word.start + bare.len();
        }
        Some(unquoted(text, word))
    };
    // One that stops at the sign goes on in the next line.
    let given = |at: Option<Range<usize>>| match at.filter(|at| !is_a_sign(&text[at.clone()])) {
        Some(at) => {
            let cut = text[at.clone()].ends_with('\\') && text[at.end..].trim_start().is_empty();
            (value::was_chosen(&text[at.clone()]).then_some(at), cut)
        }
        None => (None, true),
    };
    if due || matches!(flag, Flag::Next("")) {
        let at = next();
        return match flag {
            Flag::Somebody => (at.and_then(|at| of_somebody(text, at)), false),
            _ => given(at),
        };
    }
    while let Some(at) = next() {
        let word = &text[at.clone()];
        match flag {
            Flag::Next(flag) if word == *flag => return given(next()),
            Flag::Stuck(flag) => {
                if let Some(said) = word.strip_prefix(flag).filter(|one| !one.is_empty()) {
                    let (said, cut) = given(Some(unquoted(text, at.end - said.len()..at.end)));
                    if said.is_some() || cut {
                        return (said, cut);
                    }
                }
            }
            Flag::Somebody => {
                let short = word.starts_with('-') && !word.starts_with("--") && word.ends_with('u');
                let stuck = word
                    .strip_prefix("--user=")
                    .or_else(|| word.strip_prefix("-u"))
                    .filter(|said| said.contains(':'));
                let at = match stuck {
                    Some(said) => Some(unquoted(text, at.end - said.len()..at.end)),
                    None if short || matches!(word, "--user" | "--proxy-user") => next(),
                    None => continue,
                };
                return match at.filter(|at| !is_a_sign(&text[at.clone()])) {
                    Some(at) => (of_somebody(text, at), false),
                    None => (None, true),
                };
            }
            Flag::Next(_) => {}
        }
    }
    (None, false)
}

// me:one, or me:'one'
fn of_somebody(text: &str, at: Range<usize>) -> Option<Range<usize>> {
    let (name, said) = text[at.clone()].split_once(':')?;
    let at = unquoted(text, at.end - said.len()..at.end);
    (!name.is_empty() && value::opens_a_link(&text[at.clone()])).then_some(at)
}

// Somebody and their password, as a header or a file of docker's writes them.
fn basic(text: &str, hide: &mut impl FnMut(Range<usize>, &str)) {
    for before in ["Basic ", "basic ", "auth\"", "_auth"] {
        for (at, _) in text.match_indices(before) {
            let from = at + before.len();
            let near = &text[from..text.floor_char_boundary(from + 8)];
            let from =
                from + near.len() - near.trim_start_matches([' ', ':', '=', '"', '\'']).len();
            let long = text.as_bytes()[from..]
                .iter()
                .take(FARTHEST)
                .take_while(|one| one.is_ascii_alphanumeric() || matches!(one, b'+' | b'/' | b'='))
                .count();
            if long >= 8 && holds_somebody(&text[from..from + long]) {
                hide(from..from + long, before.trim_matches(['"', ' ']));
            }
        }
    }
}

fn holds_somebody(said: &str) -> bool {
    let bits = |one: u8| {
        Some(u32::from(match one {
            b'A'..=b'Z' => one - b'A',
            b'a'..=b'z' => one - b'a' + 26,
            b'0'..=b'9' => one - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        }))
    };
    let mut bytes: Vec<u8> = Vec::new();
    for four in said.trim_end_matches('=').as_bytes().chunks(4) {
        let mut all = 0;
        for one in four {
            let Some(one) = bits(*one) else {
                return false;
            };
            all = all << 6 | one;
        }
        all <<= 6 * (4 - four.len());
        let whole = all.to_be_bytes();
        bytes.extend(&whole[1..four.len().max(1)]);
    }
    bytes.iter().all(|one| *one >= b' ' && *one != 127)
        && bytes.iter().skip(1).any(|one| *one == b':')
}

fn cookies(text: &str, hide: &mut impl FnMut(Range<usize>, &str)) {
    for before in ["Cookie: ", "cookie: "] {
        for (at, _) in text.match_indices(before) {
            let from = at + before.len();
            let near = &text[from..text.floor_char_boundary(from + 4 * FARTHEST)];
            let near = &near[..near.find(['\n', '"']).unwrap_or(near.len())];
            for one in near.split(';') {
                let Some((name, said)) = one.trim().split_once('=') else {
                    continue;
                };
                let mixes = value::mixes(said);
                if said.len() >= 16 && mixes.digit && (mixes.lower || mixes.upper) {
                    let at = said.as_ptr() as usize - text.as_ptr() as usize;
                    hide(at..at + said.len(), name);
                }
            }
        }
    }
}

// host:5432:shop:me:one, one to a line.
fn password_file(text: &str, hide: &mut impl FnMut(Range<usize>, &str)) {
    for line in text.split(['\n', '"']).map(str::trim) {
        if line.len() > FARTHEST {
            continue;
        }
        let mut parts = line.splitn(5, ':');
        let (Some(host), Some(port), Some(_), Some(who), Some(said)) = (
            parts.next(),
            parts.next(),
            parts.next(),
            parts.next(),
            parts.next(),
        ) else {
            continue;
        };
        let port = port == "*" || (port.len() >= 4 && port.bytes().all(|one| one.is_ascii_digit()));
        let plain = |one: &str| !one.is_empty() && !one.contains(char::is_whitespace);
        if port && plain(host) && plain(who) && plain(said) && value::was_chosen(said) {
            let at = said.as_ptr() as usize - text.as_ptr() as usize;
            hide(at..at + said.len(), "pgpass");
        }
    }
}
