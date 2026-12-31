use std::path::Path;

use jiff::civil::Date;
use serde_json::Value;
use tisty_core::State;
use tisty_core::api::documents::docs::print_of_text;
use tisty_core::api::documents::entries::{self, At, By, Entry, Piece, Reading};
use tisty_core::api::documents::{diary, policy};
use tisty_core::api::links::brainstorm;
use tisty_core::model::Kept;
use tisty_plugin::calls::docs::{
    DocCard, DocEntries, DocEntry, DocPiece, DocRead, DocsGet, DocsListEntries, LONGEST_BODY,
    MOST_ENTRIES, MarkedIdea, PieceKind, cut_at, cut_from,
};
use tisty_plugin::calls::{Fault, Mark, json};
use tisty_plugin::record::Installed;

use super::cards::doc_card;
use super::words::read_whole;
use super::{Refused, Words};
use crate::plugins::door::reach::doc_reached;
use crate::plugins::kept::found::doc_named;

#[derive(Debug)]
pub struct Asked {
    file: String,
    class: &'static str,
    month: Option<(i16, i8)>,
    from: usize,
    lasting: bool,
    #[cfg(tisty_flag = "plugin_api_next")]
    marks: Vec<MarkedIdea>,
}

/// How entries are named to a plugin: by ids that last, or by their place to one made for 1.0.
pub struct Names(Option<Reading>);

impl Names {
    pub fn of(lasting: bool, file: &str, whole: &str, by: By, words: Option<&Words<'_>>) -> Self {
        let words = words.filter(|_| lasting);
        Self(words.and_then(|words| words.entries_named(file, whole, by)))
    }

    fn named(&self, at: At) -> Option<&entries::Named> {
        let read = self.0.as_ref()?;
        // A note is one piece, and that piece goes by the name of the note.
        read.of(at).or_else(|| read.of(At { piece: None, ..at }))
    }

    pub fn name(&self, at: At) -> String {
        match (self.named(at), at.piece) {
            (Some(named), _) => named.id.clone(),
            (None, Some(piece)) => format!("{}.{piece}", at.entry),
            (None, None) => at.entry.to_string(),
        }
    }

    pub fn place(&self, id: &str) -> Option<At> {
        let led = || self.0.as_ref()?.found(id).map(|one| one.at);
        At::read(id).or_else(led)
    }

    #[cfg(tisty_flag = "plugin_api_next")]
    fn print(&self, at: At) -> Option<String> {
        self.named(at).map(|one| one.print.clone())
    }
}

/// The document and its type, when the plugin reaches it.
pub fn reached<'a>(
    state: &'a State,
    record: &Installed,
    id: &str,
) -> Result<(&'a Kept, &'static str), Fault> {
    let kept = doc_named(state, id)
        .filter(|kept| doc_reached(state, record, kept))
        .ok_or(Refused::Missing)?;
    Ok((kept, policy::class_unread(state, kept)))
}

/// A document asked for whole, before any of it is read.
#[derive(Debug)]
pub struct Whole {
    card: DocCard,
    file: String,
    from: usize,
    marks: Vec<MarkedIdea>,
}

pub fn whole_asked(state: &State, record: &Installed, args: &Value) -> Result<Whole, Fault> {
    let DocsGet { id, after } = tisty_plugin::calls::read(args)?;
    let (kept, _) = reached(state, record, id.as_str())?;
    Ok(Whole {
        card: doc_card(state, record, kept),
        file: kept.file.clone(),
        from: after.0.map_or(0, |after| after.0),
        marks: super::marks::all(state, record, kept),
    })
}

pub fn whole_found(asked: Whole, docs: &Path, words: Option<&Words<'_>>) -> Result<DocRead, Fault> {
    let Whole {
        card,
        file,
        from,
        marks,
    } = asked;
    let whole = read_whole(docs, &file, words)?;
    let (body, next) = cut_from(&whole, from);
    let on = match marks.is_empty() {
        true => Vec::new(),
        false => brainstorm::ideas_on(&whole),
    };
    let still = |one: &MarkedIdea| {
        on.iter()
            .any(|idea| idea.heading == one.heading && idea.text == one.text)
    };
    Ok(DocRead {
        card,
        print: (from == 0 && !body.cut).then(|| print_of_text(&whole)),
        body,
        next,
        ideas_flagged: marks.into_iter().filter(still).collect(),
        #[cfg(tisty_flag = "plugin_api_next")]
        fields: super::fields::of(&whole),
        #[cfg(tisty_flag = "plugin_api_next")]
        words_fields: super::fields::in_the_words(&whole),
    })
}

