//! A document taken out of this computer or let back in, once the mirrors of Agents are what keeps its files.

use std::collections::BTreeSet;
use std::path::Path;

use super::{Change, Desk, Ledger, Left, Refused, Touched, Written};
use crate::Session;
use crate::answers::agents_drop::mirrored::Mirrored;
use crate::plugin_next::mirror::undoing::{Looks, on_this_one};
use crate::wiring::agents as places;

const LOOKS: Looks<'static> = &on_this_one;

/// What goes with those documents, for the person to be shown it.
pub(super) fn told(
    desk: &Desk<'_>,
    mine: &BTreeSet<String>,
    change: &mut Change,
) -> Result<(), Refused> {
    let Some(kept) = Mirrored::of(desk.session, &desk.ledger, mine) else {
        return Ok(());
    };
    let leaving = kept.foreseen(LOOKS).map_err(|_| Refused::Failed)?;
    for (one, place) in leaving.goes() {
        if change.touched.iter().any(|it| it.at == one.at) {
            continue;
        }
        let readers = places::readers_in(desk.homes, place);
        change.touched.push(Touched {
            was: Some(std::fs::read(&one.at).map_err(|_| Refused::Failed)?),
            will: None,
            assistant: readers.first().copied().unwrap_or(place).to_owned(),
            at: one.at.clone(),
        });
    }
    for (one, _) in leaving.changed() {
        change.untouched.push(desk.stays(&one.at, Left::Changed));
    }
    Ok(())
}

/// The documents whose choice for this computer is another one now.
pub(super) struct Choice {
    out: Option<Mirrored>,
    back: Option<Mirrored>,
}

impl Choice {
    pub fn between(session: &Session, here: &str, was: &Ledger) -> Self {
        let now = Ledger::open(session.paths.data(), here);
        let chosen = |out: bool| {
            let all = session.state.docs.values().map(|one| &one.file);
            let other =
                all.filter(|file| was.left(file) != now.left(file) && now.left(file) == out);
            let docs: BTreeSet<String> = other.cloned().collect();
            (!docs.is_empty())
                .then(|| Mirrored::of(session, &now, &docs))
                .flatten()
        };
        Self {
            out: chosen(true),
            back: chosen(false),
        }
    }
}

/// Done with the session free, since a round may have to write in it to end. Its documents stopped or went on already in
/// the older book, so what fails here is told as a file that stayed.
pub(super) fn followed(
    choice: Choice,
    shown: &Change,
    mut done: Written,
) -> Result<Written, Refused> {
    if let Some(kept) = &choice.back {
        kept.back().map_err(|_| Refused::Failed)?;
    }
    if let Some(kept) = &choice.out {
        let goes: Vec<_> = (shown.touched.iter())
            .filter(|one| one.will.is_none())
            .map(|one| &one.at)
            .collect();
        let shown = |one: &Path| goes.iter().any(|at| *at == one);
        let _ = (kept.foreseen(LOOKS))
            .and_then(|leaving| kept.gone(&leaving, &|one| shown(&one.at), LOOKS));
        let stayed = goes.iter().filter(|at| at.exists());
        done.left
            .extend(stayed.map(|at| at.to_string_lossy().into_owned()));
    }
    Ok(done)
}
