use std::collections::BTreeMap;

use tisty_core::api::documents::history::{self, Side as LineSide};
use tisty_core::api::mcp::agent::{veiled_text, veils_in};
use tisty_core::api::sharing::veiled::{Hides, Seal, holds_a_mark, unnumbered, veiled};
use tisty_plugin::calls::docs::LONGEST_BODY;
use tisty_plugin::calls::history::{Compared, Difference, LineChange};
use tisty_plugin::calls::{Fault, Refused};

/// What is compared: something Tisty keeps, words the plugin brought, or a file outside or a proposal.
pub(super) enum Side {
    Kept(String),
    Loose(String),
    File(Told),
    /// What a file outside would make its document say, covered as the file is.
    Brought(String),
}

/// What a file outside says, or said, with every password and key under a mark.
#[derive(Debug)]
pub(super) struct Told {
    pub covered: String,
    /// How many marks it has.
    pub veiled: u32,
    /// Names what it says, and nobody works out from it what is covered.
    pub print: String,
}

/// Some covered words, with which of their lines are. The marks go by their place, so without their number one more of
/// them leaves the lines after it as they were.
fn without_numbers(text: &str) -> (String, BTreeMap<String, String>) {
    let marked = text.lines().filter(|line| holds_a_mark(line));
    let veils = marked.map(unnumbered).map(|one| (one.clone(), one));
    (unnumbered(text), veils.collect())
}

/// What a document says or said, with what it hides covered before it is told apart from anything: a line that moves for
/// what is under its mark would say whether it was guessed. Next to a file outside, it is covered as the file is.
fn as_covered(kept: &str, outside: bool) -> (String, BTreeMap<String, String>) {
    let first = match outside {
        true => veiled(kept, Hides::Known, &Seal::new([0; 32], "")).text,
        false => kept.to_owned(),
    };
    let (text, mut veils) = without_numbers(&first);
    let more = veils_in(&text).into_values();
    veils.extend(more.map(|one| (one.clone(), one)));
    (veiled_text(&text), veils)
}

pub(super) fn differences(was: Side, now: Side, from: usize) -> Result<Compared, Fault> {
    let (was, now, veils) = match (was, now) {
        (Side::Loose(was), Side::Loose(now)) => (was, now, BTreeMap::new()),
        (was, now) => {
            let outside = [&was, &now]
                .iter()
                .any(|one| matches!(one, Side::File(_) | Side::Brought(_)));
            let side = |one| match one {
                Side::Kept(kept) | Side::Brought(kept) => as_covered(&kept, outside),
                Side::File(told) => without_numbers(&told.covered),
                Side::Loose(text) => (unnumbered(&text), BTreeMap::new()),
            };
            let ((was, mut veils), (now, more)) = (side(was), side(now));
            veils.extend(more);
            (was, now, veils)
        }
    };
    let lines = history::by_lines(was.as_bytes(), now.as_bytes());
    let mut out = Compared {
        items: Vec::new(),
        endings: lines.untold,
        cut: lines.cut,
        veiled: 0,
        next: None,
    };
    let (mut at_was, mut at_now, mut room) = (0_u32, 0_u32, LONGEST_BODY);
    for (at, line) in lines.lines.iter().enumerate() {
        let change = match line.side {
            LineSide::Same => LineChange::Same,
            LineSide::Gone => LineChange::Removed,
            LineSide::Came => LineChange::Added,
        };
        let gap = lines.left_out.filter(|gap| gap.after == at);
        if let Some(gap) = gap {
            at_was += u32::try_from(gap.gone).unwrap_or(u32::MAX);
            at_now += u32::try_from(gap.came).unwrap_or(u32::MAX);
        }
        at_was += u32::from(change != LineChange::Added);
        at_now += u32::from(change != LineChange::Removed);
        if at < from {
            continue;
        }
        let veil = veils.get(&line.text);
        let text = veil.unwrap_or(&line.text);
        let long = text.chars().count() + 1;
        if long > LONGEST_BODY {
            return Err(Refused::TooBig.into());
        }
        if long > room {
            out.next = Some(at.to_string());
            break;
        }
        room -= long;
        out.veiled += u32::from(veil.is_some());
        let run = out.items.last_mut();
        match run.filter(|run| run.change == change && gap.is_none()) {
            Some(run) => {
                run.text.push('\n');
                run.text.push_str(text);
            }
            None => out.items.push(Difference {
                change,
                text: text.clone(),
                was: (change != LineChange::Added).then_some(at_was),
                now: (change != LineChange::Removed).then_some(at_now),
            }),
        }
    }
    Ok(out)
}