pub fn asked(state: &State, record: &Installed, args: &Value) -> Result<Asked, Fault> {
    let DocsListEntries { id, after } = tisty_plugin::calls::read(args)?;
    let (kept, class) = reached(state, record, id.as_str())?;
    Ok(Asked {
        file: kept.file.clone(),
        class,
        month: diary::month_of(state, kept),
        from: after.0.map_or(0, |after| after.0),
        lasting: record.speaks_next(),
        #[cfg(tisty_flag = "plugin_api_next")]
        marks: super::marks::all(state, record, kept),
    })
}

pub fn found(asked: &Asked, docs: &Path, words: Option<&Words<'_>>) -> Result<Value, Fault> {
    let whole = read_whole(docs, &asked.file, words)?;
    let by = By::of(asked.class, &whole);
    let all = entries::entries(&whole, by);
    let names = Names::of(asked.lasting, &asked.file, &whole, by, words);
    let (items, next) = asked.paged(&all, &names);
    Ok(json(&DocEntries {
        items,
        next,
        print: print_of_text(&whole),
    })?)
}

impl Asked {
    fn dated(&self, day: i8) -> Option<String> {
        let (year, month) = self.month?;
        Date::new(year, month, day).ok().map(|day| day.to_string())
    }

    // The first one always goes, however long, so whoever asks for the rest never asks for the same twice.
    fn paged(&self, all: &[Entry], names: &Names) -> (Vec<DocEntry>, Option<String>) {
        let mut left = LONGEST_BODY;
        let mut items = Vec::new();
        for (nth, entry) in all.iter().enumerate().skip(self.from) {
            let long: usize = entry
                .pieces
                .iter()
                .map(|one| one.text.chars().count())
                .sum();
            if items.len() == MOST_ENTRIES || (long > left && !items.is_empty()) {
                return (items, Some(Mark(nth).to_string()));
            }
            let at = At {
                entry: nth,
                piece: None,
            };
            items.push(DocEntry {
                entry: names.name(at),
                heading: entry.heading.clone(),
                level: entry.level,
                day: entry.day.and_then(|day| self.dated(day)),
                pieces: self.pieces(at, &entry.pieces, names, left),
                #[cfg(tisty_flag = "plugin_api_next")]
                print: names.print(at),
            });
            left = left.saturating_sub(long);
        }
        (items, None)
    }

    fn pieces(&self, of: At, all: &[Piece], names: &Names, mut left: usize) -> Vec<DocPiece> {
        all.iter()
            .enumerate()
            .map(|(nth, one)| {
                let at = At {
                    piece: Some(nth),
                    ..of
                };
                // To one made for 1.0 the title of a note is part of what it says, as it was promised.
                let text = match self.lasting {
                    true => one.apart().1,
                    false => &one.text,
                };
                let text = cut_at(text.to_owned(), left);
                left -= text.text.chars().count();
                DocPiece {
                    entry: names.name(at),
                    kind: match one.kind {
                        entries::PieceKind::Words => PieceKind::Words,
                        entries::PieceKind::Signed => PieceKind::Signed,
                        entries::PieceKind::Note => PieceKind::Note,
                    },
                    text,
                    via: one.via.clone(),
                    at: one.at.clone(),
                    #[cfg(tisty_flag = "plugin_api_next")]
                    print: names.print(at),
                    #[cfg(tisty_flag = "plugin_api_next")]
                    title: one.apart().0.map(str::to_owned),
                    #[cfg(tisty_flag = "plugin_api_next")]
                    hue: one.hue().and_then(hue),
                    #[cfg(tisty_flag = "plugin_api_next")]
                    mark: self.mark(one),
                }
            })
            .collect()
    }

    #[cfg(tisty_flag = "plugin_api_next")]
    fn mark(&self, piece: &Piece) -> Option<tisty_plugin::calls::docs::IdeaMark> {
        let idea = piece.idea.as_ref()?;
        let on = self
            .marks
            .iter()
            .find(|one| one.heading == idea.heading && one.text == idea.text);
        on.map(|one| one.mark.clone())
    }
}

#[cfg(tisty_flag = "plugin_api_next")]
fn hue(said: &str) -> Option<tisty_plugin::calls::docs::NoteHue> {
    serde_json::from_value(Value::from(said)).ok()
}

#[cfg(test)]
#[path = "plugin_bridge_entries_test.rs"]
mod tests;
