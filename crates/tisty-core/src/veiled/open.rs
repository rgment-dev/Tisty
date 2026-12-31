//! What a line leaves for the next ones to finish.

use std::ops::Range;

use super::commands::Going;
use super::pairs::{beside_a_name, is_quote};
use super::table::{Rows, Table};
use super::value::{self, Name, Written};
use super::view::View;
use super::{HIDDEN, Hidden, names};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Open {
    /// Quotes that have not closed, and how many lines more they may take.
    Quotes {
        with: &'static str,
        named: String,
        marked: bool,
        left: usize,
    },
    /// The lines under a name that are further in than it.
    Block {
        indent: usize,
        named: String,
        marked: bool,
    },
    /// A name alone, whose value one of the next lines says.
    Name { named: String, left: usize },
    /// The first word of the next line, which goes on with one hidden already when it is marked.
    Word { named: String, marked: bool },
    /// A name with nothing after it: what is under it is its value, or a list of them.
    Under {
        indent: usize,
        named: String,
        listed: bool,
        /// With nothing that says a value comes, only one that reads as drawn or chosen is taken for it.
        doubted: bool,
        /// A line stood in between, so what is no further in than the name may be about it.
        apart: bool,
    },
}

/// All that the lines so far left open.
#[derive(Debug, Clone, Default)]
pub(super) struct Left {
    pair: Option<Open>,
    // Each goes on under whatever its own cells open, and ends by itself.
    tables: Vec<Table>,
    pub commands: Vec<Going>,
    /// The three quotes something else opened, which the next ones close.
    pub quotes: Option<&'static str>,
    /// What came right before, which tells a row from the names of a table.
    pub rows: Rows,
}

impl Left {
    /// But for the quotes, which hold nothing of a secret.
    pub(super) fn is_shut(&self) -> bool {
        self.pair.is_none() && self.tables.is_empty() && self.commands.is_empty()
    }
}

pub(super) const THREE_QUOTES: [&str; 2] = ["\"\"\"", "'''"];

pub(super) fn three(one: char) -> Option<&'static str> {
    THREE_QUOTES.into_iter().find(|with| with.starts_with(one))
}

