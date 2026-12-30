//! A name that says secret and what is written beside it, in any of the ways a file, a command or a person writes one.

use std::ops::Range;

use super::open::{
    Left, MOST_QUOTED, Open, THREE_QUOTES, goes_on, indent_of, quotes_after, undecorated,
};
use super::table::{Rows, Table};
use super::value::{self, Name, Written};
use super::view::{NOTHING, View};
use super::{HIDDEN, Hidden, names};

const LONGEST_NAME: usize = 128;
const FARTHEST: usize = 64;
const LONGEST_USUAL: usize = 1024;
const WIDE: char = '：';
const ARROWS: [&str; 3] = ["-> ", "→ ", "⇒ "];

fn of_a_name(one: char) -> bool {
    one.is_alphanumeric() || matches!(one, '_' | '-' | '.') || names::is_lost(one)
}

pub(super) fn is_quote(one: char) -> bool {
    matches!(one, '"' | '\'' | '`')
}

fn is_blank(one: char) -> bool {
    (one.is_whitespace() && one != '\n') || one == NOTHING
}

/// Each line by itself, those a string writes out too, which end what they opened with it.
pub(super) fn find(view: &View, found: &mut Vec<Hidden>, left: &mut Left) {
    let whole = view.text.as_str();
    let mut own = Left::default();
    let within = view.holds_lines();
    let left = if within { &mut own } else { left };
    let (mut from, mut done, mut words) = (0, 0, 0);
    loop {
        let ends = whole[from..]
            .find('\n')
            .map_or(whole.len(), |long| from + long);
        if from > 0 && left.is_open() {
            let string = view.string_ends(from, view.depth(from - 1));
            let to = string.map_or(ends, |at| at.min(ends));
            goes_on(view, from..to, left, found);
        }
        // The first line of a string starts where the string does, not where the object does.
        let begins = match from {
            0 if within => view.string_opens(ends),
            _ => from,
        };
        let text = &whole[..ends];
        // Told line by line: with nothing in this one, the last word is where it was.
        let own = whole[from..ends].trim_end().len();
        if own > 0 {
            words = from + own;
        }
        let line = Line {
            view,
            text,
            begins,
            words,
            indent: indent_of(&text[begins.min(ends)..]),
            quotes: left.quotes,
        };
        done = line.names(done.max(from), found, left).max(done);
        if within {
            left.quotes = quotes_after(left.quotes, &whole[from..ends]);
            left.rows.past(&whole[begins.min(ends)..ends]);
        }
        if ends == whole.len() {
            return;
        }
        from = ends + 1;
    }
}

/// What every name of a line asks about it, told once.
struct Line<'a> {
    view: &'a View,
    /// Up to the end of the line.
    text: &'a str,
    begins: usize,
    /// Where its last word ends.
    words: usize,
    indent: usize,
    quotes: Option<&'static str>,
}

impl Line<'_> {
    fn names(&self, from: usize, found: &mut Vec<Hidden>, left: &mut Left) -> usize {
        let mut from = from;
        let (view, text) = (self.view, self.text);
        if from >= text.len() {
            return from;
        }
        let mut before = "";
        while let Some(start) = text
            .get(from..)
            .and_then(|rest| rest.find(of_a_name))
            .map(|at| from + at)
        {
            let long = text[start..].find(|one| !of_a_name(one));
            let end = long.map_or(text.len(), |long| start + long);
            let end = names::past_a_misread(text, start, end);
            let end = text[end..]
                .find(|one| !of_a_name(one))
                .map_or(text.len(), |long| end + long);
            let last = std::mem::replace(&mut before, &text[start..end]);
            let near = start - from <= 1;
            from = end;
            if end - start > LONGEST_NAME {
                continue;
            }
            let name = &text[start..end];
            let Some(said) = names::of(name, if near { last } else { "" }) else {
                continue;
            };
            let reading = Reading {
                line: self,
                view,
                text,
                start,
                end,
                said,
            };
            let told = reading.value();
            let holds = left.holds();
            // The names of two columns read as a name and its value.
            if text[end..]
                .strip_prefix(is_quote)
                .is_some_and(|one| one.starts_with('\t'))
                && told.is_some()
                && let Some(table) = reading.names_a_column(left.rows)
            {
                left.leave_a_table(table);
            }
            match told {
                Some(Told::Each(all)) => {
                    from = all.last().map_or(end, |one| one.end).max(end);
                    found.extend(all.into_iter().map(|at| Hidden::new(view.span(at), name)));
                }
                Some(Told::At(at)) => {
                    from = at.end.max(end);
                    found.push(Hidden::new(view.span(at), name));
                }
                Some(Told::Open(at, next)) => {
                    from = at.end.max(end);
                    if !at.is_empty() {
                        found.push(Hidden::new(view.span(at), name));
                    }
                    if !holds {
                        left.leave(next);
                    }
                }
                None => {
                    if !holds && let Some(next) = reading.left_for_later() {
                        left.leave(next);
                    }
                    if let Some(table) = reading.names_a_column(left.rows) {
                        left.leave_a_table(table);
                    }
                }
            }
        }
        from
    }
}

