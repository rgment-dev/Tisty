mod asked;
mod choosing;
mod page;

use crate::mcp::kept::note_size::NOTE_AT_MOST;
use crate::mcp::kept::page_notes::DIGEST_AT_MOST;
use crate::mcp::kept::parting::WHOLE_UP_TO;
pub(in crate::mcp) use asked::{Asked, budget, widened};
pub(in crate::mcp) use choosing::{Label, Window, weight, window};
pub(in crate::mcp) use page::{Notes, Page};

const NOTES_SHOWN: usize = 10;
const NOTES_AT_LEAST: usize = 3;
const JOURNAL_SHOWN_UP_TO: usize = 3_000;
const NOTE_CLIPPED_AT: usize = 1_000;
// Asked by count, a note comes as whole as `note` lets one be written.
const NOTE_ASKED_UP_TO: usize = NOTE_AT_MOST;
// Asked by count, the notes come whole and newest first up to this much; the older ones are named by id.
const NOTES_ASKED_AT_MOST: usize = 40_000;
// Asked all, they come whole up to the length a document reads whole; past it, one line each.
const NOTES_WHOLE_UP_TO: usize = WHOLE_UP_TO;
// `chars` raises what a task read holds up to this much.
pub(in crate::mcp) const ASKED_AT_MOST: usize = 40_000;
// A note's first line, as an outline or a replaced note names it.
const OUTLINE_LINE_UP_TO: usize = 120;
// What naming one note costs beside its words: its date, id, hand and step.
const NOTE_NAMED_IN: usize = 80;
// And on its outline line, its size too.
const OUTLINED_IN: usize = 30;
const PAST_CAP_NAMED: usize = 100;
// A task's page is read at every pickup, so it comes whole only while it is short.
const PAGE_WHOLE_UP_TO: usize = 4_000;
pub(in crate::mcp) const NOTES_TO_COMPACT: usize = 8_000;
const LATEST_NOTE_AT_MOST: usize = 3_000;
// The digest is the task's state, so it arrives whole, with room for its signature.
pub(in crate::mcp) const DIGEST_SHOWN_UP_TO: usize = DIGEST_AT_MOST + 200;

pub(in crate::mcp) fn clipped(said: &str, most: usize) -> (String, bool) {
    match said.chars().count() > most {
        true => (
            format!("{}…", said.chars().take(most).collect::<String>()),
            true,
        ),
        false => (said.to_string(), false),
    }
}
