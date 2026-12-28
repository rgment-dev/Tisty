use std::path::Path;
use std::time::{Duration, Instant};

use serde_json::Value;
use tisty_core::State;
use tisty_core::api::documents::docs::print_of_text;
use tisty_core::api::documents::entries::{self, By, Entry, Piece, PieceKind};
use tisty_markdown::{Doc, Stretch};
use tisty_plugin::calls::docs::{
    DocDrawn, DocsDraw, DrawnEntry, MOST_DRAWN, MOST_DRAWN_CHARACTERS,
};
use tisty_plugin::calls::{Fault, Mark, Text};
use tisty_plugin::record::Installed;

use super::{Refused, Words, entries::reached, json, read_whole};

// Of the 30 seconds the call may last, what is left is the window's, for what only it can draw.
const NEW_ENTRIES_WITHIN: Duration = Duration::from_secs(6);

#[derive(Debug)]
pub struct Asked {
    file: String,
    class: &'static str,
    print: String,
    entries: Option<Vec<String>>,
    from: usize,
}

pub fn asked(state: &State, record: &Installed, args: &Value) -> Result<Asked, Fault> {
    let DocsDraw {
        id,
        print,
        entries,
        after,
    } = tisty_plugin::calls::read(args)?;
    let (kept, class) = reached(state, record, id.as_str())?;
    let named = |all: tisty_plugin::calls::Few<Text<_>, _>| {
        all.into_iter().map(Text::into_string).collect()
    };
    Ok(Asked {
        file: kept.file.clone(),
        class,
        print,
        entries: entries.0.map(named),
        from: after.0.map_or(0, |after| after.0),
    })
}

pub fn found(
    asked: &Asked,
    docs: &Path,
    words: Option<&Words<'_>>,
    stopped: &dyn Fn() -> bool,
) -> Result<Value, Fault> {
    let begun = Instant::now();
    let whole = read_whole(docs, &asked.file, words)?;
    if print_of_text(&whole) != asked.print {
        return Err(Refused::Changed.into());
    }
    let by = By::of(asked.class, &whole);
    let sheet = Sheet {
        all: entries::entries(&whole, by),
        by,
        doc: tisty_markdown::read(&whole),
        whole: &whole,
    };
    let wanted = match &asked.entries {
        Some(ids) => ids
            .iter()
            .map(|id| sheet.named(id).map(|pieces| (id.clone(), pieces)))
            .collect::<Option<Vec<_>>>()
            .ok_or_else(|| Fault::invalid("entries"))?,
        None => (0..sheet.all.len())
            .map(|nth| (nth.to_string(), sheet.pieces(nth)))
            .collect(),
    };
    let mut items: Vec<DrawnEntry> = Vec::new();
    let mut left = MOST_DRAWN_CHARACTERS;
    let mut next = None;
    for (nth, (entry, pieces)) in wanted.into_iter().enumerate().skip(asked.from) {
        if stopped() {
            return Err(Refused::Cancelled.into());
        }
        // The first one always goes, so whoever asks for the rest never asks for the same twice.
        let html = match items.len() {
            MOST_DRAWN => None,
            1.. if begun.elapsed() > NEW_ENTRIES_WITHIN => None,
            0 => Some(sheet.html(&pieces)),
            _ => Some(sheet.html(&pieces)).filter(|html| html.len() <= left),
        };
        let Some(html) = html else {
            next = Some(Mark(nth).to_string());
            break;
        };
        left = left.saturating_sub(html.len());
        items.push(DrawnEntry { entry, html });
    }
    Ok(json(&DocDrawn { items, next })?)
}

type Named<'a> = (String, &'a Piece);

struct Sheet<'a> {
    whole: &'a str,
    doc: Doc,
    all: Vec<Entry>,
    by: By,
}

impl Sheet<'_> {
    fn pieces(&self, entry: usize) -> Vec<Named<'_>> {
        let pieces = self.all[entry].pieces.iter().enumerate();
        pieces
            .map(|(nth, one)| (format!("{entry}.{nth}"), one))
            .collect()
    }

    fn named(&self, id: &str) -> Option<Vec<Named<'_>>> {
        let (entry, piece) = match id.split_once('.') {
            Some((entry, piece)) => (entry, Some(piece)),
            None => (id, None),
        };
        let nth = (0..self.all.len()).find(|nth| nth.to_string() == entry)?;
        let pieces = self.pieces(nth);
        match piece {
            None => Some(pieces),
            Some(_) => pieces
                .into_iter()
                .find(|(named, _)| named == id)
                .map(|one| vec![one]),
        }
    }

    fn stretches<'a>(&'a self, pieces: &[Named<'a>]) -> Vec<(String, Stretch<'a>)> {
        pieces
            .iter()
            .filter_map(|(id, piece)| {
                let at = entries::bytes(self.whole, &piece.lines);
                let said = Stretch::of(&self.doc, at)?;
                // Among the words of a day a note is told by its paper; on a sheet of notes each plugin gives its own.
                let said = match (self.by, piece.kind) {
                    (By::Notes, PieceKind::Note) => said.unboxed(),
                    _ => said,
                };
                Some((id.clone(), said))
            })
            .collect()
    }

    fn html(&self, pieces: &[Named<'_>]) -> String {
        self.stretches(pieces)
            .iter()
            .map(|(id, one)| format!("<section data-entry=\"{id}\">{}</section>", one.html()))
            .collect()
    }
}

#[cfg(test)]
#[path = "plugin_bridge_draw_test.rs"]
mod tests;
