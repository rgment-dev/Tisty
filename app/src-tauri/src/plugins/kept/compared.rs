//! Two texts set side by side for the person, covered as each of them is whole.
use std::collections::BTreeMap;

use serde::Serialize;
use tisty_core::api::documents::history::{LINES_AT_MOST, Side, between, by_lines};
use tisty_core::api::mcp::agent::veils_in;

use crate::answers::agents_sync::Line;
use crate::plugins::kept::plain::plain_to_see;

/// What stays around a change is shown with it only while it is not a book.
const LINES_SHOWN: usize = 3 * LINES_AT_MOST;

/// All of what changes, one way or the other: the yes is only for words the person had in front.
#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Looked {
    /// Side by side, line by line, with what stays as it is around them.
    pub(crate) lines: Vec<Line>,
    pub(crate) only_endings: bool,
    /// The lines end another way too, beside what changes in them.
    endings: bool,
    /// What goes and what comes, each whole, where they are too many lines to set side by side.
    pub(crate) long: Option<Long>,
    #[serde(skip)]
    veiled: bool,
}

impl Looked {
    pub(crate) fn veiled(&self) -> bool {
        self.veiled
    }

    pub(crate) fn is_long(&self) -> bool {
        self.long.is_some()
    }

    /// With all of a text where nothing in it changes.
    pub(crate) fn whole(self, text: &str, bared: bool) -> Self {
        let all = looked("", text, bared);
        let stays = |line: Line| Line {
            side: "same",
            ..line
        };
        Self {
            lines: all.lines.into_iter().map(stays).collect(),
            long: all.long,
            veiled: all.veiled,
            ..self
        }
    }
}

#[derive(Debug, PartialEq, Serialize)]
pub(crate) struct Long {
    pub(crate) goes: String,
    pub(crate) comes: String,
}

/// Compared with nothing covered, so a line whose secret changes is told as one that does.
pub(crate) fn looked(was: &str, will: &str, bared: bool) -> Looked {
    let (was, will) = (plain(was), plain(will));
    let mut veils = veils_in(&was);
    veils.extend(veils_in(&will));
    let mut veiled = false;
    let mut said = |text: String| match veils.get(&text) {
        Some(veil) if !bared => {
            veiled = true;
            veil.clone()
        }
        _ => text,
    };
    let told = by_lines(was.as_bytes(), will.as_bytes());
    let moves = told.gone + told.came > 0;
    let too_many = told.cut || told.lines.len() > LINES_SHOWN;
    let long = (moves && too_many).then(|| {
        let (goes, comes) = between(was.as_bytes(), will.as_bytes());
        let mut whole = |all: Vec<String>| {
            let all: Vec<String> = all.into_iter().map(&mut said).collect();
            all.join("\n")
        };
        Long {
            goes: whole(goes),
            comes: whole(comes),
        }
    });
    let lines = match moves && !too_many {
        true => told.lines,
        false => Vec::new(),
    };
    let lines = lines.into_iter().map(|line| Line {
        side: match line.side {
            Side::Same => "same",
            Side::Gone => "tisty",
            Side::Came => "file",
        },
        text: said(line.text),
    });
    Looked {
        lines: lines.collect(),
        only_endings: !moves && was != will,
        endings: moves && told.untold,
        long,
        veiled,
    }
}

pub(crate) fn plain(text: &str) -> String {
    String::from_utf8_lossy(&plain_to_see(text.as_bytes())).into_owned()
}

/// A piece of some texts, covered as each of them is whole: a line of a key says nothing of it by itself.
pub(crate) fn piece_covered(piece: &str, veils: &BTreeMap<String, String>) -> String {
    let own = veils_in(piece);
    let lines = piece.split('\n').map(|line| {
        let bare = line.strip_suffix('\r').unwrap_or(line);
        let veil = veils.get(bare).or_else(|| own.get(bare));
        veil.map_or(line, String::as_str)
    });
    lines.collect::<Vec<_>>().join("\n")
}

/// The lines of a text as they are shown when it is compared with another.
pub(crate) fn lines_seen(text: &str, with: &str, bared: bool) -> Vec<String> {
    let plain = |text: &str| String::from_utf8_lossy(&plain_to_see(text.as_bytes())).into_owned();
    let (plain, with) = (plain(text), plain(with));
    let veils = match bared {
        true => Default::default(),
        false => {
            let mut veils = veils_in(&with);
            veils.extend(veils_in(&plain));
            veils
        }
    };
    let line = |one: &str| veils.get(one).cloned().unwrap_or_else(|| one.to_owned());
    plain.split('\n').map(line).collect()
}
