use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use serde_json::Value;
use tisty_core::State;
use tisty_core::api::documents::attach;
use tisty_core::api::documents::docs::print_of_text;
use tisty_core::api::documents::entries::{self, By, Entry, Piece, PieceKind};
use tisty_markdown::{Doc, Pictures, Stretch};
use tisty_plugin::calls::docs::{
    DocDrawn, DocsDraw, DrawnEntry, LONGEST_PICTURE, MOST_DRAWN, MOST_DRAWN_CHARACTERS,
};
use tisty_plugin::calls::{Fault, Mark, Text};
use tisty_plugin::record::Installed;

use super::{Refused, Words, entries::reached, files, json, read_whole};

const AT_ONCE: usize = 4;
// Of the 30 seconds the call may last, what is left is the window's, for what only it can draw.
const NEW_ENTRIES_WITHIN: Duration = Duration::from_secs(6);
const PICTURES_WITHIN: Duration = Duration::from_secs(14);
// Whoever asks, only so many photos are open at a time: each takes near 100 MB while it is reduced.
static TURN: Mutex<()> = Mutex::new(());

#[derive(Debug)]
pub struct Asked {
    file: String,
    class: &'static str,
    print: String,
    entries: Option<Vec<String>>,
    from: usize,
}

/// Where the pictures of a document lie on this computer.
pub struct Place {
    pub data: PathBuf,
    pub shared: Option<PathBuf>,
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
    let place = words.map(Words::place);
    let by = By::of(asked.class, &whole);
    let sheet = Sheet {
        all: entries::entries(&whole, by),
        by,
        doc: tisty_markdown::read(&whole),
        whole: &whole,
        place: place.as_ref(),
        stopped,
        begun,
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
        // The first one always goes, so whoever asks for the rest never asks for the same twice.
        let html = match items.len() {
            MOST_DRAWN => None,
            1.. if begun.elapsed() > NEW_ENTRIES_WITHIN => None,
            0 => Some(sheet.whatever_fits(&pieces)?),
            _ => sheet.within(&pieces, left)?,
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
    place: Option<&'a Place>,
    stopped: &'a dyn Fn() -> bool,
    begun: Instant,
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

    fn whatever_fits(&self, pieces: &[Named<'_>]) -> Result<String, Fault> {
        let said = self.stretches(pieces);
        let bare = html_of(&said, &Pictures::new()).len();
        let room = MOST_DRAWN_CHARACTERS.saturating_sub(bare);
        Ok(html_of(&said, &self.pictures(&said, room, false)?.0))
    }

    fn within(&self, pieces: &[Named<'_>], left: usize) -> Result<Option<String>, Fault> {
        let said = self.stretches(pieces);
        let bare = html_of(&said, &Pictures::new()).len();
        if bare > left {
            return Ok(None);
        }
        let (pictures, all) = self.pictures(&said, left - bare, true)?;
        Ok(Some(html_of(&said, &pictures)).filter(|html| all && html.len() <= left))
    }

    // Each picture counts as often as it is written, since the page carries it each time.
    fn pictures(
        &self,
        said: &[(String, Stretch<'_>)],
        mut room: usize,
        all_or_none: bool,
    ) -> Result<(Pictures, bool), Fault> {
        let mut found = Pictures::new();
        let mut each: Vec<(&str, usize)> = Vec::new();
        for address in said.iter().flat_map(|(_, one)| one.pictures()) {
            match each.iter_mut().find(|(one, _)| *one == address) {
                Some((_, times)) => *times += 1,
                None => each.push((address, 1)),
            }
        }
        let Some(place) = self.place else {
            return Ok((found, true));
        };
        each.retain(|(address, _)| shown_here(address));
        for some in each.chunks(AT_ONCE) {
            if (self.stopped)() {
                return Err(Refused::Cancelled.into());
            }
            if self.begun.elapsed() > PICTURES_WITHIN {
                return Ok((found, false));
            }
            for ((address, times), drawn) in some.iter().zip(drawn_together(some, place)) {
                let Some(drawn) = drawn else { continue };
                let weight = drawn.len().saturating_mul(*times);
                if weight <= room {
                    room -= weight;
                    found.insert((*address).to_owned(), drawn);
                } else if all_or_none {
                    return Ok((found, false));
                }
            }
        }
        Ok((found, true))
    }
}

fn html_of(said: &[(String, Stretch<'_>)], pictures: &Pictures) -> String {
    said.iter()
        .map(|(id, one)| {
            let html = one.html(pictures);
            format!("<section data-entry=\"{id}\">{html}</section>")
        })
        .collect()
}

// A file of the store that is none of its attachments is never shown, whatever the document names.
fn shown_here(address: &str) -> bool {
    let name = address.split(['#', '?']).next().unwrap_or(address);
    attach::names_an_attachment(address) && (attach::pictured(name) || files::ends_in_heic(name))
}

fn drawn_together(some: &[(&str, usize)], place: &Place) -> Vec<Option<String>> {
    let _mine = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    std::thread::scope(|work| {
        let each: Vec<_> = some
            .iter()
            .map(|(address, _)| {
                work.spawn(move || {
                    let shared = place.shared.as_deref();
                    files::shrunk(address, &place.data, shared, LONGEST_PICTURE)
                        .or_else(|| files::for_the_window(address, &place.data, shared))
                })
            })
            .collect();
        each.into_iter()
            .map(|one| one.join().ok().flatten())
            .collect()
    })
}

#[cfg(test)]
#[path = "plugin_bridge_draw_test.rs"]
mod tests;
