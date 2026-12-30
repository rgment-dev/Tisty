//! A secret that no name stands beside: the flag of a command, what a header carries, a file with its own order.

use std::ops::Range;

use super::Hidden;
use super::pairs::is_quote;
use super::value;
use super::view::{NOTHING, View};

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

/// A command that goes on in the next line, and whether what it last said is still to come.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Going {
    nth: usize,
    due: bool,
}

pub(super) fn find(view: &View, found: &mut Vec<Hidden>, before: &[Going]) -> Vec<Going> {
    let text = view.text.as_str();
    let mut hide = |at: Range<usize>, named: &str| found.push(Hidden::new(view.span(at), named));
    let mut going: Vec<Going> = Vec::new();
    let goes_on = goes_on(text);
    let mut leave = |nth: usize, due: bool| {
        let one = Going { nth, due };
        if goes_on && !going.contains(&one) {
            going.push(one);
        }
    };
    for one in before {
        let (command, flag) = &COMMANDS[one.nth];
        let (said, due) = after_a_flag(view, 0, flag, one.due);
        if let Some(at) = said {
            hide(at, command);
        }
        leave(one.nth, due);
    }
    for (nth, (command, flag)) in COMMANDS.iter().enumerate() {
        let mut done = 0;
        for (at, _) in text.match_indices(command) {
            if at >= done {
                done = at + command.len();
                let (said, due) = after_a_flag(view, done, flag, false);
                if let Some(at) = said {
                    done = at.end;
                    hide(at, command);
                }
                leave(nth, due);
            }
        }
    }
    basic(text, &mut hide);
    cookies(text, &mut hide);
    password_file(text, &mut hide);
    going
}

// With the sign each shell has for it.
fn goes_on(text: &str) -> bool {
    let text = text.trim_end();
    text.ends_with('\\') || text.ends_with(" `") || text.ends_with(" ^")
}

fn is_a_sign(word: &str) -> bool {
    matches!(word, "\\" | "`" | "^" | "")
}

// The next word as a shell reads it: what is between quotes is not cut, wherever in the word they open.
fn word(view: &View, from: usize, to: usize) -> Option<Range<usize>> {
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
        if one.is_whitespace() || one == NOTHING {
            match starts {
                Some(start) => return Some(start..at),
                None => continue,
            }
        }
        let start = *starts.get_or_insert(at);
        // The one of don't opens nothing, but that of -p'one' does.
        let inside = text[start..at].ends_with(char::is_alphanumeric);
        let opens = !was && (!inside || text[start..].starts_with('-'));
        if is_quote(one) && opens && text[at + 1..].contains(one) {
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

// What the flag gives, and whether it is only in the next line.
fn after_a_flag(view: &View, from: usize, flag: &Flag, due: bool) -> (Option<Range<usize>>, bool) {
    let ends = view.string_ends(from, u32::MAX).unwrap_or(view.text.len());
    let ends = ends.min(view.text.floor_char_boundary(from + FARTHEST));
    let text = &view.text[..ends];
    let mut at = from;
    let mut next = || {
        let word = word(view, at, ends)?;
        at = word.end;
        Some(unquoted(text, word))
    };
    // One that stops at the sign goes on in the next line.
    let given = |at: Option<Range<usize>>| match at.filter(|at| !is_a_sign(&text[at.clone()])) {
        Some(at) => {
            let cut = text[at.clone()].ends_with('\\') && text[at.end..].trim().is_empty();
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
