use std::ops::Range;

use tisty_markdown::Kind;

use crate::diary::{blank_free, trailed};
use crate::diary_day::kept_in_the_day;
use crate::entries::{By, Entry, Piece, PieceKind, entries};

#[path = "entries_woven.rs"]
mod woven;
pub use woven::woven;

/// An entry of a document, or one of its pieces, by its place among them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct At {
    pub entry: usize,
    pub piece: Option<usize>,
}

impl At {
    /// `3` for the fourth entry and `3.1` for its second piece, as they are named to whoever reads them.
    pub fn read(said: &str) -> Option<Self> {
        let (entry, piece) = match said.split_once('.') {
            Some((entry, piece)) => (entry, Some(number(piece)?)),
            None => (said, None),
        };
        Some(Self {
            entry: number(entry)?,
            piece,
        })
    }
}

fn number(said: &str) -> Option<usize> {
    said.parse()
        .ok()
        .filter(|one: &usize| one.to_string() == said)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unchanged {
    /// The document has no such entry.
    Gone,
    /// The words would take in what follows them, as code nobody closed does.
    Breaks,
    /// It has no words apart from its notes, or no notes to stay.
    Whole,
    /// Only a note marked as a quote has a colour to change, and only a note may be left with no words.
    NotANote,
}

/// What changes in an entry: what is none stays as it is.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Changed<'a> {
    pub text: Option<&'a str>,
    /// The colour of a note, or none for it to have no colour.
    pub hue: Option<Option<&'a str>>,
    /// Whether the title of a note stays when its words change.
    pub titled: bool,
}

/// The document with other words in that entry. A whole one keeps its heading and its notes, which go after the words.
pub fn corrected(body: &str, by: By, at: At, said: &str) -> Result<String, Unchanged> {
    let text = Some(said);
    changed(
        body,
        by,
        at,
        &Changed {
            text,
            ..Changed::default()
        },
    )
}

/// The document with that entry changed, and every byte before and after it as it was.
pub fn changed(body: &str, by: By, at: At, to: &Changed<'_>) -> Result<String, Unchanged> {
    let all = entries(body, by);
    let (entry, piece) = found(&all, at)?;
    let lines = Lines::of(body);
    // A day takes its first line with no blanks before it.
    let said = to.text.map(|said| match by {
        By::Days => put(by, said.trim()),
        By::Notes | By::Headings => put(by, said),
    });
    if let Some(note) = piece.filter(|one| one.kind == PieceKind::Note) {
        let will = noted_as(&lines, note, said.as_deref(), to)?;
        return match will == lines.said(&note.lines) {
            true => Ok(body.to_owned()),
            false => lines.with((by, true), note.lines.clone(), entry.words, &will, ""),
        };
    }
    let said = match (to.hue, said) {
        (Some(_), _) => return Err(Unchanged::NotANote),
        (None, Some(said)) if said.trim().is_empty() => return Err(Unchanged::NotANote),
        (None, Some(said)) => said,
        (None, None) => return Ok(body.to_owned()),
    };
    let place = piece.map_or(entry.words..entry.lines.end, |one| one.lines.clone());
    if said == lines.said(&place) {
        return Ok(body.to_owned());
    }
    let ending = lines.ending(place.start);
    let notes = piece.map_or_else(|| its_notes(entry, &lines, ending), |_| String::new());
    let will = ended(&said, ending);
    lines.with((by, false), place, entry.words, &will, &notes)
}

/// Words as an entry has them once they are written in it.
pub fn put(by: By, said: &str) -> String {
    let said = said.replace("\r\n", "\n").replace('\r', "\n");
    let said = said.trim_end().trim_matches('\n');
    match by {
        By::Days => kept_in_the_day(said),
        By::Notes | By::Headings => said.to_owned(),
    }
}

