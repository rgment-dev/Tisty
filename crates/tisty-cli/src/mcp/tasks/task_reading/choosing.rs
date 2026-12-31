use tisty_core::model::{LogEntry, LogId};

use super::{
    Asked, JOURNAL_SHOWN_UP_TO, NOTE_ASKED_UP_TO, NOTE_CLIPPED_AT, NOTE_NAMED_IN,
    NOTES_ASKED_AT_MOST, NOTES_AT_LEAST, NOTES_SHOWN, OUTLINE_LINE_UP_TO, OUTLINED_IN, clipped,
};
use tisty_core::api::tasks::mother;

mod told;

pub(in crate::mcp) struct Shown<'a> {
    one: &'a LogEntry,
    kept: String,
    cut: bool,
    by: Option<String>,
    step: Option<String>,
    key: bool,
    replaced: bool,
}

/// How a note is named beside its words: who wrote it, the step it is on, and whether it is marked.
#[derive(Default)]
pub(in crate::mcp) struct Label {
    pub(in crate::mcp) by: Option<String>,
    pub(in crate::mcp) step: Option<String>,
    pub(in crate::mcp) key: bool,
}

// How the notes a window holds are told.
#[derive(Clone, Copy, PartialEq)]
enum Mode {
    // Unasked: what still holds after the state, each note cut.
    Standing,
    Latest,
    // Every note whole, since together they fit.
    Whole,
    // One line each, since they do not.
    Outline {
        left: usize,
        chars: usize,
        at_most: usize,
    },
    // Whole, in parts from the oldest.
    Part {
        from: usize,
        next: Option<usize>,
        of: usize,
    },
}

pub(in crate::mcp) struct Window<'a> {
    notes: Vec<Shown<'a>>,
    earlier: usize,
    past_cap: Vec<&'a LogEntry>,
    hid: bool,
    mode: Mode,
    stated: bool,
}

/// What these notes weigh as `notes: 0` brings them: each note's words, a replaced one by its
/// first line. The index tells it and the outline repeats it, so both say one number.
pub(in crate::mcp) fn weight(journal: &[&LogEntry]) -> usize {
    let replaced: std::collections::BTreeSet<LogId> =
        journal.iter().filter_map(|one| one.replaces).collect();
    journal
        .iter()
        .map(|one| match replaced.contains(&one.id) {
            true => mother::first_line_of(&one.body)
                .chars()
                .count()
                .min(OUTLINE_LINE_UP_TO),
            false => one.body.chars().count(),
        })
        .sum()
}

pub(in crate::mcp) fn window<'a>(
    journal: &[&'a LogEntry],
    widened: Option<Asked>,
    stated_at: Option<jiff::Timestamp>,
    kept_here: impl Fn(&str) -> String,
    label: impl Fn(&LogEntry) -> Label,
) -> Window<'a> {
    let replaced: std::collections::BTreeSet<LogId> =
        journal.iter().filter_map(|one| one.replaces).collect();
    if let Some(Asked::All { at_most, from }) = widened {
        return all(journal, &replaced, (at_most, from), kept_here, label);
    }
    // Asked by count, the latest; unasked, what still holds after the state.
    let held: Vec<&'a LogEntry> = match widened {
        Some(Asked::Latest(latest)) => {
            journal[journal.len().saturating_sub(latest as usize)..].to_vec()
        }
        _ => {
            let standing: Vec<&'a LogEntry> = journal
                .iter()
                .filter(|one| !replaced.contains(&one.id))
                .filter(|one| stated_at.is_none_or(|at| one.at > at))
                .copied()
                .collect();
            standing[standing.len() - within_the_window(&standing)..].to_vec()
        }
    };
    let mut hid = false;
    let mut notes: Vec<Shown<'a>> = held
        .into_iter()
        .map(|one| {
            let kept = kept_here(&one.body);
            hid |= kept != one.body;
            let (kept, cut) = match widened {
                None => clipped(&kept, NOTE_CLIPPED_AT),
                Some(_) => clipped(&kept, NOTE_ASKED_UP_TO),
            };
            let label = label(one);
            Shown {
                one,
                kept,
                cut,
                by: label.by,
                step: label.step,
                key: label.key,
                replaced: replaced.contains(&one.id),
            }
        })
        .collect();
    let past_cap: Vec<&'a LogEntry> = match widened {
        Some(_) => {
            let kept = within_the_cap(&notes);
            notes
                .drain(..notes.len() - kept)
                .map(|shown| shown.one)
                .collect()
        }
        None => Vec::new(),
    };
    Window {
        earlier: journal.len() - notes.len(),
        notes,
        past_cap,
        hid,
        mode: match widened {
            None => Mode::Standing,
            Some(_) => Mode::Latest,
        },
        stated: stated_at.is_some(),
    }
}

