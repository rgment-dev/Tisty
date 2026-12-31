//! A change of one text as the person is shown it before they say yes, whichever call would make it.

use std::path::Path;

use serde::Serialize;
use tisty_core::api::syncing::linked::{self as files, Fault};
use tisty_plugin::calls::{Cause, Refused};

use crate::answers::agent_changes;
use crate::answers::agents_sync::{Line, compared, too_long};
use crate::plugins::kept::plain::plain_to_see;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    tag = "kind"
)]
pub enum Looked {
    /// Nothing on disk would change, so there is nothing to ask.
    Settled,
    Ask {
        ticket: String,
        print: String,
        at: String,
        title: Option<String>,
        does: &'static str,
        lines: Vec<Line>,
        only_endings: bool,
        /// The lines end another way too, beside what changes in them.
        endings: bool,
        /// A side is longer than the lines shown of it.
        cut: bool,
        /// All that would come in, where the comparison could not show it.
        #[serde(skip_serializing_if = "Option::is_none")]
        whole: Option<String>,
        /// A line that carries a secret is shown with a veil over it.
        #[serde(skip_serializing_if = "std::ops::Not::not")]
        veiled: bool,
    },
}

impl Looked {
    /// The same question, with a veil over each line that carries a secret.
    pub fn with_veils(mut self) -> Self {
        if let Self::Ask {
            lines,
            whole,
            veiled,
            ..
        } = &mut self
        {
            (*lines, *veiled) = agent_changes::veiled(std::mem::take(lines));
            if let Some(text) = whole {
                let shown = agent_changes::veiled_text(text);
                *veiled |= shown != *text;
                *text = shown;
            }
        }
        self
    }
}

pub fn asked_for(
    ticket: &str,
    does: &'static str,
    at: &Path,
    title: Option<String>,
    sides: (Option<&[u8]>, Option<&[u8]>),
) -> Result<Looked, Refused> {
    match asked_in_part(ticket, does, at, title, sides) {
        Looked::Ask { cut: true, .. } => Err(Refused::Unfit),
        looked => Ok(looked),
    }
}

/// The same question where Tisty holds or keeps all that is written over: a side too long to show is cut, and says so.
pub fn asked_in_part(
    ticket: &str,
    does: &'static str,
    at: &Path,
    title: Option<String>,
    (was, will): (Option<&[u8]>, Option<&[u8]>),
) -> Looked {
    let removed = will.is_none();
    let at = at.to_string_lossy();
    let print = printed(does, &at, was, will);
    let (was, will) = (was.unwrap_or_default(), will.unwrap_or_default());
    Looked::Ask {
        ticket: ticket.to_owned(),
        print,
        at: at.into_owned(),
        title,
        does,
        only_endings: !removed && was != will && ended_alike(was) == ended_alike(will),
        endings: ends_of(was)
            .zip(ends_of(will))
            .is_some_and(|(was, will)| was != will),
        lines: compared(&plain_to_see(was), &plain_to_see(will)),
        cut: too_long(was) || too_long(will),
        whole: None,
        veiled: false,
    }
}

/// The same question, but what would come in is shown whole, one line after another, when it is too long to compare.
pub fn asked_whole(
    ticket: &str,
    does: &'static str,
    at: &Path,
    title: Option<String>,
    sides: (Option<&[u8]>, Option<&[u8]>),
) -> Looked {
    let will = sides.1.unwrap_or_default();
    let mut looked = asked_in_part(ticket, does, at, title, sides);
    if let Looked::Ask { lines, whole, .. } = &mut looked
        && too_long(will)
    {
        lines.clear();
        *whole = Some(String::from_utf8_lossy(&plain_to_see(will)).into_owned());
    }
    looked
}

fn printed(does: &str, at: &str, was: Option<&[u8]>, will: Option<&[u8]>) -> String {
    let side = |bytes: Option<&[u8]>| bytes.map(files::printed).unwrap_or_default();
    files::printed([does, at, &side(was), &side(will)].join("\0").as_bytes())
}

pub fn refused(why: Fault) -> Refused {
    match why {
        Fault::TooBig => Refused::TooBig,
        Fault::Linked => Refused::For(Cause::Link),
        Fault::Changed => Refused::Changed,
        Fault::NoSuchBackup => Refused::Missing,
        Fault::Io(_) => Refused::Failed,
    }
}

// Whether some line ends in CRLF, and some in LF alone; None for one with no line ended.
fn ends_of(bytes: &[u8]) -> Option<(bool, bool)> {
    let before = |at: usize| at.checked_sub(1).and_then(|one| bytes.get(one));
    let mut ends = (false, false);
    for (at, _) in bytes.iter().enumerate().filter(|(_, byte)| **byte == b'\n') {
        match before(at) {
            Some(b'\r') => ends.0 = true,
            _ => ends.1 = true,
        }
    }
    (ends.0 || ends.1).then_some(ends)
}

// The same words whatever ends their lines, the last one included.
pub fn ended_alike(bytes: &[u8]) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len() + 1);
    for &byte in bytes {
        if byte == b'\n' && out.last() == Some(&b'\r') {
            out.pop();
        }
        out.push(byte);
    }
    if !out.is_empty() && out.last() != Some(&b'\n') {
        out.push(b'\n');
    }
    out
}