enum Told {
    At(Range<usize>),
    /// The things of a list.
    Each(Vec<Range<usize>>),
    /// As far as this line goes, and what the next ones have to finish.
    Open(Range<usize>, Open),
}

struct Reading<'a> {
    line: &'a Line<'a>,
    view: &'a View,
    text: &'a str,
    start: usize,
    end: usize,
    said: Name,
}

impl Reading<'_> {
    fn name(&self) -> &str {
        &self.text[self.start..self.end]
    }

    fn past(&self, at: usize, skips: impl Fn(char) -> bool) -> usize {
        let long: usize = self.text[at..]
            .chars()
            .take(FARTHEST)
            .take_while(|one| skips(*one))
            .map(char::len_utf8)
            .sum();
        at + long
    }

    // However many blanks stand before what comes next.
    fn past_blanks(&self, at: usize) -> usize {
        let next = self.view.next(('_', 0), at, || {
            self.view.text[at..]
                .find(|one| !is_blank(one))
                .map(|long| at + long)
        });
        next.unwrap_or(self.text.len()).min(self.text.len())
    }

    fn near(&self, at: usize) -> &str {
        &self.text[at..self.text.floor_char_boundary(at + FARTHEST)]
    }

    // What stands before the name in its line, without what a listing puts there.
    fn before(&self) -> &str {
        let near = self
            .text
            .floor_char_boundary(self.start.saturating_sub(FARTHEST));
        let before = &self.text[near..self.start];
        let before = before
            .rfind(['\n', '\r', '"', '\'', ';', '\u{feff}'])
            .map_or(before, |at| {
                let one = before[at..].chars().next().map_or(1, char::len_utf8);
                &before[at + one..]
            });
        undecorated(before).trim()
    }

    fn opens_its_line(&self) -> bool {
        matches!(
            self.before()
                .trim_start_matches('#')
                .trim_end_matches('*')
                .trim(),
            "" | "export"
                | "set"
                | "ENV"
                | "ARG"
                | "-"
                | "- export"
                | "declare -x"
                | "$env:"
                | "$"
                | "$ export"
        )
    }

    fn value(&self) -> Option<Told> {
        let shuts = |one: char| is_quote(one) || matches!(one, ']' | '*' | ')') || is_blank(one);
        let after = self.past(self.end, shuts);
        let between = &self.text[self.end..after];
        // PASSWORD 'one': the quote opens what comes, it does not shut the name.
        let opens = between
            .starts_with(is_blank)
            .then(|| between.find(is_quote))
            .flatten();
        let (after, between) = match opens {
            Some(at) if between[..at].chars().all(is_blank) => (self.end + at, &between[..at]),
            _ => (after, between),
        };
        let shut = between.contains(is_quote);
        let rest = &self.text[after..];
        let mut spaced = between.contains(is_blank);
        let opened = self.text[..self.start].ends_with("${");
        if let Some(told) = self.in_the_next_cell() {
            return Some(told);
        }
        if let Some(at) = self.shut_in_a_tag(after, shut) {
            return self.said_in_a_tag(at);
        }
        let (mark, step) = match rest.as_bytes() {
            _ if rest.starts_with(WIDE) => (':', WIDE.len_utf8()),
            // In the middle of a sentence it is judged as the words of one.
            _ if spaced
                && self.opens_its_line()
                && let Some(arrow) = ARROWS.iter().find(|one| rest.starts_with(**one)) =>
            {
                let at = self.past(after + arrow.len(), |one| is_blank(one) || one == '*');
                return self.said_at(at, false, false, false);
            }
            [b':', b'-' | b'=' | b'?', ..] if opened => return self.usual(after + 2),
            [b':', b'=', ..] | [b'=', b'>', ..] => (':', 2),
            [b':', b':', ..] => return None,
            [b':', ..] => (':', 1),
            [b'=', b'=', b'=', ..] => ('=', 3),
            [b'=', b'=', ..] => ('=', 2),
            [b'=', ..] => ('=', 1),
            [b'?', b':', ..] => (':', 2),
            [b'>', ..] if self.text[..self.start].ends_with('<') => ('>', 1),
            [b'|', b' ', ..] if spaced => ('|', 1),
            [b',', ..] if shut && self.is_an_argument() => (',', 1),
            _ => return self.with_no_mark(after, shut, spaced),
        };
        let at = self.past(after + step, |one| is_blank(one) || one == '*');
        let mut at = self.past_blanks(at);
        spaced |= at > after + step;
        let mut typed = false;
        if mark == ':' && step == 1 {
            if let Some(past) = self.past_its_type(at) {
                at = past;
                typed = true;
            } else if let Some(next) = self.block(at) {
                return Some(Told::Open(at..at, next));
            }
            at = self.past_an_anchor(at);
        }
        let loud = self.name().to_ascii_uppercase();
        if ["AUTHORIZATION", "AUTH", "TOKEN"]
            .iter()
            .any(|one| loud.ends_with(one))
        {
            at = self.past_the_scheme(at);
        }
        if mark == '|' {
            return self.cell(at);
        }
        let setting = mark == '=' && !spaced && !shut && self.is_a_setting();
        let goes_on = |at: &Range<usize>| {
            setting
                && (self.line.words..=self.text.len()).contains(&at.end)
                && self.view.goes_on_past(self.text.len())
        };
        let line = !typed && !shut && self.opens_its_line();
        if let Some(told) = self.three_quotes(at, shut || mark == '=' || typed) {
            return Some(told);
        }
        match self.said_at(at, setting, line, mark == '>') {
            Some(Told::At(at)) if goes_on(&at) => {
                let named = self.name().to_owned();
                Some(Told::Open(
                    at,
                    Open::Word {
                        named,
                        marked: true,
                    },
                ))
            }
            told => told,
        }
    }

    // <string name="password">one</string>
    fn shut_in_a_tag(&self, after: usize, shut: bool) -> Option<usize> {
        let rest = self.text[after..].strip_prefix('>').filter(|_| shut)?;
        let near = self.text.floor_char_boundary(self.start.saturating_sub(16));
        let before = self.text[near..self.start].trim_end_matches(is_quote);
        let named = ["name=", "key="].iter().any(|one| {
            before
                .strip_suffix(one)
                .is_some_and(|left| left.ends_with(is_blank))
        });
        (named && !rest.is_empty() && !rest.starts_with('<')).then_some(after + 1)
    }

    // Labels go in one too, so a few plain words are not taken for a password.
    fn said_in_a_tag(&self, at: usize) -> Option<Told> {
        let told = self.said_at(at, false, false, true)?;
        let Told::At(one) = &told else {
            return Some(told);
        };
        let said = value::mixes(self.view.text.get(one.clone())?);
        (!said.space || said.digit).then_some(told)
    }

    // NAME=one, wherever a shell or an address takes it.
    fn is_a_setting(&self) -> bool {
        let loud = self.name().chars().all(|one| !one.is_lowercase());
        let joined = self.text[..self.start].ends_with(['&', '?', ';']);
        loud || joined || self.name().starts_with('-') || self.opens_its_line()
    }

    // ${DB_PASSWORD:-one}
    fn usual(&self, at: usize) -> Option<Told> {
        let near = &self.text[at..self.text.floor_char_boundary(at + LONGEST_USUAL)];
        let long = near.find('}')?;
        self.judged(at..at + long, Written::Setting)
    }

    // "password"<tab>"one", with nothing else in its line: with more, it is the row that names the columns.
    fn in_the_next_cell(&self) -> Option<Told> {
        let rest = self.text[self.end..].strip_prefix(is_quote)?;
        let rest = rest
            .strip_prefix('\t')
            .filter(|one| one.starts_with(is_quote))?;
        let quote = self.text.len() - rest.len();
        let before = self.text[..self.start].strip_suffix(is_quote);
        let opens_a_string = before.is_some_and(|one| {
            one.ends_with('"') && self.view.level(one.len() - 1) < self.view.level(quote)
        });
        let first = self
            .stands_before()
            .is_some_and(|one| one.trim().chars().all(is_quote));
        if !first && !opens_a_string {
            return None;
        }
        let ends = self.closes(quote);
        // Cut before it closes, nothing says where its line ends.
        if ends >= self.text.len() {
            return None;
        }
        // Inside a string its line ends where the string does.
        let around = self.view.level(quote).checked_sub(1);
        let line = around.and_then(|level| self.view.string_ends(ends + 1, level));
        let line = line.unwrap_or(self.text.len()).min(self.text.len());
        let last = self
            .text
            .get(ends + 1..line)
            .is_some_and(|one| one.trim().is_empty());
        last.then(|| self.judged(quote + 1..ends, Written::Quoted))?
    }

    fn cell(&self, at: usize) -> Option<Told> {
        let ends = self.text[at..]
            .find(['|', '"'])
            .map_or(self.text.len(), |long| at + long);
        let cell = self.text[at..ends].trim_matches(|one| is_quote(one) || is_blank(one));
        let from = cell.as_ptr() as usize - self.text.as_ptr() as usize;
        (value::mixes(cell).digit && !cell.contains(' '))
            .then(|| self.judged(from..from + cell.len(), Written::Loose))?
    }

    fn with_no_mark(&self, after: usize, shut: bool, spaced: bool) -> Option<Told> {
        let rest = &self.text[after..];
        // Else, or not, the one written there: env.PASSWORD || 'one'
        for other in ["|| ", "?? ", "or ", "!= ", "!== "] {
            if let Some(near) = rest.strip_prefix(other)
                && near.starts_with(is_quote)
            {
                let quote = after + other.len();
                return self.judged(quote + 1..self.closes(quote), Written::Quoted);
            }
        }
        // setPassword("one")
        let sure = self.said != Name::Perhaps;
        if sure && !shut && !spaced && rest.starts_with('(') && rest[1..].starts_with(is_quote) {
            return self.judged(after + 2..self.closes(after + 1), Written::Loose);
        }
        if let Some(sibling) = self.sibling(after, shut) {
            return self.judged(sibling, Written::Quoted);
        }
        if shut {
            return None;
        }
        let beside = spaced.then(|| self.beside(after)).flatten();
        beside.or_else(|| self.in_words(self.end))
    }

    // define('DB_PASSWORD', 'one'): a name between quotes and the next thing the call is given.
    fn is_an_argument(&self) -> bool {
        let before = self.text[..self.start]
            .trim_end_matches(is_quote)
            .trim_end();
        let Some(call) = before.strip_suffix('(') else {
            return false;
        };
        let near = &call[call.floor_char_boundary(call.len().saturating_sub(24))..];
        let word = near
            .rsplit(|one: char| !of_a_name(one))
            .next()
            .unwrap_or_default()
            .to_ascii_lowercase();
        [
            "def", "set", "put", "add", "header", "append", "insert", "env", "get",
        ]
        .iter()
        .any(|one| word.contains(one))
    }

    // Only what gives a value opens them: at the end of a sentence they close.
    fn three_quotes(&self, at: usize, gives: bool) -> Option<Told> {
        let rest = &self.text[at..];
        let with = THREE_QUOTES.into_iter().find(|one| rest.starts_with(one))?;
        let level = self.view.level(at);
        let same = (1..3).all(|nth| self.view.level(at + nth) == level);
        let from = at + with.len();
        let gives = gives || self.text[from..].starts_with(char::is_alphanumeric);
        let opens = || {
            let line = &self.text[self.line.begins.min(self.start)..at];
            self.said != Name::Perhaps
                && (line.len() > LONGEST_USUAL || quotes_after(self.line.quotes, line).is_none())
        };
        if !same || !(gives || opens()) {
            return None;
        }
        let after = &self.view.text[from..];
        if let Some(long) = after.find(with) {
            return Some(Told::At(from..from + long));
        }
        if let Some(ends) = self.view.string_ends(from, level.saturating_sub(1)) {
            return Some(Told::At(from..ends));
        }
        let left = &self.text[from..];
        if !left.is_empty() && left.trim_matches(HIDDEN).is_empty() {
            return None;
        }
        let next = Open::Quotes {
            with,
            named: self.name().to_owned(),
            marked: !left.trim().is_empty(),
            // Only told by the ones before it, it may be the end of something else.
            left: if gives { usize::MAX } else { MOST_QUOTED },
        };
        let at = if left.trim().is_empty() {
            from..from
        } else {
            from..self.text.len()
        };
        Some(Told::Open(at, next))
    }

    fn said_at(&self, at: usize, setting: bool, line: bool, tagged: bool) -> Option<Told> {
        let rest = &self.text[at..];
        // ["one", "two"]
        let listed = self.past(at, |one| one == '[' || is_blank(one));
        if listed > at && self.text[listed..].starts_with(is_quote) {
            return self.each(listed);
        }
        if let Some(quote) = self.quoted(at) {
            return self.between(quote, tagged);
        }
        if rest.starts_with('{') && self.said == Name::Password {
            let near = &rest[..rest.floor_char_boundary(256)];
            let long = near
                .find('}')
                .filter(|long| !near[..*long].contains([':', '"', ' ']));
            if let Some(long) = long {
                return self.judged(at + 1..at + long, Written::Quoted);
            }
        }
        // <password>one</password>, never Hidden<Password> {
        let ends = match tagged {
            true => {
                let shuts = || self.view.text[at..].find("</").map(|long| at + long);
                self.view
                    .next(('/', 0), at, shuts)
                    .filter(|shut| *shut < self.text.len())?
            }
            false => self.ends(at),
        };
        let whole = &rest[..ends - at];
        let bare = whole.trim_end_matches([',', ';', ')', ']', '}', '.', ':', '>', '*']);
        let argued =
            bare.len() < whole.len() && whole.ends_with([',', ')']) && !whole.contains('(');
        let after = self.view.next(('w', 0), ends, || {
            let long = self.view.text[ends..].find(|one: char| !one.is_whitespace())?;
            Some(ends + long)
        });
        let after = after.filter(|at| *at < self.text.len());
        let alone = after.is_none_or(|at| self.text[at..].starts_with('#'));
        // password = one of several words
        let words = &self.text[at..self.line.words.max(at)];
        let several = words.len() <= FARTHEST && words.contains(' ') && !words.contains(is_quote);
        if line && several && self.said == Name::Password {
            let whole = words.split(" #").next().unwrap_or(words).trim_end();
            let told = self.judged(at..at + whole.len(), Written::Quoted);
            if told.is_some() {
                return told;
            }
        }
        let (written, long) = match (setting && !argued, tagged) {
            (true, _) => (Written::Setting, whole.len()),
            (_, true) => (Written::Quoted, bare.len()),
            _ if line && alone && bare.len() == whole.len() => (Written::Line, bare.len()),
            _ => (Written::Loose, bare.len()),
        };
        self.judged(at..at + long, written)
    }

    // As many as there are up to where the list closes, or the line ends.
    fn each(&self, first: usize) -> Option<Told> {
        let (mut all, mut at) = (Vec::new(), first);
        while self.text[at..].starts_with(is_quote) {
            let ends = self.closes(at);
            if let Some(Told::At(one)) = self.judged(at + 1..ends, Written::Quoted) {
                all.push(one);
            }
            if ends + 1 > self.text.len() {
                break;
            }
            at = self.past(ends + 1, |one| one == ',' || is_blank(one));
        }
        (!all.is_empty()).then_some(Told::Each(all))
    }

    // A quote, or one a letter or a call of the language stands before: b"one", String::from("one").
    fn quoted(&self, at: usize) -> Option<usize> {
        let near = self.near(at);
        if near.starts_with(is_quote) {
            return Some(at);
        }
        let quote = near.find(is_quote)?;
        let call = &near[..quote];
        let letter = matches!(
            call,
            "b" | "r" | "f" | "u" | "L" | "@" | "$" | "br" | "rb" | "r#" | "br#" | "&" | "("
        );
        let quiet = call.to_ascii_lowercase();
        let asks = [
            "env", "get", "arg", "find", "read", "prompt", "input", "t(", "config",
        ]
        .iter()
        .any(|one| quiet.contains(one));
        let called = !asks
            && call.ends_with('(')
            && call.starts_with(|one: char| one.is_ascii_alphabetic() || one == '[')
            && call[..call.len() - 1].chars().all(|one| {
                one.is_alphanumeric() || matches!(one, '_' | ':' | '.' | ' ' | '!' | '[' | ']')
            });
        (letter || called).then_some(at + quote)
    }

    // What stands between quotes, the lines after this one too when they do not close in it.
    fn between(&self, quote: usize, tagged: bool) -> Option<Told> {
        let ends = self.closes(quote);
        let said = self.text.get(quote + 1..).unwrap_or_default();
        let open = ends >= self.text.len()
            && ends <= self.text.len().max(quote + 1)
            && self.said != Name::Perhaps
            && !tagged
            && !self.shuts_what_opened(quote)
            && (!self.view.is_an_object()
                || self.view.level(quote) == 0
                || self.text.len() < self.view.text.len())
            && (said.trim().is_empty() || !said.trim().trim_matches(HIDDEN).is_empty());
        let with = self.text[quote..].chars().next().filter(|_| open);
        match with {
            Some(with) => {
                let marked = !said.trim().is_empty();
                let to = if marked { self.text.len() } else { quote + 1 };
                let next = Open::quote(with, self.name(), marked);
                Some(Told::Open(quote + 1..to, next))
            }
            None => self.judged(quote + 1..ends, Written::Quoted),
        }
    }

    // `TOKEN=` in a sentence, or the one of &'static str.
    fn shuts_what_opened(&self, quote: usize) -> bool {
        let with = self.text[quote..].chars().next().unwrap_or('"');
        let near = quote.saturating_sub(4 * FARTHEST).max(self.line.begins);
        let near = self.text.floor_char_boundary(near).min(self.start);
        let before = &self.text[near..self.start];
        let opened = before.match_indices(with).filter(|(at, _)| {
            !(before[..*at].ends_with(char::is_alphanumeric)
                && before[at + 1..].starts_with(char::is_alphanumeric))
        });
        // The one the name itself is between closes right after it.
        let own = usize::from(self.text[self.end..].starts_with(with));
        (opened.count() + own) % 2 == 1 || (with == '\'' && self.text[..quote].ends_with('&'))
    }

    // The same quote, of the string this one is in or of any around it.
    fn closes(&self, quote: usize) -> usize {
        let whole = self.view.text.as_str();
        let with = whole[quote..].chars().next().unwrap_or('"');
        let level = self.view.level(quote);
        let mut shut = self.view.quote(with, quote + 1, level);
        // 'it''s one'
        while with == '\''
            && let Some(at) = shut
            && at > quote + 1
            && whole[at + 1..].starts_with('\'')
            && whole[at + 2..].starts_with(char::is_alphanumeric)
        {
            shut = self.view.quote(with, at + 2, level);
        }
        // The other two mean nothing to the string around them, which may end before they close.
        let around = match with {
            '"' => None,
            _ => self.view.string_ends(quote + 1, u32::MAX),
        };
        let first = match (shut, around) {
            (Some(shut), Some(around)) => Some(shut.min(around)),
            (shut, around) => shut.or(around),
        };
        let ends = self.text.len();
        let shut = first.unwrap_or(ends).max(quote + 1);
        // Past its line only when the line break is inside the same quotes.
        let holds = with == '"' && ends < whole.len() && self.view.depth(ends) >= level;
        if shut > ends && !holds {
            ends.max(quote + 1)
        } else {
            shut
        }
    }

    // Where nothing says so, a value goes on until what could not be part of it.
    fn ends(&self, at: usize) -> usize {
        let ends = self.view.next(('.', 0), at, || Some(self.ends_from(at)));
        ends.unwrap_or(self.text.len()).min(self.text.len())
    }

    fn ends_from(&self, at: usize) -> usize {
        let rest = &self.text[at..];
        let mut last = ' ';
        let mut slashes = 0;
        for (long, one) in rest.char_indices() {
            let after = &rest[long + one.len_utf8()..];
            let joins = last.is_alphanumeric() && after.starts_with(char::is_alphanumeric);
            if one == '\\' {
                slashes += 1;
                if slashes == 1 && self.view.escapes_at(at + long) {
                    return at + long;
                }
                continue;
            }
            slashes = 0;
            let ends = match one {
                '"' => !joins || self.view.closes_an_object(at + long),
                '`' | '\'' => !joins,
                '<' => after.starts_with('/') || after.starts_with("br"),
                '&' | ';' | ',' | '|' => another_follows(after),
                one => one.is_whitespace() || one == NOTHING,
            };
            if ends {
                return at + long;
            }
            last = one;
        }
        self.text.len()
    }

    // password: str = "one"
    fn past_its_type(&self, at: usize) -> Option<usize> {
        let near = self.near(at);
        let long = near.find(" = ")?;
        let of_a_type = |one: char| {
            one.is_alphanumeric()
                || matches!(
                    one,
                    '_' | '<' | '>' | '[' | ']' | '|' | '.' | ',' | ' ' | '&' | '\'' | '?' | ':'
                )
        };
        let said = near[..long].chars().all(of_a_type)
            && near.starts_with(|one: char| one.is_ascii_alphabetic() || one == '&');
        said.then_some(at + long + 3)
    }

    // password: &db one
    fn past_an_anchor(&self, at: usize) -> usize {
        let near = self.near(at);
        if !near.starts_with(['&', '!']) {
            return at;
        }
        let word = near.find(' ').unwrap_or(0);
        let plain = near[..word]
            .chars()
            .skip(1)
            .all(|one| of_a_name(one) || one == '!');
        if plain && word > 1 {
            self.past(at + word, is_blank)
        } else {
            at
        }
    }

    fn past_the_scheme(&self, at: usize) -> usize {
        let from = at + usize::from(self.text[at..].starts_with(is_quote));
        let word: usize = self.text[from..]
            .bytes()
            .take(16)
            .take_while(|one| one.is_ascii_alphabetic() || *one == b'-')
            .count();
        let schemes = [
            "bearer", "basic", "token", "apikey", "api-key", "key", "digest",
        ];
        let said = schemes.contains(&self.text[from..from + word].to_ascii_lowercase().as_str());
        match said && self.text[from + word..].starts_with(' ') {
            true => self.past(from + word, |one| one == ' '),
            false => at,
        }
    }

    // password: | and its lines further in.
    fn block(&self, at: usize) -> Option<Open> {
        let near = self.near(at);
        if self.said == Name::Perhaps || !near.starts_with(['|', '>']) {
            return None;
        }
        let after =
            near[1..].trim_start_matches(['-', '+', '1', '2', '3', '4', '5', '6', '7', '8', '9']);
        let bare = after.trim_start();
        let opens = bare.is_empty() || (bare.len() < after.len() && bare.starts_with('#'));
        opens.then(|| Open::Block {
            indent: self.line.indent,
            named: self.name().to_owned(),
            marked: false,
        })
    }

    // {"name": "DB_PASSWORD", "value": "one"}, <add key="Password" value="one"/>
    fn sibling(&self, after: usize, shut: bool) -> Option<Range<usize>> {
        if !shut && !self.text[after..].starts_with("</") {
            return None;
        }
        let near = &self.text[after..self.text.floor_char_boundary(after + 2 * FARTHEST)];
        let at = after + beside_a_name(near)?;
        if self.text[at..].starts_with(is_quote) {
            return Some(at + 1..self.closes(at));
        }
        let ends =
            |one: char| one.is_whitespace() || is_quote(one) || matches!(one, '<' | ',' | '}');
        let long = self.view.next(('<', 0), at, || {
            let long = self.text[at..].find(ends);
            Some(long.map_or(self.text.len(), |long| at + long))
        });
        Some(at..long.unwrap_or(self.text.len()).min(self.text.len()))
    }

    fn left_for_later(&self) -> Option<Open> {
        if self.is_the_value_of_a_name() {
            return Some(Open::name(self.name()));
        }
        // --password \, and what it is in the next line.
        let rest = self.text[self.end..self.line.words.max(self.end)].trim_start();
        let sign = matches!(rest, "\\" | "`" | "^");
        if self.name().starts_with('-')
            && (sign || (rest.is_empty() && self.view.goes_on_past(self.text.len())))
        {
            return Some(Open::Word {
                named: self.name().to_owned(),
                marked: false,
            });
        }
        if self.said == Name::Perhaps {
            return None;
        }
        let shuts = |one: char| is_quote(one) || is_blank(one) || one == '*';
        let quiet = |one: char| one == '*' || is_blank(one);
        let opens_a_tag = self.stands_before().is_some_and(|one| one.trim() == "<")
            && self.text[self.end..self.line.words.max(self.end)] == *">";
        if opens_a_tag || self.is_said_to_be_under() {
            return Some(Open::Under {
                listed: false,
                indent: self.line.indent,
                named: self.name().to_owned(),
                doubted: !opens_a_tag,
                apart: false,
            });
        }
        let after = self.past(self.end, shuts);
        if let Some(rest) = self.text[after..].strip_prefix([':', WIDE])
            && (self.opens_its_line() || self.is_labelled())
            && let rest = rest.trim_start_matches(quiet)
            && rest
                .trim_start_matches('[')
                .trim_start_matches(|one| quiet(one) || one == '\\')
                .is_empty()
            && !rest.starts_with("[[")
        {
            return Some(Open::Under {
                listed: rest.starts_with('['),
                indent: self.line.indent,
                named: self.name().to_owned(),
                doubted: !self.opens_its_line(),
                apart: false,
            });
        }
        // # Password, or alone in its line.
        let ends = self.text[after..self.line.words.max(after)]
            .chars()
            .all(|one| matches!(one, '*' | '#' | ' '));
        let line = self.stands_before()?;
        let alone = line.trim_matches(['#', '*', '-', ' ']).is_empty();
        let heads = line.trim_start().starts_with(['#', '*']) && self.is_labelled();
        (ends && (alone || heads)).then(|| Open::Under {
            listed: false,
            indent: self.line.indent,
            named: self.name().to_owned(),
            doubted: true,
            apart: false,
        })
    }

    // The password of the wifi is:
    fn is_said_to_be_under(&self) -> bool {
        let said = &self.text[self.end..self.line.words.max(self.end)];
        if said.len() > FARTHEST {
            return false;
        }
        let Some(said) = said.trim_end_matches(['*', ' ']).strip_suffix([':', WIDE]) else {
            return false;
        };
        let mut words = said.split_whitespace().rev();
        words
            .next()
            .is_some_and(|one| matches!(one, "is" | "es" | "est"))
            && words.count() <= 4
            && said.chars().all(|one| {
                one.is_alphanumeric() || matches!(one, ' ' | '\'' | '(' | ')' | '-' | '*')
            })
    }

    // All that its line says before it, when that is not much.
    fn stands_before(&self) -> Option<&str> {
        let from = self.line.begins.min(self.start);
        (self.start - from <= 2 * FARTHEST).then(|| undecorated(&self.text[from..self.start]))
    }

    // The wifi password: a few words that only say whose it is.
    fn is_labelled(&self) -> bool {
        let Some(line) = self.stands_before() else {
            return false;
        };
        let before = line.trim_matches(['#', '*', '-', ' ']);
        !self.is_what_tests_do(before)
            && before.len() <= FARTHEST
            && before.split_whitespace().count() <= 5
            && before.chars().all(|one| {
                one.is_alphanumeric() || matches!(one, ' ' | '\'' | '(' | ')' | '-' | '.')
            })
    }

    // The tests that pass: a verb there, and no password.
    fn is_what_tests_do(&self, before: &str) -> bool {
        let last = before.split_whitespace().next_back().unwrap_or_default();
        self.name().eq_ignore_ascii_case("pass")
            && [
                "that", "which", "they", "all", "must", "should", "to", "now", "not", "tests",
                "checks", "cases",
            ]
            .iter()
            .any(|one| last.eq_ignore_ascii_case(one))
    }

    // A column of a table has nothing else in its cell.
    fn names_a_column(&self, before: Rows) -> Option<Table> {
        let sep = [',', ';', '\t', '|'];
        let begins = self.line.begins.min(self.start);
        let left =
            self.text[begins..self.start].trim_end_matches(|one| is_quote(one) || one == ' ');
        let right = self.text[self.end..].trim_start_matches(|one| is_quote(one) || one == ' ');
        let edge = |one: &str, found: bool| one.is_empty() || one.ends_with('\n') || found;
        if self.said != Name::Password
            || !edge(left, left.ends_with(sep))
            || !(right.is_empty() || right.starts_with(sep))
        {
            return None;
        }
        Table::named(undecorated(&self.text[begins..]), self.name(), before)
    }

    fn is_the_value_of_a_name(&self) -> bool {
        let shuts = |one: char| is_quote(one) || matches!(one, ',' | ' ' | '\r' | '{');
        let after = &self.text[self.past(self.end, shuts)..];
        let ends =
            after.is_empty() || after == "</key>" || after == "</name>" || after.starts_with('#');
        let near = self.text.floor_char_boundary(self.start.saturating_sub(16));
        let before =
            self.text[near..self.start].trim_end_matches(|one| is_quote(one) || one == ' ');
        let said = before.strip_suffix([':', '=', '>']).unwrap_or(before);
        let marked = said.len() < before.len();
        let said = said
            .trim_end_matches(|one| is_quote(one) || one == ' ')
            .to_ascii_lowercase();
        ends && ((marked && (said.ends_with("name") || said.ends_with("key")))
            || said.ends_with("variable"))
    }

    // --password one, machine a login b password one, set PASSWORD one
    fn beside(&self, at: usize) -> Option<Told> {
        let flag = self.name().starts_with('-');
        if self.text[at..].starts_with(is_quote) {
            let to = self.closes(at);
            let said = value::mixes(&self.view.text[at + 1..to]);
            return (flag || (said.digit && !said.space))
                .then(|| self.judged(at + 1..to, Written::Quoted))?;
        }
        let to = self.ends(at);
        let word = self.text[at..to].trim_end_matches([',', ';', ')', '.', ':']);
        let near = &self.text[self
            .text
            .floor_char_boundary(self.start.saturating_sub(FARTHEST))
            ..self.start];
        let before = self.before();
        let given = ["set", "set -gx", "set -x", "setx", "setenv", "ENV"].contains(&before);
        let alone = before.is_empty() && self.line.words <= to;
        let said = value::mixes(word);
        let known = flag || given || near.contains("login ") || (alone && said.digit);
        if !known && !said.all() {
            return None;
        }
        let written = if known {
            Written::Setting
        } else {
            Written::Loose
        };
        self.judged(at..at + word.len(), written)
    }

    // The password of the wifi is one. Password (work): one
    fn in_words(&self, at: usize) -> Option<Told> {
        if self.said == Name::Perhaps {
            return None;
        }
        let near = self.near(at);
        let colon = near
            .match_indices(':')
            .map(|(at, _)| (at, at + 1))
            .find(|(_, after)| near[*after..].starts_with(is_blank));
        let mark = [" is ", " es ", " est ", " - ", " = ", " → ", " -> "]
            .iter()
            .filter_map(|one| near.find(one).map(|at| (at, at + one.len())))
            .chain(colon)
            .min()?;
        let words = &near[..mark.0];
        let plain = words.split_whitespace().count() <= 4
            && words
                .chars()
                .all(|one| one.is_alphanumeric() || matches!(one, ' ' | '(' | ')' | '_' | '-'));
        if !plain {
            return None;
        }
        let from = self.past(at + mark.1, |one| {
            is_blank(one) || is_quote(one) || one == '*'
        });
        let to = self.ends(from).max(from);
        let word = self.text[from..to].trim_end_matches([',', ';', ')', '.', ':', '*', '!', '?']);
        let said = value::mixes(word);
        let chosen = !word.starts_with("0x")
            && !word.contains('=')
            && said.digit
            && (said.lower || said.upper)
            && (word.len() >= 8 || said.all());
        chosen.then(|| self.judged(from..from + word.len(), Written::Loose))?
    }

    fn judged(&self, at: Range<usize>, written: Written) -> Option<Told> {
        value::is_secret(self.view.text.get(at.clone())?, self.said, written)
            .then_some(Told::At(at))
    }
}