/// What an entry says, as `changed` takes it: a whole one with no heading and none of its notes, and a note with no
/// title.
pub fn words(body: &str, by: By, at: At) -> Result<String, Unchanged> {
    let all = entries(body, by);
    let (entry, piece) = found(&all, at)?;
    if let Some(piece) = piece {
        return Ok(put(by, piece.apart().1));
    }
    if entry.pieces.iter().all(|one| one.kind != PieceKind::Note) {
        return Ok(put(
            by,
            Lines::of(body).said(&(entry.words..entry.lines.end)),
        ));
    }
    let words = entry
        .pieces
        .iter()
        .filter(|one| one.kind != PieceKind::Note);
    let words: Vec<&str> = words.map(|one| one.text.as_str()).collect();
    Ok(put(by, &words.join("\n\n")))
}

// The blocks that follow, by the line of the rest where each begins: words left open take them in.
fn after_line(body: &str, line: usize) -> Vec<(Kind, usize)> {
    let doc = tisty_markdown::read(body);
    let (mut at, mut nth, mut first) = (0, 0, None);
    let mut found = Vec::new();
    for block in doc.blocks() {
        nth += doc.text()[at..block.at.start].matches('\n').count();
        at = block.at.start;
        if nth >= line {
            found.push((block.kind.clone(), nth - *first.get_or_insert(nth)));
        }
    }
    found
}

// What follows may now show blocks the words before it held, and never fewer.
fn ends_so(now: &[(Kind, usize)], was: &[(Kind, usize)]) -> bool {
    let Some(tail) = now.len().checked_sub(was.len()).map(|from| &now[from..]) else {
        return false;
    };
    let begins = |all: &[(Kind, usize)]| all.first().map_or(0, |one| one.1);
    let (new, old) = (begins(tail), begins(was));
    tail.iter()
        .zip(was)
        .all(|(now, was)| now.0 == was.0 && now.1 - new == was.1 - old)
}

/// The document without that entry, heading and all. A day left with nothing goes with its last piece.
pub fn without(body: &str, by: By, at: At) -> Result<String, Unchanged> {
    let all = entries(body, by);
    let (entry, piece) = found(&all, at)?;
    Ok(Lines::of(body).without(&leaving(entry, piece, by)))
}

/// The very lines `without` takes out, for the person to see before they go.
pub fn shown(body: &str, by: By, at: At) -> Result<String, Unchanged> {
    let all = entries(body, by);
    let (entry, piece) = found(&all, at)?;
    let lines: Vec<&str> = body.lines().collect();
    Ok(unblank(&lines[leaving(entry, piece, by)]).join("\n"))
}

/// The document without the words of that entry: its heading and its notes stay.
pub fn without_words(body: &str, by: By, entry: usize) -> Result<String, Unchanged> {
    let all = entries(body, by);
    let words = worded(&all, entry)?.pieces.iter().rev();
    // The last first, so what is left to take out is still where it was.
    Ok(words
        .filter(|one| one.kind != PieceKind::Note)
        .fold(body.to_owned(), |left, one| {
            Lines::of(&left).without(&one.lines)
        }))
}

/// The very lines `without_words` takes out.
pub fn shown_words(body: &str, by: By, entry: usize) -> Result<String, Unchanged> {
    let all = entries(body, by);
    let entry = worded(&all, entry)?;
    let lines: Vec<&str> = body.lines().collect();
    let words = entry
        .pieces
        .iter()
        .filter(|one| one.kind != PieceKind::Note);
    let said: Vec<String> = words
        .map(|one| unblank(&lines[one.lines.clone()]).join("\n"))
        .collect();
    Ok(said.join("\n\n"))
}

fn worded(all: &[Entry], entry: usize) -> Result<&Entry, Unchanged> {
    let entry = all.get(entry).ok_or(Unchanged::Gone)?;
    let notes = entry
        .pieces
        .iter()
        .filter(|one| one.kind == PieceKind::Note);
    match notes.count() {
        0 => Err(Unchanged::Whole),
        some if some == entry.pieces.len() => Err(Unchanged::Whole),
        _ => Ok(entry),
    }
}

