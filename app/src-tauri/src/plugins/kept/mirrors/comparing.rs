//! What the file of something that waits in a mirror says, for the plugin that was told of it to compare.

use std::sync::Mutex;

use tisty_core::api::sharing::veiled::{Seal, Stopped};
use tisty_core::api::syncing::mirror::{
    self, Due, Foreseen, Side, foresee, read_as, still, unsigned,
};
use tisty_plugin::calls::{Fault, Refused};

use crate::Session;
use crate::plugins::kept::mirrors::here::{Ground, named};
use crate::plugins::kept::mirrors::list::{self, Looked};
use crate::plugins::kept::mirrors::{DOCS, Mirrored, clashes, keys};
use crate::plugins::kept::placed::standing::on_this_computer;
use crate::plugins::kept::placed::within;

/// What its document would say with the words of the file, covered by the rule of a file. Nothing of the document goes with
/// them unless the plugin `reads` it.
pub(crate) fn waiting(
    session: &Mutex<Session>,
    plugin: &dyn Mirrored,
    review: &str,
    (reads, stopped): (&dyn Fn(&str) -> bool, Stopped<'_>),
) -> Result<String, Fault> {
    let looked = Looked::of(session);
    clashes::told_of(&looked, plugin, review)?;
    let others = looked.others(plugin.id());
    let says = on_this_computer(|on| {
        let book = looked.book()?;
        let ground = Ground::asked_by(on, &looked.paths, (plugin, &others), named(&looked.state));
        let laid = ground.laid(&looked.state, &looked.here, &book);
        // As its list judges it, where who may not read documents is told of its own things by themselves.
        let own = (!plugin.holds(DOCS))
            .then(|| list::alone(&looked, &ground, (&book, &laid), &plugin.whose()));
        let views = own.into_iter().chain([(book, laid)]).collect::<Vec<_>>();
        let found = views.iter().find_map(|(book, laid)| {
            let things: Vec<_> = laid.due.iter().map(Due::thing).collect();
            let seen = foresee(&looked.home(), book, &things);
            let mut all = things.into_iter().zip(seen);
            all.find(|(one, seen)| clashes::name(one.from, seen) == review)
        });
        let (one, seen) = &found.ok_or(Refused::Changed)?;
        let of = unsigned(one.from);
        if !of.is_some_and(|(by, _, place)| ground.reads(&by, place, &one.at)) {
            return Err(Refused::Missing);
        }
        if !brings(seen, ground.keys().told_nothing(review)) {
            return Err(Refused::Unfit);
        }
        let bytes = still(one, seen).map_err(|_| Refused::Changed)?;
        let name = one.at.file_name().unwrap_or_default().to_string_lossy();
        let (covered, _) = within::covered(&name, &bytes, &Seal::new([0; 32], ""), stopped)?;
        let kept = one.doc.parse().ok();
        let kept = kept.and_then(|id| looked.state.docs.get(&id));
        // One that is not there yet, or that the plugin keeps itself, is nobody else's.
        let may = kept.is_none_or(|kept| reads(&kept.file));
        Ok(read_as(one, may.then_some(one.words), &covered).unwrap_or(covered))
    });
    Ok(says.ok_or(Refused::Failed)??)
}

/// Whether what waits is for the file to come in, whole, or for the person to choose between both.
fn brings(seen: &Foreseen, keys_in: bool) -> bool {
    let comes = mirror::waits(seen) && seen.keeps == Some(Side::File);
    let keys = keys::waits(seen) && keys_in;
    seen.part.is_none() && (clashes::waits(seen) || comes || keys)
}

#[cfg(test)]
#[path = "comparing_test.rs"]
mod tests;
