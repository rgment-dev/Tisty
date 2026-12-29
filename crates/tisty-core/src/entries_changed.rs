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
}

/// The document with other words in that entry. A whole one keeps its heading and its notes, which go after the words.
pub fn corrected(body: &str, by: By, at: At, said: &str) -> Result<String, Unchanged> {
    let all = entries(body, by);
    let (entry, piece) = found(&all, at)?;
    let lines: Vec<&str> = body.lines().collect();
    let said = match by {
        By::Days => kept_in_the_day(said.trim()),
        By::Notes | By::Headings => said.trim_end().trim_matches(['\r', '\n']).to_owned(),
    };
    let notes = piece.map_or_else(|| its_notes(entry, &lines), |_| Vec::new());
    let (place, will) = match piece {
        Some(piece) if piece.kind == PieceKind::Note => (
            piece.lines.clone(),
            noted_as(&lines[piece.lines.clone()], &said),
        ),
        Some(piece) => (piece.lines.clone(), owned(&said)),
        None => (
            entry.words..entry.lines.end,
            with_notes(owned(&said), &notes),
        ),
    };
    let will: Vec<&str> = will.iter().map(String::as_str).collect();
    let after = place.end;
    let made = put(body, &lines, place, &will);
    let rest = after_line(body, after);
    let rest_stays = rest.is_empty() || rest == after_line(&made.whole, made.after);
    let from = made.put.saturating_sub(notes.len());
    let notes_stay = after_line(&made.whole, from).starts_with(&after_line(&notes.join("\n"), 0));
    match rest_stays && notes_stay {
        true => Ok(made.whole),
        false => Err(Unchanged::Breaks),
    }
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
    let lines: Vec<&str> = body.lines().collect();
    Ok(put(body, &lines, leaving(entry, piece, by), &[]).whole)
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
    let entry = worded(&all, entry)?;
    let lines: Vec<&str> = body.lines().collect();
    let notes = its_notes(entry, &lines);
    let will: Vec<&str> = notes.iter().map(String::as_str).collect();
    Ok(put(body, &lines, entry.words..entry.lines.end, &will).whole)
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

fn owned(said: &str) -> Vec<String> {
    said.lines().map(str::to_owned).collect()
}

fn its_notes(entry: &Entry, lines: &[&str]) -> Vec<String> {
    let mut notes = Vec::new();
    for note in entry
        .pieces
        .iter()
        .filter(|one| one.kind == PieceKind::Note)
    {
        if !notes.is_empty() {
            notes.push(String::new());
        }
        notes.extend(
            lines[note.lines.clone()]
                .iter()
                .map(|one| (*one).to_owned()),
        );
    }
    notes
}

fn with_notes(mut will: Vec<String>, notes: &[String]) -> Vec<String> {
    if !notes.is_empty() {
        will.push(String::new());
        will.extend_from_slice(notes);
    }
    will
}

fn noted_as(was: &[&str], said: &str) -> Vec<String> {
    let first = was[0];
    let Some(head) = tisty_markdown::idea_words(first) else {
        let closed = was[1..].last().is_some_and(|one| one.trim() == ":::");
        // Beside its walls with no blank line between, the words would be read as one paragraph with them.
        let mut will = vec![first.to_owned(), String::new()];
        will.extend(owned(said));
        will.extend(
            closed
                .then(|| [String::new(), ":::".to_owned()])
                .into_iter()
                .flatten(),
        );
        return will;
    };
    // A first line that names no date, colour or side is words of the note, and goes with them.
    let first = match tisty_markdown::idea_parts(head).says_any() {
        true => first,
        false => first.split_inclusive(']').next().unwrap_or(first),
    };
    let quoted = said.lines().map(|line| match line.is_empty() {
        true => ">".to_owned(),
        false => format!("> {line}"),
    });
    std::iter::once(first.to_owned()).chain(quoted).collect()
}

pub(crate) fn unblank<'a, 'b>(lines: &'b [&'a str]) -> &'b [&'a str] {
    blank_free(trailed(lines))
}

struct Put {
    whole: String,
    /// The line past what was put.
    put: usize,
    /// The line where what was after it begins now.
    after: usize,
}

// What stays on each side is parted by one blank line from what is put, and from each other when nothing is.
fn put(body: &str, lines: &[&str], place: Range<usize>, will: &[&str]) -> Put {
    let ending = if body.contains("\r\n") { "\r\n" } else { "\n" };
    let parts = [
        trailed(&lines[..place.start]),
        unblank(will),
        blank_free(&lines[place.end..]),
    ];
    let mut out: Vec<&str> = Vec::with_capacity(lines.len() + will.len());
    let mut put = 0;
    for (nth, part) in parts.into_iter().enumerate() {
        if !out.is_empty() && !part.is_empty() {
            out.push("");
        }
        out.extend(part);
        if nth == 1 {
            put = out.len();
        }
    }
    Put {
        whole: format!("{}{ending}", trailed(&out).join(ending)),
        put,
        after: out.len() - parts[2].len(),
    }
}

#[cfg(test)]
#[path = "entries_changed_test.rs"]
mod tests;