fn leaving(entry: &Entry, piece: Option<&Piece>, by: By) -> Range<usize> {
    match piece {
        Some(piece) if by == By::Headings || entry.pieces.len() > 1 => piece.lines.clone(),
        _ => entry.lines.clone(),
    }
}

pub(crate) fn found(all: &[Entry], at: At) -> Result<(&Entry, Option<&Piece>), Unchanged> {
    let entry = all.get(at.entry).ok_or(Unchanged::Gone)?;
    match at.piece {
        // A note is one piece and has no heading of the document over it, so it is changed as that piece.
        None if entry.level.is_none() && entry.heading.is_some() => {
            Ok((entry, entry.pieces.first()))
        }
        None => Ok((entry, None)),
        Some(nth) => entry
            .pieces
            .get(nth)
            .map(|piece| (entry, Some(piece)))
            .ok_or(Unchanged::Gone),
    }
}

fn its_notes(entry: &Entry, lines: &Lines<'_>, ending: &str) -> String {
    let notes = entry
        .pieces
        .iter()
        .filter(|one| one.kind == PieceKind::Note);
    let said: Vec<&str> = notes.map(|one| lines.said(&one.lines)).collect();
    said.join(&ending.repeat(2))
}

fn ended(said: &str, ending: &str) -> String {
    said.lines().collect::<Vec<_>>().join(ending)
}

fn quoted(said: &str, ending: &str) -> String {
    let lines = said.lines().map(|line| match line.is_empty() {
        true => ">".to_owned(),
        false => format!("> {line}"),
    });
    lines.collect::<Vec<_>>().join(ending)
}

fn noted_as(
    lines: &Lines<'_>,
    note: &Piece,
    said: Option<&str>,
    to: &Changed<'_>,
) -> Result<String, Unchanged> {
    let at = note.lines.clone();
    let ending = lines.ending(at.start);
    let first = lines.said(&(at.start..at.start + 1));
    let Some(head) = tisty_markdown::idea_words(first) else {
        return match (to.hue, said) {
            (Some(_), _) => Err(Unchanged::NotANote),
            // A quote that only later says it is a note: what is put in it would go out of it.
            _ if !first.trim_start().starts_with(":::") => Err(Unchanged::Breaks),
            (None, None) => Ok(lines.said(&at).to_owned()),
            (None, Some(said)) if said == note.text => Ok(lines.said(&at).to_owned()),
            (None, Some(said)) => Ok(between_walls(lines, note, said, ending)),
        };
    };
    let (title, words) = note.apart();
    let has_title = title.is_some();
    // What its first line says is its title only when it names no date, colour or side.
    let title = title.filter(|_| to.titled || said.is_none());
    let untitled = !tisty_markdown::idea_parts(head).says_any();
    let mark = first.split_inclusive(']').next().unwrap_or(first);
    let (first, title) = match to.hue {
        Some(hue) if hue.is_some() || !untitled => (hued(mark, head, hue), title),
        _ if has_title && title.is_none() => (mark.to_owned(), None),
        _ => (first.to_owned(), None),
    };
    let title = title.filter(|one| !one.is_empty());
    let under = at.start + 1..at.end;
    let kept = said.is_none_or(|said| said == words && (to.titled || !has_title));
    let below = match said {
        _ if kept => lines.said(&under).to_owned(),
        said => quoted(said.unwrap_or_default(), ending),
    };
    let each = [
        first,
        title.map(|one| quoted(one, ending)).unwrap_or_default(),
        below,
    ];
    let each: Vec<String> = each.into_iter().filter(|one| !one.is_empty()).collect();
    Ok(each.join(ending))
}

