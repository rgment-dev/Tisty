//! What a line leaves for the next ones to finish.

use std::ops::Range;

use super::pairs::{beside_a_name, is_quote};
use super::value::{self, Name, Written};
use super::view::View;
use super::{HIDDEN, Hidden, names};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Open {
    /// Three quotes that have not closed.
    Quotes {
        with: &'static str,
        named: String,
        marked: bool,
    },
    /// The lines under a name that are further in than it.
    Block {
        indent: usize,
        named: String,
        marked: bool,
    },
    /// A name alone, whose value one of the next lines says.
    Name { named: String, left: usize },
    /// A name with nothing after it: what is under it is its value, or a list of them.
    Under {
        indent: usize,
        named: String,
        listed: bool,
    },
    /// A table with a column of them.
    Column {
        with: char,
        nth: usize,
        many: usize,
        named: String,
    },
}

const LONGEST_ROW: usize = 4_000;
const FARTHEST_VALUE: usize = 4;

// The things of a list that one line has, and whether the list goes on in the next one.
fn of_a_list(line: &str) -> (Vec<&str>, bool) {
    let mut all = Vec::new();
    let mut rest = line;
    loop {
        rest = rest.trim_start_matches([',', ' ', '\t']);
        let Some(first) = rest.chars().next() else {
            return (all, true);
        };
        if rest.starts_with('#') || rest.starts_with("//") {
            return (all, true);
        }
        if matches!(first, ']' | '}' | ')') {
            return (all, false);
        }
        if is_quote(first) {
            let inner = &rest[first.len_utf8()..];
            let mut escaped = false;
            let ends = inner.find(|one| {
                let shuts = one == first && !escaped;
                escaped = one == '\\' && !escaped;
                shuts
            });
            let Some(ends) = ends else {
                all.push(inner);
                return (all, true);
            };
            all.push(&inner[..ends]);
            rest = &inner[ends + first.len_utf8()..];
            // A name with its value: the list ended with nothing that said so.
            if rest.trim_start().starts_with([':', '=']) {
                all.pop();
                return (all, false);
            }
            continue;
        }
        let ends = rest.find([',', ']', ' ']).unwrap_or(rest.len());
        let word = &rest[..ends];
        if names_a_value(word) {
            return (all, false);
        }
        all.push(word);
        rest = &rest[ends..];
    }
}

// PORT=3000, port: 3000
fn names_a_value(word: &str) -> bool {
    word.split_once(['=', ':']).is_some_and(|(name, said)| {
        !said.starts_with('=')
            && !(said.is_empty() && word.ends_with('='))
            && !name.is_empty()
            && name
                .chars()
                .all(|one| one.is_alphanumeric() || matches!(one, '_' | '-' | '.'))
    })
}

impl Open {
    pub fn name(named: &str) -> Self {
        Self::Name {
            named: named.to_owned(),
            left: FARTHEST_VALUE,
        }
    }

    /// Whether it holds the lines whole, so nothing in them opens anything else.
    pub fn holds(&self) -> bool {
        matches!(self, Self::Quotes { .. } | Self::Block { .. })
    }
}

