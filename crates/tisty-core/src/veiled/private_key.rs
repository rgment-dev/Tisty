//! A private key, from the line that opens it to the last one that still reads as one.

use std::ops::Range;

use super::links::WRAPPED_KEYS;
use super::view::{NOTHING, View};
use super::{HIDDEN, Hidden};

pub(super) const NAMED: &str = "PRIVATE KEY";
const LONGEST: usize = 32 * 1024;
const ROW: usize = 32;
const SHORT_ROW: usize = 16;
const MOST_HEADERS: usize = 16;

/// A key that opened and has not closed yet.
#[derive(Debug, Clone, Default)]
pub(super) struct Open {
    marked: bool,
    begun: bool,
    // Right under a row of its own the last one may be short.
    beside: bool,
    headers: usize,
    // How far in its last row starts, behind whatever a log or a listing puts there.
    inset: usize,
    // It is written in base64 as a whole, so nothing but rows of its own is part of it.
    wrapped: bool,
}

pub(super) fn find(view: &View, open: &mut Option<Open>, found: &mut Vec<Hidden>) {
    let text = view.text.as_str();
    let mut spans: Vec<Hidden> = Vec::new();
    // Rows of one key inside one line go together, with the line breaks written out between them.
    let mut hide = |at: Range<usize>, more: bool, joins: bool| match spans.last_mut() {
        Some(last) if joins => last.at.end = at.end,
        _ => spans.push(Hidden {
            at,
            named: NAMED.into(),
            more,
        }),
    };
    let mut here = false;
    let heads = heads(text);
    let mut heads = heads.iter().peekable();
    for line in text.split('\n') {
        let start = line.as_ptr() as usize - text.as_ptr() as usize;
        let said = written_out(line);
        let (from, ends) = (start + said.start, start + said.end);
        let mut at = from;
        while at < ends {
            let rest = &text[at..ends];
            while heads.next_if(|one| one.start < at).is_some() {}
            let head = heads.peek().filter(|one| one.end <= ends);
            let Some(key) = open.as_mut() else {
                let Some(head) = head.map(|one| one.start - at..one.end - at) else {
                    break;
                };
                heads.next();
                let until = heads.peek().map_or(ends, |one| one.start.min(ends));
                let after = &text[at + head.end..until];
                let quiet = head.is_empty();
                let wrapped = is_wrapped(&rest[head.clone()]);
                let more = match quiet {
                    true => after.trim().is_empty(),
                    false => {
                        is_blank(after) || row(after, false).is_some() || shut(after).is_some()
                    }
                };
                if more {
                    if !quiet {
                        hide(at + head.start..at + head.end, false, false);
                    }
                    here = !quiet;
                    *open = Some(Open {
                        marked: !quiet,
                        // Its rows start right there, with nothing written above them.
                        headers: if quiet || wrapped { MOST_HEADERS } else { 0 },
                        // Under a name what starts in that column is the value of another.
                        inset: match text[from..at + head.start].trim_end() {
                            said if wrapped && !said.ends_with([':', '=']) => {
                                at + head.start - from
                            }
                            _ => 0,
                        },
                        wrapped,
                        ..Open::default()
                    });
                }
                at += head.end;
                continue;
            };
            let next = head.map_or(rest.len(), |head| head.start - at);
            let told = match shut(&rest[..next]) {
                Some(shut) => Some((shut, true)),
                None => row(&rest[..next], key.beside && next == rest.len())
                    .filter(|row| {
                        let inset = at == from && row.start == key.inset;
                        !key.wrapped || inset || row.start <= skipped(rest)
                    })
                    .or_else(|| {
                        let whole = at == from && next == rest.len();
                        whole.then(|| last_row(rest, key.inset))?
                    })
                    .map(|row| (row.clone(), !is_blank(&rest[row.end..next])))
                    .or_else(|| {
                        let head = !key.begun && key.headers < MOST_HEADERS;
                        (head && next == rest.len() && is_a_header(rest)).then(|| {
                            key.headers += 1;
                            (0..rest.len(), false)
                        })
                    }),
            };
            let Some((said, last)) = told else {
                if is_blank(&rest[..next]) && next == rest.len() {
                    // What closes the string closes the key that was in it.
                    key.beside &= at > from;
                    break;
                }
                *open = None;
                continue;
            };
            hide(at + said.start..at + said.end, key.marked, here);
            here = true;
            key.marked = true;
            key.begun |= !is_a_header(rest);
            key.beside = true;
            if at == from {
                key.inset = said.start;
            }
            if last {
                *open = None;
                here = false;
            }
            at += said.end;
        }
    }
    found.extend(spans.into_iter().map(|one| Hidden {
        at: view.span(one.at.clone()),
        ..one
    }));
}

const WRITES_OUT: [&str; 4] = ["echo ", "printf ", "print ", "Write-Output "];
const WRITES_WHAT_COMES: [&str; 4] = ["tee ", "out-file", "add-content", "set-content"];
const BEFORE_WHAT_IT_WRITES: [&str; 5] = ["-n ", "-e ", "-E ", "'%s\\n' ", "\"%s\\n\" "];

