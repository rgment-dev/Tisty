use serde_json::{Value, json};
use tisty_core::model::StepId;

use super::{DIGEST_SHOWN_UP_TO, LATEST_NOTE_AT_MOST, NOTES_TO_COMPACT, PAGE_WHOLE_UP_TO, clipped};
use crate::mcp::kept::parting::WHOLE_UP_TO;
use tisty_core::api::documents::docs;
use tisty_core::api::tasks::assistant_notes;

pub(in crate::mcp) struct Page {
    pub(in crate::mcp) file: String,
    pub(in crate::mcp) body: String,
    pub(in crate::mcp) boxed: Vec<StepId>,
    outlined: bool,
    notes: Notes,
}

/// What the assistant's notes on a page add beside it: the digest that opens them, the latest
/// one, and whether they ask to be compacted.
pub(in crate::mcp) struct Notes {
    digest: Option<(String, bool)>,
    latest: Option<(String, bool)>,
    held: usize,
    yours: bool,
    latest_most: usize,
    file: String,
    by: std::collections::BTreeMap<String, usize>,
    in_parts: bool,
}

impl Notes {
    /// `apart` is whether the page's own body stays out of the answer, so its notes are told beside it.
    pub(in crate::mcp) fn of(
        file: &str,
        body: &str,
        apart: bool,
        yours: bool,
        digest: Option<String>,
        (digest_most, latest_most): (usize, usize),
        mask: impl Fn(&str) -> String,
    ) -> Self {
        let notes = assistant_notes::section(body);
        let held = notes.map_or(0, |words| words.trim().chars().count());
        let mut by = std::collections::BTreeMap::new();
        notes
            .map(assistant_notes::signed)
            .unwrap_or_default()
            .into_iter()
            .for_each(|hand| *by.entry(hand).or_default() += 1);
        let shown = notes.filter(|_| apart);
        let heading = digest.filter(|said| {
            !said.trim().is_empty()
                && shown.is_some_and(|words| words.trim_start().starts_with(said.trim()))
        });
        let latest = shown
            .and_then(assistant_notes::latest)
            .filter(|one| heading.as_deref().is_none_or(|said| said.trim() != *one))
            .map(|one| clipped(&mask(one), latest_most));
        Self {
            digest: heading.map(|said| clipped(&mask(said.trim()), digest_most)),
            latest,
            held,
            yours,
            latest_most,
            file: file.to_string(),
            by,
            in_parts: body.chars().count() > WHOLE_UP_TO,
        }
    }

    fn wants_compacting(&self) -> bool {
        self.yours && self.held > NOTES_TO_COMPACT
    }

    pub(in crate::mcp) fn without_latest(mut self) -> Self {
        self.latest = None;
        self
    }

    pub(in crate::mcp) fn structured(&self, kept: &mut Value) {
        if let Some((said, cut)) = &self.digest {
            kept["digest"] = json!(said);
            if *cut {
                kept["digest_cut"] = json!(true);
            }
        }
        if let Some((said, _)) = &self.latest {
            kept["latest_note"] = json!(said);
        }
        if self.wants_compacting() {
            kept["notes_to_compact"] = json!(self.held);
            kept["notes_by"] = json!(self.by);
        }
    }

    pub(in crate::mcp) fn told(&self) -> String {
        let mut told = String::new();
        if let Some((said, cut)) = &self.digest {
            told.push_str("\n\nThe digest that opens the assistant's notes:\n");
            told.push_str(said);
            if *cut {
                told.push_str("\n(cut; the section brings it whole)");
            }
        }
        if let Some((said, cut)) = &self.latest {
            told.push_str("\n\nThe latest of the assistant's notes on it:\n");
            told.push_str(said);
            if *cut {
                told.push_str(&format!(
                    "\n(cut at {} characters; the section brings it whole)",
                    self.latest_most
                ));
            }
        }
        if self.wants_compacting() {
            let entries: usize = self.by.values().sum();
            let hands = match entries {
                0 => String::new(),
                _ => format!(
                    " in {entries} dated entries ({})",
                    self.by
                        .iter()
                        .map(|(hand, count)| format!("{count} by {hand}"))
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
            };
            let parts = match self.in_parts {
                true => ", in parts by `chars` and each `cursor` with its `print`",
                false => "",
            };
            told.push_str(&format!(
                "\n\nThe assistant's notes on it hold {} characters{hands}: compact them when you leave off, as `workspace_help` (`kind: \
                 \"rules\"`, `topic: \"tasks/page\"`) says. A digest writes over all of them, so \
                 it waits until `workspace_read` with `doc` {:?} brought the page whole{parts}.",
                self.held, self.file
            ));
        }
        told
    }
}

impl Page {
    /// `digest` is what the last digest wrote, as kept on this machine to undo it.
    pub(in crate::mcp) fn new(
        file: String,
        body: String,
        boxed: Vec<StepId>,
        yours: bool,
        digest: Option<String>,
    ) -> Self {
        let outlined = body.chars().count() > PAGE_WHOLE_UP_TO;
        let notes = Notes::of(
            &file,
            &body,
            outlined,
            yours,
            digest,
            (DIGEST_SHOWN_UP_TO, LATEST_NOTE_AT_MOST),
            str::to_string,
        );
        Self {
            file,
            body,
            boxed,
            outlined,
            notes,
        }
    }

    /// The page as the answer shows it whole, so what it holds need not be said again beside it.
    pub(in crate::mcp) fn whole(&self) -> Option<&Self> {
        (!self.outlined).then_some(self)
    }

    pub(in crate::mcp) fn structured(&self) -> Value {
        let mut kept = match self.outlined {
            false => json!({ "file": self.file, "body": self.body }),
            true => json!({
                "file": self.file,
                "whole": false,
                "outline": docs::outlined(&self.body),
            }),
        };
        self.notes.structured(&mut kept);
        kept
    }

    pub(in crate::mcp) fn told(&self) -> String {
        let mut told = match self.outlined {
            false => format!("\n\nIts page:\n{}", self.body.trim_end()),
            true => format!(
                "\n\nIts page holds {} characters, so here are its sections rather than the whole \
                 of it: `workspace_read` with `doc` {:?} and a `section` brings one.\n{}",
                self.body.chars().count(),
                self.file,
                docs::outlined(&self.body)
                    .iter()
                    .map(|one| serde_json::to_string(one).unwrap_or_default())
                    .collect::<Vec<_>>()
                    .join("\n")
            ),
        };
        told.push_str(&self.notes.told());
        told
    }
}