fn between_walls(lines: &Lines<'_>, note: &Piece, said: &str, ending: &str) -> String {
    let at = &note.lines;
    let first = lines.said(&(at.start..at.start + 1));
    let last = lines.said(&(at.end - 1..at.end));
    let closed = at.len() > 1 && last.trim() == ":::";
    // Beside its walls with no blank line between, the words would be read as one paragraph with them.
    let said = ended(said, ending);
    let each = [Some(first), Some(said.as_str()), closed.then_some(last)];
    let each: Vec<&str> = each
        .into_iter()
        .flatten()
        .filter(|one| !one.is_empty())
        .collect();
    each.join(&ending.repeat(2))
}

fn hued(mark: &str, head: &str, hue: Option<&str>) -> String {
    const PARTS: &str = " · ";
    let says = tisty_markdown::idea_parts;
    let mut parts: Vec<&str> = match says(head).says_any() {
        true => head.split(PARTS).collect(),
        false => Vec::new(),
    };
    let was = parts.iter().position(|one| says(one).hue.is_some());
    let dated = parts.iter().position(|one| says(one).when.is_some());
    parts.retain(|one| says(one).hue.is_none());
    if let Some(hue) = hue {
        parts.insert(was.or(dated.map(|at| at + 1)).unwrap_or(0), hue);
    }
    match parts.is_empty() {
        true => mark.to_owned(),
        false => format!("{mark} {}", parts.join(PARTS)),
    }
}

pub(crate) fn unblank<'a, 'b>(lines: &'b [&'a str]) -> &'b [&'a str] {
    blank_free(trailed(lines))
}

/// The document as it is written, by its lines, so that what does not change is never written anew.
pub(crate) struct Lines<'a> {
    body: &'a str,
    each: Vec<Line<'a>>,
}

struct Line<'a> {
    from: usize,
    said: &'a str,
    ending: &'a str,
}

impl Line<'_> {
    fn end(&self) -> usize {
        self.from + self.said.len()
    }

    fn is_blank(&self) -> bool {
        self.said.trim().is_empty()
    }
}

/// What is around the lines that change, up to the nearest words on each side.
struct Around<'a> {
    before: &'a str,
    above: &'a str,
    below: &'a str,
    after: &'a str,
}

// A line of any other blank, as a hard space, parts nothing: Markdown reads it as words.
pub(crate) fn parts(gap: &str) -> bool {
    let mut lines = gap.split('\n').skip(1).peekable();
    std::iter::from_fn(|| lines.next().filter(|_| lines.peek().is_some()))
        .any(|line| line.chars().all(|one| matches!(one, ' ' | '\t' | '\r')))
}

fn is_odd(gap: &str) -> bool {
    !gap.trim_matches([' ', '\t', '\r', '\n']).is_empty()
}

/// An entry, a note or a signature by where it begins. Plain words are none of them: they go on as far as they do.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Stood {
    from: usize,
    /// Where a note ends. The others end wherever the next one begins.
    to: Option<usize>,
    kind: Option<PieceKind>,
    said: Option<String>,
}

fn stood(body: &str, by: By) -> Vec<Stood> {
    let lines = Lines::of(body);
    let begins = |at: usize| lines.begins(at);
    let of = |entry: &Entry| {
        let whole = Stood {
            from: begins(entry.lines.start),
            to: None,
            kind: None,
            said: entry.heading.clone(),
        };
        let pieces = entry
            .pieces
            .iter()
            .filter(|one| one.kind != PieceKind::Words);
        let pieces = pieces.map(|one| Stood {
            from: begins(one.lines.start),
            to: (one.kind == PieceKind::Note).then(|| lines.each[one.lines.end - 1].end()),
            kind: Some(one.kind),
            said: None,
        });
        std::iter::once(whole).chain(pieces).collect::<Vec<_>>()
    };
    entries(body, by).iter().flat_map(of).collect()
}

/// Whether what is before those bytes and after them is cut in entries as it was.
struct Others {
    before: Vec<Stood>,
    after: Vec<Stood>,
    by: By,
    noted: bool,
}