/// The part of this line that finishes what another left open.
pub(super) fn goes_on(
    view: &View,
    at: Range<usize>,
    open: &mut Option<Open>,
    found: &mut Vec<Hidden>,
) {
    let Some(mut left) = open.take() else {
        return;
    };
    let line = &view.text[at.clone()];
    let blank = line.trim().is_empty();
    let mut hide = |piece: &str, named: &str, more: bool| -> bool {
        let said = piece.trim();
        if said.is_empty() {
            return false;
        }
        let from = said.as_ptr() as usize - view.text.as_ptr() as usize;
        found.push(Hidden {
            at: view.span(from..from + said.len()),
            named: named.to_owned(),
            more,
        });
        true
    };
    let goes_on = match &mut left {
        Open::Quotes {
            with,
            named,
            marked,
        } => {
            let shut = line.find(*with);
            *marked |= hide(&line[..shut.unwrap_or(line.len())], named, *marked);
            shut.is_none()
        }
        Open::Block {
            indent,
            named,
            marked,
        } => {
            let inside = blank || indent_of(line) > *indent;
            if inside {
                *marked |= hide(undecorated(line), named, *marked);
            }
            inside
        }
        Open::Name { named, left } => {
            *left -= 1;
            match value_beside(line) {
                Some(said) => {
                    let of = names::of(named, "").unwrap_or(Name::Perhaps);
                    if value::is_secret(said, of, Written::Quoted) && !said.contains(HIDDEN) {
                        hide(said, named, false);
                    }
                    false
                }
                None => *left > 0 && !line.trim_start().starts_with("- "),
            }
        }
        Open::Under {
            indent,
            named,
            listed,
        } => {
            let item = undecorated(line).trim();
            let of = names::of(named, "").unwrap_or(Name::Perhaps);
            if *listed {
                let (all, more) = of_a_list(item);
                for one in all {
                    if value::is_secret(one, of, Written::Quoted) {
                        hide(one, named, false);
                    }
                }
                more
            } else {
                let one_of_them = item.starts_with("- ");
                let item = item
                    .trim_start_matches("- ")
                    .trim_matches(|one| is_quote(one) || one == ',');
                let deep = indent_of(line) > *indent || one_of_them;
                let said = value::mixes(item);
                let alone = deep || (said.digit && (said.upper || said.lower));
                if !blank && alone && !said.space && value::is_secret(item, of, Written::Quoted) {
                    hide(item, named, false);
                }
                blank || (deep && one_of_them)
            }
        }
        Open::Column {
            with,
            nth,
            many,
            named,
        } => {
            let cells = cells(line, *with);
            let same = cells.len() == *many;
            if same {
                let cell = cells[*nth].trim().trim_matches(is_quote);
                let said = value::mixes(cell);
                if (!said.space || said.digit)
                    && value::is_secret(cell, Name::Password, Written::Setting)
                {
                    hide(cell, named, false);
                }
            }
            same
        }
    };
    if goes_on {
        *open = Some(left);
    }
}

fn value_beside(line: &str) -> Option<&str> {
    let from = beside_a_name(line)?;
    let quote = line[from..].chars().next().filter(|one| is_quote(*one));
    let rest = &line[from + usize::from(quote.is_some())..];
    let to = match quote {
        Some(quote) => rest.rfind(quote),
        None => rest.find(['<', '#']),
    };
    Some(rest[..to.unwrap_or(rest.len())].trim())
}

// url,username,password or | user | password |
pub(super) fn a_table(line: &str, name: &str) -> Option<Open> {
    if line.len() > LONGEST_ROW {
        return None;
    }
    let with = [',', ';', '\t', '|']
        .into_iter()
        .find(|one| line.contains(*one))?;
    let cells = cells(line, with);
    let outer = |nth: usize| with == '|' && (nth == 0 || nth + 1 == cells.len());
    let named = |(nth, one): (usize, &&str)| {
        let one = one.trim().trim_matches(is_quote);
        (outer(nth) && one.is_empty())
            || ((1..=40).contains(&one.len())
                && one.split_whitespace().count() <= 3
                && one
                    .chars()
                    .all(|one| one.is_alphabetic() || matches!(one, '_' | ' ' | '-')))
    };
    if cells.len() < 2 || !cells.iter().enumerate().all(named) {
        return None;
    }
    let nth = cells.iter().position(|one| one.contains(name))?;
    Some(Open::Column {
        with,
        nth,
        many: cells.len(),
        named: name.to_owned(),
    })
}

fn cells(line: &str, with: char) -> Vec<&str> {
    let mut all = Vec::new();
    let (mut from, mut within) = (0, false);
    for (at, one) in line.char_indices() {
        match one {
            '"' if with != '|' => within = !within,
            one if one == with && !within => {
                all.push(&line[from..at]);
                from = at + one.len_utf8();
            }
            _ => {}
        }
    }
    all.push(&line[from..]);
    all
}

/// Past the number a listing puts before a line, or the sign a comparison does.
pub(super) fn undecorated(line: &str) -> &str {
    let bare = line.trim_start_matches(' ');
    let digits = bare.bytes().take_while(u8::is_ascii_digit).count();
    let line = match digits {
        1..=7 => ["\t", "→", " | ", "|"]
            .iter()
            .find_map(|one| bare[digits..].strip_prefix(one))
            .unwrap_or(line),
        _ => line,
    };
    match line.as_bytes() {
        [b'+', ..] => &line[1..],
        [b'-', next, ..] if *next != b' ' && *next != b'-' => &line[1..],
        _ => line,
    }
}

// A name in a list is as far in as what goes with it.
pub(super) fn indent_of(line: &str) -> usize {
    let line = undecorated(line);
    let blank = |line: &str| {
        line.bytes()
            .take_while(|one| matches!(one, b' ' | b'\t'))
            .count()
    };
    let mut indent = blank(line);
    while line[indent..].starts_with("- ") {
        indent += 2 + blank(&line[indent + 2..]);
    }
    indent
}