/// echo 'a row' >> file: only what goes to the file is of the key.
fn written_out(line: &str) -> Range<usize> {
    let whole = 0..line.len();
    let bare = line.trim_start_matches([' ', '\t', '(', '@']);
    let shell = WRITES_OUT.iter().find_map(|one| bare.strip_prefix(one));
    let mut said = shell.unwrap_or(bare);
    while let Some(rest) = BEFORE_WHAT_IT_WRITES
        .iter()
        .filter(|_| shell.is_some())
        .find_map(|one| said.trim_start().strip_prefix(one))
    {
        said = rest;
    }
    // The line break it writes after each row cuts this very line in two.
    if shell.is_some() && matches!(said, "'%s" | "\"%s") {
        return line.len()..line.len();
    }
    said = said.trim_start();
    // And leaves the quote it closes before the row of the next one.
    said = ["' ", "\" "]
        .iter()
        .find_map(|one| said.strip_prefix(one))
        .filter(|one| one.starts_with(['"', '\'']))
        .unwrap_or(said);
    let from = line.len() - said.len();
    let quote = said.chars().next().filter(|one| matches!(one, '"' | '\''));
    let long = match quote {
        Some(quote) => said[1..].find(quote).map(|long| long + 2),
        None => said.find(['>', '|']).filter(|_| shell.is_some()),
    };
    match long.filter(|long| goes_to_a_file(&said[*long..], shell.is_some())) {
        Some(long) => from..from + long,
        None if shell.is_some() => from..line.len(),
        None => whole,
    }
}

// Anything that may be a row of the key itself is no name of a file.
fn goes_to_a_file(rest: &str, in_a_shell: bool) -> bool {
    let bare = rest.trim_start();
    if bare.len() == rest.len() && !in_a_shell {
        return false;
    }
    if let Some(next) = bare.strip_prefix('|') {
        let next = next.trim_start().to_ascii_lowercase();
        return WRITES_WHAT_COMES.iter().any(|one| next.starts_with(one))
            && !next.contains([';', '&', '|'])
            && !next.contains("----")
            && !holds_a_row(&next);
    }
    let file = bare.trim_start_matches('>');
    let of_the_key = holds_a_row(file);
    let file = file.trim_matches([' ', ')', '"', '\'']);
    file.len() < bare.len()
        && bare.starts_with('>')
        && !file.is_empty()
        && !file.contains(char::is_whitespace)
        && !file.contains("--")
        && !of_the_key
}

fn holds_a_row(text: &str) -> bool {
    text.split(|one: char| !one.is_ascii() || !of_a_key(one as u8))
        .filter(|one| one.len() >= ROW)
        .any(|one| {
            let at = one.as_ptr() as usize - text.as_ptr() as usize;
            let is_a_path = one.starts_with('/') || text[..at].ends_with('$');
            !is_a_path || one.split('/').any(|name| name.len() >= ROW)
        })
}

fn dashes_before(text: &str, at: usize) -> usize {
    let before = text[..at].strip_suffix(' ').unwrap_or(&text[..at]);
    before.len() - before.trim_end_matches('-').len()
}

fn line_of_dashes(text: &str, word: &str, at: usize) -> Option<Range<usize>> {
    let many = dashes_before(text, at);
    if many < 4 {
        return None;
    }
    let spaced = usize::from(text[..at].ends_with(' '));
    let from = at - spaced - many;
    let after = &text[at + word.len()..];
    let said = after
        .bytes()
        .take(64)
        .take_while(|one| one.is_ascii_uppercase() || one.is_ascii_digit() || *one == b' ')
        .count();
    let tail = &after[said..];
    let shut = tail.len() - tail.trim_start_matches('-').len();
    Some(from..at + word.len() + said + shut)
}

// Where each key opens. One that says how many rows come next opens with nothing of its own to hide.
fn heads(text: &str) -> Vec<Range<usize>> {
    const ROWS: &str = "Private-Lines:";
    let pem = text.match_indices("BEGIN").filter_map(|(at, word)| {
        line_of_dashes(text, word, at).filter(|one| text[one.clone()].contains(NAMED))
    });
    let putty = text.match_indices(ROWS).map(|(at, word)| {
        let from = at + word.len();
        let many = text[from..]
            .bytes()
            .take(16)
            .take_while(|one| *one == b' ' || one.is_ascii_digit())
            .count();
        from + many..from + many
    });
    let wrapped = WRAPPED_KEYS.iter().flat_map(|one| {
        text.match_indices(one)
            .filter(|(at, _)| !text[..*at].ends_with(|one: char| one.is_ascii_alphanumeric()))
            .map(|(at, word)| at..at + word.len())
    });
    let mut all: Vec<_> = pem.chain(putty).chain(wrapped).collect();
    all.sort_by_key(|one| one.start);
    // The dashes between two that touch belong to the first.
    let mut last = 0;
    for one in &mut all {
        one.start = one.start.max(last);
        one.end = one.end.max(one.start);
        last = one.end;
    }
    all
}