// Every note, as `notes: 0` asks: whole while they fit, else one line each, or whole in parts.
fn all<'a>(
    journal: &[&'a LogEntry],
    replaced: &std::collections::BTreeSet<LogId>,
    (at_most, from): (usize, Option<usize>),
    kept_here: impl Fn(&str) -> String,
    label: impl Fn(&LogEntry) -> Label,
) -> Window<'a> {
    let mut hid = false;
    let mut shown: Vec<Shown<'a>> = journal
        .iter()
        .map(|one| {
            let masked = kept_here(&one.body);
            hid |= masked != one.body;
            let replaced = replaced.contains(&one.id);
            // The note that replaced it tells its words now, so the old ones are not paid twice.
            let (kept, cut) = match replaced {
                true => clipped(&mother::first_line_of(&masked), OUTLINE_LINE_UP_TO),
                false => (masked, false),
            };
            let label = label(one);
            Shown {
                one,
                kept,
                cut,
                by: label.by,
                step: label.step,
                key: label.key,
                replaced,
            }
        })
        .collect();
    let of = shown.len();
    let weighed = |one: &Shown| NOTE_NAMED_IN + one.kept.chars().count();
    let chars = weight(journal);
    let mode = match from {
        None if chars <= at_most => Mode::Whole,
        None => {
            for one in &mut shown {
                let first = mother::first_line_of(&one.kept);
                (one.kept, one.cut) = clipped(&first, OUTLINE_LINE_UP_TO);
            }
            // The newest lines that fit, so a journal of hundreds of notes still answers in one read.
            let mut spent = 0;
            let mut taken = 0;
            for one in shown.iter().rev() {
                let size = weighed(one) + OUTLINED_IN;
                if taken > 0 && spent + size > at_most {
                    break;
                }
                spent += size;
                taken += 1;
            }
            shown.drain(..of - taken);
            Mode::Outline {
                left: of - taken,
                chars,
                at_most,
            }
        }
        Some(from) => {
            let from = from.min(of);
            let mut spent = 0;
            let mut end = from;
            while end < of {
                let size = weighed(&shown[end]);
                if end > from && spent + size > at_most {
                    break;
                }
                spent += size;
                end += 1;
            }
            shown.truncate(end);
            shown.drain(..from);
            Mode::Part {
                from,
                next: (end < of).then_some(end),
                of,
            }
        }
    };
    Window {
        notes: shown,
        earlier: 0,
        past_cap: Vec::new(),
        hid,
        mode,
        stated: false,
    }
}

impl Window<'_> {
    pub(in crate::mcp) fn holds(&self, note: LogId) -> bool {
        !matches!(self.mode, Mode::Outline { .. })
            && self.notes.iter().any(|shown| shown.one.id == note)
    }
}

// How many of the newest notes fit the cap, one at least, so an asked read stays one answer.
fn within_the_cap(notes: &[Shown]) -> usize {
    let mut spent = 0;
    let mut taken = 0;
    for shown in notes.iter().rev() {
        let size = shown.kept.chars().count();
        if taken > 0 && spent + size > NOTES_ASKED_AT_MOST {
            break;
        }
        spent += size;
        taken += 1;
    }
    taken
}

// The window is what a pickup pays for, so it is counted in characters as well as notes.
fn within_the_window(journal: &[&LogEntry]) -> usize {
    let mut spent = 0;
    let mut taken = 0;
    for one in journal.iter().rev().take(NOTES_SHOWN) {
        let size = one.body.chars().count().min(NOTE_CLIPPED_AT);
        if taken >= NOTES_AT_LEAST && spent + size > JOURNAL_SHOWN_UP_TO {
            break;
        }
        spent += size;
        taken += 1;
    }
    taken
}