/// The three quotes still open past this text.
pub(super) fn quotes_after(before: Option<&'static str>, text: &str) -> Option<&'static str> {
    let (mut open, mut at) = (before, 0);
    while let Some(long) = text[at..].find(['"', '\'']) {
        at += long;
        let here = THREE_QUOTES
            .into_iter()
            .find(|with| text[at..].starts_with(with))
            .filter(|with| open.is_none_or(|open| open == *with));
        at += here.map_or(1, str::len);
        if here.is_some() {
            open = here.filter(|_| open.is_none());
        }
    }
    open
}

impl Left {
    /// With nothing left open but the quotes that a text is already inside of.
    pub fn within(quotes: Option<&'static str>) -> Self {
        Self {
            quotes,
            ..Self::default()
        }
    }

    pub fn after(quotes: Option<&'static str>, rows: Rows) -> Self {
        Self {
            rows,
            ..Self::within(quotes)
        }
    }

    pub fn is_open(&self) -> bool {
        self.pair.is_some() || !self.tables.is_empty()
    }

    /// Whether it holds the lines whole, so nothing in them opens anything else.
    pub fn holds(&self) -> bool {
        matches!(self.pair, Some(Open::Quotes { .. } | Open::Block { .. }))
    }

    pub fn leave(&mut self, open: Open) {
        // An item called password, in a list of them, does not end it.
        if self.pair.is_some() && matches!(open, Open::Under { doubted: true, .. }) {
            return;
        }
        self.pair = Some(open);
    }

    pub fn leave_a_table(&mut self, table: Table) {
        let same = |one: &&mut Table| one.with == table.with && one.many == table.many;
        // A row that reads as the names of one adds to them, since only the first may be told from the rest.
        if let Some(before) = self.tables.iter_mut().find(same) {
            before.nth.extend(table.nth);
            before.nth.sort_unstable();
            before.nth.dedup();
            before.doubted &= table.doubted;
            return;
        }
        if self.tables.len() == MOST_TABLES {
            self.tables.pop();
        }
        self.tables.push(table);
    }

    pub fn also(&mut self, commands: Vec<Going>) {
        for one in commands {
            one.join(&mut self.commands);
        }
    }
}

const FARTHEST_VALUE: usize = 4;
const MOST_TABLES: usize = 8;
// Quotes that open and never close hide this many lines, and no more.
pub(super) const MOST_QUOTED: usize = 16;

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

// PORT=3000, port: 3000, but not one:3000, which may be one of the list with its own name.
fn names_a_value(word: &str) -> bool {
    word.split_once(['=', ':']).is_some_and(|(name, said)| {
        let own = word[name.len()..].starts_with(':') && !said.is_empty();
        !own && !said.starts_with('=')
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

    /// A value whose quote does not close in its line.
    pub fn quote(with: char, named: &str, marked: bool) -> Self {
        Self::Quotes {
            with: match with {
                '"' => "\"",
                '\'' => "'",
                _ => "`",
            },
            named: named.to_owned(),
            marked,
            left: MOST_QUOTED,
        }
    }
}

/// The part of this line that finishes what another left open.
pub(super) fn goes_on(view: &View, at: Range<usize>, all: &mut Left, found: &mut Vec<Hidden>) {
    let line = &view.text[at.clone()];
    all.tables.retain_mut(|table| {
        table.row(line, |piece, named| {
            let from = piece.as_ptr() as usize - view.text.as_ptr() as usize;
            found.push(Hidden::new(view.span(from..from + piece.len()), named));
        })
    });
    let Some(mut left) = all.pair.take() else {
        return;
    };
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
            left,
        } => {
            // Hidden before: whoever hid it knew how far it went.
            let done = !blank && line.chars().all(|one| one == HIDDEN || one.is_whitespace());
            let shut = shuts(line, with);
            *marked |= hide(&line[..shut.unwrap_or(line.len())], named, *marked);
            *left -= 1;
            shut.is_none() && *left > 0 && !done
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
        Open::Word { named, marked } => {
            let said = line.trim_start();
            let quote = said.chars().next().filter(|one| is_quote(*one) && !*marked);
            let said = &said[quote.map_or(0, char::len_utf8)..];
            let ends = match quote {
                Some(quote) => said.find(quote),
                None => said.find(char::is_whitespace),
            };
            let word = &said[..ends.unwrap_or(said.len())];
            let of = names::of(named, "").unwrap_or(Name::Perhaps);
            if *marked || value::is_secret(word, of, Written::Quoted) {
                hide(word, named, *marked);
            }
            *marked && said[word.len()..].trim().is_empty() && view.goes_on_past(at.end)
        }
        Open::Under {
            indent,
            named,
            listed,
            doubted,
            apart,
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
                // A fence or a comment stands before it, not in its place.
                let ruled = item.len() >= 3
                    && ['-', '=']
                        .iter()
                        .any(|one| item.trim_matches(*one).is_empty());
                let stands_before =
                    ruled || ["```", "~~~", "# "].iter().any(|one| item.starts_with(one));
                let one_of_them = item.starts_with("- ");
                let item = item
                    .trim_start_matches("- ")
                    .trim_matches(|one| is_quote(one) || one == ',');
                let deep = indent_of(line) > *indent || one_of_them;
                // Alone in its line it stands where only the value can, whatever it looks like.
                let alone = !item.contains(char::is_whitespace);
                let phrase = deep && !one_of_them && !*doubted && !*apart && !item.contains(": ");
                // What it hides of an address is judged by itself.
                let linked = item.trim_start_matches('!').starts_with('[')
                    && item.contains("](")
                    && item.ends_with(')');
                let whole = (alone && !linked) || phrase;
                let mixes = value::mixes(item);
                let drawn = mixes.digit && (mixes.lower || mixes.upper);
                let written = if *doubted {
                    Written::Line
                } else {
                    Written::Quoted
                };
                let says = !blank
                    && !stands_before
                    && whole
                    && (drawn || !*doubted && (deep || !*apart))
                    && !(*doubted && value::names_something_else(item))
                    // Under a title of passwords, each may have the name of what it opens.
                    && !(*doubted && of != Name::Password && value::is_a_setting(item))
                    && (deep || !value::is_a_day(item))
                    && !(one_of_them && item.ends_with(':'))
                    && value::is_secret(item, of, written);
                if says {
                    hide(item, named, false);
                }
                *apart |= blank || says;
                blank || stands_before || deep
            }
        }
    };
    if goes_on {
        all.pair = Some(left);
    }
}

// Where the value ends: at its quote, or with the line when what is stuck to the quote may still be of it.
fn shuts(line: &str, with: &str) -> Option<usize> {
    if with.len() > 1 {
        return line.find(with);
    }
    let slashes = |at: usize| at - line[..at].trim_end_matches('\\').len();
    let at = line
        .match_indices(with)
        .map(|(at, _)| at)
        .find(|at| slashes(*at).is_multiple_of(2))?;
    let after = &line[at + with.len()..];
    let stuck = after.starts_with(|one: char| one.is_alphanumeric() || is_quote(one));
    Some(if stuck { line.len() } else { at })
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

/// Past the number a listing puts before a line, the sign a comparison does or those of a quote.
pub(super) fn undecorated(line: &str) -> &str {
    let mut line = line;
    while let Some(rest) = line.strip_prefix('>') {
        line = rest.strip_prefix(' ').unwrap_or(rest);
    }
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