// What is after is told by how far it is from the end, which nothing put before it changes.
fn beside(body: &str, by: By, at: &Range<usize>) -> (Vec<Stood>, Vec<Stood>) {
    let all = stood(body, by);
    let before = all
        .iter()
        .filter(|one| one.from < at.start && one.to.is_none_or(|to| to <= at.start));
    let after = all
        .iter()
        .filter(|one| one.from >= at.end)
        .map(|one| Stood {
            from: body.len() - one.from,
            to: one.to.map(|to| body.len() - to),
            ..one.clone()
        });
    (before.cloned().collect(), after.collect())
}

impl Others {
    fn of(body: &str, by: By, at: &Range<usize>) -> Self {
        let (before, after) = beside(body, by, at);
        Self {
            before,
            after,
            by,
            noted: tisty_markdown::front::noted(body),
        }
    }

    fn stand(&self, whole: &str, at: &Range<usize>, note: bool) -> bool {
        let (before, after) = beside(whole, self.by, at);
        // A note that changes is still one, and all that was put is in it.
        let still = || {
            let mut all = stood(whole, self.by).into_iter();
            all.any(|one| {
                one.kind == Some(PieceKind::Note) && one.from == at.start && one.to == Some(at.end)
            })
        };
        (before, after) == (self.before.clone(), self.after.clone())
            && self.noted == tisty_markdown::front::noted(whole)
            && (!note || still())
    }
}

impl<'a> Lines<'a> {
    pub(crate) fn of(body: &'a str) -> Self {
        let mut from = 0;
        let each = body.split_inclusive('\n').map(|whole| {
            let said = whole.strip_suffix('\n').unwrap_or(whole);
            let said = match said.len() < whole.len() {
                true => said.strip_suffix('\r').unwrap_or(said),
                false => said,
            };
            let line = Line {
                from,
                said,
                ending: &whole[said.len()..],
            };
            from += whole.len();
            line
        });
        Self {
            each: each.collect(),
            body,
        }
    }

