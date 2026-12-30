use std::ops::Range;

use tisty_markdown::{Kind, front};

use crate::brainstorm;
use crate::diary::{blank_free, trailed};
use crate::diary_day::{cuts, entered, noted};
use crate::event::Idea;
use crate::kinds::{self, Mode};

// The heading a day is written under.
const DAY: u8 = 2;

/// What an entry is in a document: a day, a note, or what goes from a heading to the next one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum By {
    Days,
    Notes,
    Headings,
}

impl By {
    pub fn of(class: &str, body: &str) -> Self {
        match kinds::declared(class).map(|one| one.write.mode) {
            Some(Mode::AppendDated) => Self::Days,
            Some(Mode::AppendEntries) => Self::Notes,
            _ if front::noted(body) => Self::Notes,
            _ => Self::Headings,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PieceKind {
    Words,
    Signed,
    Note,
}

/// Its lines are counted from 0 in the whole document, as those of an [`Entry`] are.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Piece {
    pub kind: PieceKind,
    pub lines: Range<usize>,
    pub text: String,
    pub via: Option<String>,
    pub at: Option<String>,
    /// What a note marked as a quote says, its first line apart from the words under it.
    pub idea: Option<Idea>,
}

impl Piece {
    /// The colour of a note that names one.
    pub fn hue(&self) -> Option<&'static str> {
        let idea = self.idea.as_ref()?;
        tisty_markdown::idea_parts(&idea.heading).hue
    }

    /// The title of a note and its words under it, or all it says when it has none. What its first line
    /// says is its title only when it names no date, colour or side.
    pub fn apart(&self) -> (Option<&str>, &str) {
        let Some(idea) = &self.idea else {
            return (None, &self.text);
        };
        let titled =
            !idea.heading.is_empty() && !tisty_markdown::idea_parts(&idea.heading).says_any();
        (titled.then_some(idea.heading.as_str()), &idea.text)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub heading: Option<String>,
    /// How deep the heading is, from 1 to 6; the one of a note is no heading of the document.
    pub level: Option<u8>,
    pub day: Option<i8>,
    pub lines: Range<usize>,
    /// The line under its heading, where its words begin.
    pub words: usize,
    pub pieces: Vec<Piece>,
}

/// Every line of the document but its front matter, its title and its headings is in one piece, in order.
pub fn entries(body: &str, by: By) -> Vec<Entry> {
    let lines: Vec<&str> = body.lines().collect();
    let shape = shaped(&lines);
    let headed: Vec<Headed> = match by {
        By::Days => cuts(body)
            .into_iter()
            .map(|cut| Headed {
                said: titled(lines[cut.heading]),
                level: Some(DAY),
                day: Some(cut.day),
                lines: cut.heading..cut.end,
                words: cut.heading + 1,
            })
            .collect(),
        By::Notes => brainstorm::spans(body)
            .into_iter()
            .map(|(said, lines)| Headed {
                said,
                level: None,
                day: None,
                words: lines.start,
                lines,
            })
            .collect(),
        By::Headings => {
            let next = shape.headings.iter().skip(1).map(|one| one.lines.start);
            let ends = next.chain(std::iter::once(lines.len()));
            shape
                .headings
                .iter()
                .zip(ends)
                .map(|(one, end)| Headed {
                    said: one.said.clone(),
                    level: Some(one.level),
                    day: None,
                    lines: one.lines.start..end,
                    words: one.lines.end,
                })
                .collect()
        }
    };
    let first = headed.first().map_or(lines.len(), |one| one.lines.start);
    let before = shape.from.min(first)..first;
    let opening = Entry {
        heading: None,
        level: None,
        day: None,
        pieces: pieces(&lines, before.clone(), by),
        words: before.start,
        lines: before,
    };
    let rest = headed.into_iter().map(|one| Entry {
        heading: Some(one.said),
        level: one.level,
        day: one.day,
        pieces: match by {
            By::Notes => vec![note(&lines, trimmed(&lines, one.lines.clone()))],
            _ => pieces(&lines, one.words..one.lines.end, by),
        },
        words: one.words,
        lines: one.lines,
    });
    Some(opening)
        .filter(|one| !one.pieces.is_empty())
        .into_iter()
        .chain(rest)
        .collect()
}

/// Where those lines are in the document as it is written, whatever its lines end with; the last end is left out.
pub fn bytes(body: &str, lines: &Range<usize>) -> Range<usize> {
    let mut at = 0;
    let mut place = body.len()..body.len();
    for (nth, line) in body.split_inclusive('\n').take(lines.end).enumerate() {
        if nth == lines.start {
            place.start = at;
        }
        at += line.len();
        if nth + 1 == lines.end {
            let ending = line.len() - line.trim_end_matches(['\r', '\n']).len();
            place.end = at - ending;
        }
    }
    place
}

struct Headed {
    said: String,
    level: Option<u8>,
    day: Option<i8>,
    lines: Range<usize>,
    /// The line its words start on.
    words: usize,
}

fn titled(line: &str) -> String {
    line.trim_start().trim_start_matches('#').trim().to_owned()
}

struct Shape {
    /// The first line past the front matter and the title.
    from: usize,
    headings: Vec<Heading>,
}

struct Heading {
    said: String,
    level: u8,
    lines: Range<usize>,
}

fn shaped(lines: &[&str]) -> Shape {
    let mut starts = Vec::with_capacity(lines.len());
    let mut at = 0;
    for line in lines {
        starts.push(at);
        at += line.len() + 1;
    }
    let line_of = |byte: usize| starts.partition_point(|one| *one <= byte).saturating_sub(1);
    let doc = tisty_markdown::read(&lines.join("\n"));
    let mut heads = tisty_markdown::outline(&doc).into_iter().peekable();
    let mut shape = Shape {
        from: 0,
        headings: Vec::new(),
    };
    let mut opened = false;
    for block in doc.blocks() {
        let end = line_of(block.at.end.saturating_sub(1).max(block.at.start)) + 1;
        match block.kind {
            Kind::Front => shape.from = end,
            Kind::Heading(1) if !opened => {
                opened = true;
                shape.from = end;
            }
            Kind::Heading(level) => {
                opened = true;
                let start = block.at.start;
                while heads.next_if(|one| one.at.start < start).is_some() {}
                let named = heads.next_if(|one| one.at.start == start);
                let said = named.map(|one| one.said).unwrap_or_default();
                let lines = line_of(start)..end;
                // A lone carriage return parts blocks but not lines, and one line is never in two entries.
                let last = shape.headings.last();
                if last.is_none_or(|last| last.lines.end <= lines.start) {
                    shape.headings.push(Heading { said, level, lines });
                }
            }
            _ => opened = true,
        }
    }
    shape
}

fn trimmed(lines: &[&str], at: Range<usize>) -> Range<usize> {
    let end = at.start + trailed(&lines[at.clone()]).len();
    let start = end - blank_free(&lines[at.start..end]).len();
    start..end
}

fn pieces(lines: &[&str], at: Range<usize>, by: By) -> Vec<Piece> {
    let within = &lines[at.clone()];
    let moved = |one: Range<usize>| at.start + one.start..at.start + one.end;
    let mut stops: Vec<Piece> = noted(within)
        .into_iter()
        .map(|one| note(lines, moved(one)))
        .collect();
    if by == By::Days {
        stops.extend(
            entered(within)
                .into_iter()
                .map(|one| signed(lines, moved(one))),
        );
    }
    stops.sort_by_key(|one| one.lines.start);
    let mut all = Vec::with_capacity(stops.len() * 2 + 1);
    let mut from = at.start;
    for stop in stops {
        all.extend(words(lines, from..stop.lines.start));
        from = stop.lines.end;
        all.push(stop);
    }
    all.extend(words(lines, from..at.end));
    all
}

fn words(lines: &[&str], at: Range<usize>) -> Option<Piece> {
    let at = trimmed(lines, at);
    (!at.is_empty()).then(|| Piece {
        kind: PieceKind::Words,
        text: lines[at.clone()].join("\n"),
        lines: at,
        via: None,
        at: None,
        idea: None,
    })
}

fn signed(lines: &[&str], at: Range<usize>) -> Piece {
    let signature = lines[at.start].trim();
    Piece {
        kind: PieceKind::Signed,
        text: lines[at.clone()].join("\n"),
        via: tisty_markdown::signer(signature).map(str::to_owned),
        at: signature
            .trim_start_matches('*')
            .split_once("**")
            .map(|(when, _)| when.to_owned()),
        idea: None,
        lines: at,
    }
}

fn note(lines: &[&str], at: Range<usize>) -> Piece {
    let said = &lines[at.clone()];
    let idea = brainstorm::idea_of(said);
    let head = tisty_markdown::idea_parts(&idea.heading);
    let quoted = tisty_markdown::idea_words(said[0]).is_some();
    let text = match quoted {
        // What its first line says is its words when it names no date, colour or side, as the page draws it.
        true if !head.says_any() => format!("{}\n{}", idea.heading, idea.text).trim().to_owned(),
        true => idea.text.clone(),
        false => between_colons(&said[1..]),
    };
    Piece {
        kind: PieceKind::Note,
        via: None,
        at: head.when.map(str::to_owned),
        idea: quoted.then_some(idea),
        text,
        lines: at,
    }
}

fn between_colons(lines: &[&str]) -> String {
    let closed = lines.last().is_some_and(|one| one.trim() == ":::");
    let inside = &lines[..lines.len() - usize::from(closed)];
    blank_free(trailed(inside)).join("\n")
}

#[cfg(test)]
#[path = "entries_test.rs"]
mod tests;
