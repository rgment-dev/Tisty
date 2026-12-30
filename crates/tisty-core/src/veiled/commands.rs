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

pub(super) fn find(view: &View, found: &mut Vec<Hidden>) {
    let text = view.text.as_str();
    let mut hide = |at: Range<usize>, named: &str| found.push(Hidden::new(view.span(at), named));
    for (command, flag) in COMMANDS {
        let mut done = 0;
        for (at, _) in text.match_indices(command) {
            if at >= done {
                done = at + command.len();
                if let Some(at) = after_a_flag(view, done, flag) {
                    done = at.end;
                    hide(at, command);
                }
            }
        }
    }
    basic(text, &mut hide);
    cookies(text, &mut hide);
    password_file(text, &mut hide);
}

fn words(text: &str, from: usize) -> impl Iterator<Item = Range<usize>> {
    let near = &text[from..text.floor_char_boundary(from + FARTHEST)];
    let near = &near[..near.find(['\n', '|', NOTHING]).unwrap_or(near.len())];
    let mut at = 0;
    std::iter::from_fn(move || {
        let rest = &near[at..];
        let skip = rest.len() - rest.trim_start().len();
        let start = at + skip;
        let first = near[start..].chars().next()?;
        let long = match is_quote(first) {
            true => near[start + 1..].find(first).map(|long| long + 2),
            false => near[start..].find(char::is_whitespace),
        };
        at = start + long.unwrap_or(near.len() - start);
        let inner = usize::from(is_quote(first));
        let shut = usize::from(inner == 1 && long.is_some());
        Some(from + start + inner..(from + at - shut).max(from + start + inner))
    })
}

fn after_a_flag(view: &View, from: usize, flag: &Flag) -> Option<Range<usize>> {
    let text = view.text.as_str();
    let ends = view.string_ends(from, u32::MAX).unwrap_or(text.len());
    let text = &text[..ends];
    let mut all = words(text, from);
    while let Some(at) = all.next() {
        let word = &text[at.clone()];
        match flag {
            Flag::Next("") => return value::was_chosen(word).then_some(at),
            Flag::Next(flag) if word == *flag => {
                return all.next().filter(|at| value::was_chosen(&text[at.clone()]));
            }
            Flag::Stuck(flag) => {
                if let Some(said) = word
                    .strip_prefix(flag)
                    .filter(|said| value::was_chosen(said))
                {
                    return Some(at.end - said.len()..at.end);
                }
            }
            Flag::Somebody => {
                let short = word.starts_with('-') && !word.starts_with("--") && word.ends_with('u');
                let stuck = word
                    .strip_prefix("--user=")
                    .or_else(|| word.strip_prefix("-u"))
                    .filter(|said| said.contains(':'));
                let at = match stuck {
                    Some(said) => at.end - said.len()..at.end,
                    None if short || matches!(word, "--user" | "--proxy-user") => all.next()?,
                    None => continue,
                };
                let who = &text[at.clone()];
                let (name, said) = who.trim_start_matches(is_quote).split_once(':')?;
                let said = said.trim_end_matches(is_quote);
                let from = said.as_ptr() as usize - text.as_ptr() as usize;
                return (!name.is_empty() && value::opens_a_link(said))
                    .then_some(from..from + said.len());
            }
            Flag::Next(_) => {}
        }
    }
    None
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