    pub(crate) fn body(&self) -> &'a str {
        self.body
    }

    pub(crate) fn count(&self) -> usize {
        self.each.len()
    }

    /// Where that line begins, or the end of the document past the last one.
    pub(crate) fn begins(&self, line: usize) -> usize {
        self.each.get(line).map_or(self.body.len(), |one| one.from)
    }

    /// Where the words of that line end, before its line ending.
    pub(crate) fn ends(&self, line: usize) -> usize {
        self.each[line].end()
    }

    pub(crate) fn worded_from(&self, line: usize) -> Option<usize> {
        (line..self.count()).find(|one| !self.each[*one].is_blank())
    }

    pub(crate) fn last_worded(&self, at: Range<usize>) -> Option<usize> {
        at.rev().find(|one| !self.each[*one].is_blank())
    }

    /// Those lines as they are written, but for the end of the last one.
    pub(crate) fn said(&self, at: &Range<usize>) -> &'a str {
        match (self.each.get(at.start), at.is_empty()) {
            (Some(first), false) => &self.body[first.from..self.each[at.end - 1].end()],
            _ => "",
        }
    }

    // How the lines there end, which may not be how the others of the document do.
    pub(crate) fn ending(&self, at: usize) -> &'a str {
        // The last line may have none, and then it is the one before it that tells.
        (0..=at)
            .rev()
            .filter_map(|one| self.each.get(one))
            .map(|one| one.ending)
            .find(|one| !one.is_empty())
            .unwrap_or("\n")
    }

    fn around(&self, at: &Range<usize>) -> Around<'a> {
        let has_words = |one: &usize| !self.each[*one].is_blank();
        let (from, to) = match (at.clone().find(has_words), at.clone().rfind(has_words)) {
            (Some(first), Some(last)) => (self.each[first].from, self.each[last].end()),
            _ => {
                let from = (0..at.start).rfind(has_words);
                let from = from.map_or(0, |one| self.each[one].end());
                (from, from)
            }
        };
        let last = (0..at.end).rfind(|one| self.each[*one].end() <= from && has_words(one));
        let next =
            (at.start..self.each.len()).find(|one| self.each[*one].from >= to && has_words(one));
        let before = last.map_or(0, |one| self.each[one].end());
        let after = next.map_or(self.body.len(), |one| self.each[one].from);
        Around {
            before: &self.body[..before],
            above: &self.body[before..from],
            below: &self.body[to..after],
            after: &self.body[after..],
        }
    }

    /// The document with those words there and then those notes. `top` is where the words of the entry begin.
    fn with(
        &self,
        (by, note): (By, bool),
        at: Range<usize>,
        top: usize,
        will: &str,
        notes: &str,
    ) -> Result<String, Unchanged> {
        let ending = self.ending(at.start);
        let apart = ending.repeat(2);
        let around = self.around(&at);
        let was_none = self.each[at.clone()].iter().all(Line::is_blank);
        let own_heading = !was_none && at.start == top;
        let above = match was_none && !around.before.is_empty() {
            true => &apart,
            false => around.above,
        };
        let apart_above = !(around.before.is_empty() || own_heading || parts(above));
        let apart_below =
            !parts(around.below) && (!around.after.is_empty() || is_odd(around.below));
        let above = [above.to_owned(), format!("{above}{ending}")];
        let below = [around.below.to_owned(), format!("{ending}{}", around.below)];
        let between = match will.is_empty() || notes.is_empty() {
            true => "",
            false => &apart,
        };
        let was = around.before.len() + around.above.len()
            ..self.body.len() - around.after.len() - around.below.len();
        let others = Others::of(self.body, by, &was);
        let rest = match around.after.is_empty() {
            true => Vec::new(),
            false => after_line(
                self.body,
                line_of(self.body, self.body.len() - around.after.len()),
            ),
        };
        // Right against what is around it, as it was, unless they would then be read as one.
        let ways = [(0, 0), (0, 1), (1, 0), (1, 1)];
        ways.into_iter()
            .filter(|(up, down)| (*up == 0 || apart_above) && (*down == 0 || apart_below))
            .filter(|(_, down)| !(was_none && apart_below && *down == 0))
            .find_map(|(up, down)| {
                let start = around.before.len() + above[up].len();
                let from = [around.before, &above[up], will, between].concat();
                let to = [from.as_str(), notes, &below[down]].concat();
                let whole = [to.as_str(), around.after].concat();
                let rest_stays = ends_so(&after_line(&whole, line_of(&whole, to.len())), &rest);
                let notes_stay = notes.is_empty()
                    || after_line(&whole, line_of(&whole, from.len()))
                        .starts_with(&after_line(notes, 0));
                let its = start..from.len() + notes.len();
                (rest_stays && notes_stay && others.stand(&whole, &its, note)).then_some(whole)
            })
            .ok_or(Unchanged::Breaks)
    }

    pub(crate) fn without(&self, at: &Range<usize>) -> String {
        let around = self.around(at);
        let ending = self.ending(at.start);
        let apart = |gap: &str| match parts(gap) || !is_odd(gap) {
            true => gap.to_owned(),
            false => [ending, gap].concat(),
        };
        let gap = match (around.before.is_empty(), around.after.is_empty()) {
            (true, false) => around.above.to_owned(),
            (_, true) => apart(around.below),
            _ if parts(around.above) => around.above.to_owned(),
            _ if parts(around.below) => around.below.to_owned(),
            _ => [around.above, ending].concat(),
        };
        [around.before, &gap, around.after].concat()
    }
}

fn line_of(body: &str, at: usize) -> usize {
    body[..at].matches('\n').count()
}

#[cfg(test)]
#[path = "entries_changed_test.rs"]
mod tests;

#[cfg(test)]
#[path = "entries_attack_test.rs"]
pub(crate) mod attack;
