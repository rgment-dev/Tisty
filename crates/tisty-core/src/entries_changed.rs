use std::ops::Range;

use tisty_markdown::Kind;

use crate::diary::{blank_free, trailed};
use crate::diary_day::kept_in_the_day;
use crate::entries::{By, Entry, Piece, PieceKind, entries};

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
    let said = to.text.map(|said| match by {
        By::Days => kept_in_the_day(said.trim()),
        By::Notes | By::Headings => said.trim_end().trim_matches(['\r', '\n']).to_owned(),
    });
    if let Some(note) = piece.filter(|one| one.kind == PieceKind::Note) {
        let will = noted_as(&lines, note, said.as_deref(), to)?;
        return lines.with(note.lines.clone(), entry.words, &will, "");
    }
    let said = match (to.hue, said) {
        (Some(_), _) => return Err(Unchanged::NotANote),
        (None, Some(said)) if said.trim().is_empty() => return Err(Unchanged::NotANote),
        (None, Some(said)) => said,
        (None, None) => return Ok(body.to_owned()),
    };
    let place = piece.map_or(entry.words..entry.lines.end, |one| one.lines.clone());
    let ending = lines.ending(place.start);
    let notes = piece.map_or_else(|| its_notes(entry, &lines, ending), |_| String::new());
    lines.with(place, entry.words, &ended(&said, ending), &notes)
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

fn found(all: &[Entry], at: At) -> Result<(&Entry, Option<&Piece>), Unchanged> {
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
struct Lines<'a> {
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

fn parts(gap: &str) -> bool {
    gap.matches('\n').count() > 1
}

impl<'a> Lines<'a> {
    fn of(body: &'a str) -> Self {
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

    /// Those lines as they are written, but for the end of the last one.
    fn said(&self, at: &Range<usize>) -> &'a str {
        match (self.each.get(at.start), at.is_empty()) {
            (Some(first), false) => &self.body[first.from..self.each[at.end - 1].end()],
            _ => "",
        }
    }

    // How the lines there end, which may not be how the others of the document do.
    fn ending(&self, at: usize) -> &'a str {
        let near = [Some(at), at.checked_sub(1)];
        near.into_iter()
            .flatten()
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
        let above = match around.before.is_empty() || own_heading || parts(around.above) {
            true => around.above,
            false => &apart,
        };
        let below = match was_none && around.after.is_empty() {
            true => self.trailing(),
            false => around.below,
        };
        let between = if will.is_empty() || notes.is_empty() {
            ""
        } else {
            &apart
        };
        let rest = match around.after.is_empty() {
            true => Vec::new(),
            false => after_line(
                self.body,
                line_of(self.body, self.body.len() - around.after.len()),
            ),
        };
        let stands = |below: &str| {
            let from = [around.before, above, will, between].concat();
            let to = [from.as_str(), notes, below].concat();
            let whole = [to.as_str(), around.after].concat();
            let rest_stays =
                rest.is_empty() || rest == after_line(&whole, line_of(&whole, to.len()));
            let notes_stay = notes.is_empty()
                || after_line(&whole, line_of(&whole, from.len()))
                    .starts_with(&after_line(notes, 0));
            (rest_stays && notes_stay).then_some(whole)
        };
        let needs = !around.after.is_empty() && !parts(below);
        // Written right against what follows, as it was, unless the words would then be read as one with it.
        let glued = (!needs || !was_none).then(|| stands(below)).flatten();
        glued
            .or_else(|| needs.then(|| stands(&apart)).flatten())
            .ok_or(Unchanged::Breaks)
    }

    fn trailing(&self) -> &'a str {
        let last = self.each.iter().rfind(|one| !one.is_blank());
        &self.body[last.map_or(0, Line::end)..]
    }

    fn without(&self, at: &Range<usize>) -> String {
        let around = self.around(at);
        let apart = self.ending(at.start).repeat(2);
        let gap = match (around.before.is_empty(), around.after.is_empty()) {
            (true, false) => around.above,
            (_, true) => around.below,
            _ if parts(around.above) => around.above,
            _ if parts(around.below) => around.below,
            _ => &apart,
        };
        [around.before, gap, around.after].concat()
    }
}

fn line_of(body: &str, at: usize) -> usize {
    body[..at].matches('\n').count()
}

#[cfg(test)]
#[path = "entries_changed_test.rs"]
mod tests;