fn is_wrapped(head: &str) -> bool {
    WRAPPED_KEYS.contains(&head)
}

// A short one, known by starting where the one before it did.
fn last_row(text: &str, inset: usize) -> Option<Range<usize>> {
    let said = text.get(inset..).filter(|_| inset > 0)?;
    let long = run(said);
    let stands = text[..inset].ends_with(|one: char| !one.is_ascii() || !of_a_key(one as u8));
    (long > 0 && stands && is_blank(&said[long..])).then_some(inset..inset + long)
}

// From where the key goes on to the end of the line that closes it.
fn shut(text: &str) -> Option<Range<usize>> {
    let near = &text[..text.floor_char_boundary(LONGEST)];
    let end = near
        .match_indices("END")
        .find_map(|(at, word)| line_of_dashes(text, word, at))?;
    let from = row(&text[..end.start], true)
        .map_or(end.start, |row| row.start)
        .min(skipped(text).min(end.start));
    // Another name with its value in between: it is not one key but two mentions of one.
    let apart = text[from..end.start].contains("\":") || text[from..end.start].contains("\", ");
    (!apart).then_some(from..end.end)
}

fn of_a_key(one: u8) -> bool {
    one.is_ascii_alphanumeric() || matches!(one, b'+' | b'/')
}

fn around(one: char) -> bool {
    one.is_whitespace()
        || one == NOTHING
        || matches!(
            one,
            '>' | '|' | '"' | '\'' | '`' | ',' | ';' | '\\' | '-' | '*' | '·' | '→' | '•' | '+'
        )
        || matches!(one, '(' | ')' | '[' | ']' | '#' | '│' | '┃')
}

fn undecorated(text: &str) -> &str {
    let mut text = text;
    loop {
        let next = text.trim_start_matches(around);
        let next = ["<br>", "<br/>", "<br />", "< "]
            .iter()
            .find_map(|one| next.strip_prefix(one))
            .unwrap_or(next);
        if next.len() == text.len() {
            return text;
        }
        text = next;
    }
}

fn is_blank(text: &str) -> bool {
    undecorated(text).trim_start_matches(HIDDEN).is_empty()
}

// Past what a quote, a table, a listing or a line of code puts before a row, its number among it.
fn skipped(text: &str) -> usize {
    let bare = undecorated(text);
    let digits = bare.bytes().take_while(u8::is_ascii_digit).count();
    let numbered = (1..=5).contains(&digits)
        && bare[digits..]
            .chars()
            .next()
            .is_some_and(|one| one == ':' || (around(one) && one != '+'));
    let bare = match numbered {
        true => undecorated(bare[digits..].trim_start_matches(':')),
        false => bare,
    };
    text.len() - bare.len()
}

fn run(text: &str) -> usize {
    let of = |also: &'static [u8]| {
        text.bytes()
            .take_while(|one| of_a_key(*one) || also.contains(one))
            .count()
    };
    let long = of(b"");
    // The sign that fills the last row stands in the middle of other things: NAME=1.
    let filled = text[long..].bytes().take(2).take_while(|one| *one == b'=');
    match long {
        0 => 0,
        ROW.. => of(b"="),
        _ => long + filled.count(),
    }
}

fn row(text: &str, beside: bool) -> Option<Range<usize>> {
    let mut from = skipped(text);
    let mut long = run(&text[from..]);
    let alone = is_blank(&text[from + long..]);
    let first = long >= ROW || (alone && (long >= SHORT_ROW || (beside && long > 0)));
    if !first {
        // Behind a date, a file name or whatever a log writes first.
        let at = text
            .split(|one: char| !one.is_ascii() || !of_a_key(one as u8))
            .find(|one| one.len() >= 48 && one.bytes().any(|one| one.is_ascii_digit()))?;
        from = at.as_ptr() as usize - text.as_ptr() as usize;
        long = at.len();
    }
    let mut end = from + long;
    loop {
        let gap = text[end..].len() - undecorated(&text[end..]).len();
        let next = run(&text[end + gap..]);
        let goes_on =
            gap > 0 && (next >= SHORT_ROW || (next > 0 && text[..end + gap + next].ends_with('=')));
        if !goes_on {
            return Some(from..end);
        }
        end += gap + next;
    }
}

fn is_a_header(text: &str) -> bool {
    if text.contains('\\') || text.matches('"').count() % 2 == 1 {
        return false;
    }
    let bare = &text[skipped(text)..];
    let Some((name, _)) = bare
        .get(..bare.floor_char_boundary(48))
        .and_then(|one| one.split_once(':'))
    else {
        return false;
    };
    name.starts_with(|one: char| one.is_ascii_uppercase() || one == 'x')
        && name
            .bytes()
            .all(|one| one.is_ascii_alphanumeric() || one == b'-')
}
