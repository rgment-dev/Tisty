use std::path::Path;

use jiff::civil::Date;
use serde_json::Value;
use tisty_core::State;
use tisty_core::api::documents::docs::print_of_text;
use tisty_core::api::documents::entries::{self, By, Entry, Piece};
use tisty_core::api::documents::{diary, policy};
use tisty_core::model::Kept;
use tisty_plugin::calls::docs::{
    DocEntries, DocEntry, DocPiece, DocsListEntries, LONGEST_BODY, MOST_ENTRIES, PieceKind,
};
use tisty_plugin::calls::{Fault, Mark};
use tisty_plugin::record::Installed;

use super::{Refused, Words, cut_at, doc_named, doc_reached, json, read_whole};

#[derive(Debug)]
pub struct Asked {
    file: String,
    class: &'static str,
    month: Option<(i16, i8)>,
    from: usize,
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

pub fn asked(state: &State, record: &Installed, args: &Value) -> Result<Asked, Fault> {
    let DocsListEntries { id, after } = tisty_plugin::calls::read(args)?;
    let (kept, class) = reached(state, record, id.as_str())?;
    Ok(Asked {
        file: kept.file.clone(),
        class,
        month: diary::month_of(state, kept),
        from: after.0.map_or(0, |after| after.0),
    })
}

pub fn found(asked: &Asked, docs: &Path, words: Option<&Words<'_>>) -> Result<Value, Fault> {
    let whole = read_whole(docs, &asked.file, words)?;
    let all = entries::entries(&whole, By::of(asked.class, &whole));
    let (items, next) = paged(&all, asked.from, |day| {
        let (year, month) = asked.month?;
        Date::new(year, month, day).ok()
    });
    Ok(json(&DocEntries {
        items,
        next,
        print: print_of_text(&whole),
    })?)
}

// The first one always goes, however long, so whoever asks for the rest never asks for the same twice.
fn paged(
    all: &[Entry],
    from: usize,
    dated: impl Fn(i8) -> Option<Date>,
) -> (Vec<DocEntry>, Option<String>) {
    let mut left = LONGEST_BODY;
    let mut items = Vec::new();
    for (nth, entry) in all.iter().enumerate().skip(from) {
        let long: usize = entry
            .pieces
            .iter()
            .map(|one| one.text.chars().count())
            .sum();
        if items.len() == MOST_ENTRIES || (long > left && !items.is_empty()) {
            return (items, Some(Mark(nth).to_string()));
        }
        items.push(DocEntry {
            entry: nth.to_string(),
            heading: entry.heading.clone(),
            level: entry.level,
            day: entry.day.and_then(&dated).map(|day| day.to_string()),
            pieces: pieces(nth, &entry.pieces, left),
        });
        left = left.saturating_sub(long);
    }
    (items, None)
}

fn pieces(entry: usize, all: &[Piece], mut left: usize) -> Vec<DocPiece> {
    all.iter()
        .enumerate()
        .map(|(nth, one)| {
            let text = cut_at(one.text.clone(), left);
            left -= text.text.chars().count();
            DocPiece {
                entry: format!("{entry}.{nth}"),
                kind: match one.kind {
                    entries::PieceKind::Words => PieceKind::Words,
                    entries::PieceKind::Signed => PieceKind::Signed,
                    entries::PieceKind::Note => PieceKind::Note,
                },
                text,
                via: one.via.clone(),
                at: one.at.clone(),
            }
        })
        .collect()
}

#[cfg(test)]
#[path = "plugin_bridge_entries_test.rs"]
mod tests;