fn another_follows(after: &str) -> bool {
    let said = after
        .bytes()
        .take(40)
        .take_while(|one| {
            one.is_ascii_alphanumeric() || matches!(one, b'_' | b'-' | b' ' | b'.' | b'"')
        })
        .count();
    after.is_empty() || (said > 0 && after[said..].starts_with(['=', ':']))
}

/// Where the value starts, when what comes next is the value of the name just said.
pub(super) fn beside_a_name(text: &str) -> Option<usize> {
    let skip = |text: &str| {
        let left =
            |one: char| is_quote(one) || one.is_whitespace() || matches!(one, ',' | '<' | NOTHING);
        text.len() - text.trim_start_matches(left).len()
    };
    let mut at = skip(text);
    for tag in ["/key>", "/name>"] {
        if text[at..].starts_with(tag) {
            at += tag.len();
            at += skip(&text[at..]);
        }
    }
    let rest = &text[at..];
    if let Some(tag) = ["string>", "value>"]
        .iter()
        .find(|one| rest.starts_with(**one))
    {
        return Some(at + tag.len());
    }
    let word = ["value", "default"].into_iter().find(|one| {
        rest.get(..one.len())
            .is_some_and(|said| said.eq_ignore_ascii_case(one))
    })?;
    let bare = rest[word.len()..].trim_start_matches(|one: char| is_quote(one) || one == ' ');
    let bare = bare.strip_prefix([':', '='])?.trim_start_matches(' ');
    Some(text.len() - bare.len())
}
