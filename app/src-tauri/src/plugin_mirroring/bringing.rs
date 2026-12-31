//! Words that come from a file outside into a document of the person's.

use std::sync::Mutex;

use tisty_core::api::documents::docs::{self, BODY_AT_MOST};
use tisty_core::api::documents::kinds::{self, Rewrite};
use tisty_core::api::documents::{history, policy};
use tisty_core::api::syncing::agents;
use tisty_core::api::syncing::mirror::Why;
use tisty_core::event::{Way, Whence};
use tisty_core::model::{DocId, Kept};
use tisty_core::{Paths, State};
use tisty_plugin::record::Installed;

use crate::Session;
use crate::answers::laying::held_alone;
use crate::answers::papers::{book_of, named_anew, writable};
use crate::plugin_bridge::{linked_to, words::class_kept};
use crate::plugin_next::mirror::reached;
use crate::viewing::Stirred;

const BACK: &str = "mirror.in";

/// Whether a document takes in these words from a file outside, which its yes does not change: `was` is what it says.
pub fn takes_in(
    paths: &Paths,
    state: &State,
    kept: &Kept,
    (was, will): (&str, &str),
) -> Result<(), Why> {
    let root = paths.docs();
    // Of another hand, being judged whole, or locked by the person: it is not for a file outside to write.
    if agents::owns(&root, state, kept)
        || linked_to(paths, &kept.file)
        || kept.compacted.is_some()
        || writable(state, &kept.file).is_err()
    {
        return Err(Why::Barred);
    }
    if will.len() as u64 > BODY_AT_MOST {
        return Err(Why::TooBig);
    }
    let declared = kinds::declared(policy::class_held(&root, state, kept));
    let another = agents::claimed(was) || agents::claimed(will) || !class_kept(was, will, false);
    match another || declared.is_some_and(|one| one.write.rewrite == Rewrite::No) {
        true => Err(Why::Barred),
        false => Ok(()),
    }
}

/// Signed as come through that mirror, which is no one's yes: they go back out there, and nowhere else by themselves.
pub fn brought(
    session: &Mutex<Session>,
    record: &Installed,
    id: DocId,
    from: &str,
    was: &str,
    will: &str,
) -> Result<Stirred, Why> {
    let (mut now, alone) = held_alone(session).map_err(|_| Why::Moving)?;
    let root = now.paths.docs();
    let kept = (now.state.docs.get(&id))
        .filter(|kept| reached(&now.state, record, kept, BACK))
        .ok_or(Why::Moving)?;
    let file = kept.file.clone();
    let whole = docs::read(&root, &file).map_err(|_| Why::Moving)?;
    if whole != was {
        return Err(Why::Moving);
    }
    takes_in(&now.paths, &now.state, kept, (was, will))?;
    let through = tisty_core::api::mcp::agent::through_plugin(&record.id);
    let by = history::Writer::now(now.paths.data(), Some(through));
    let made = docs::rewrite(&alone, &by, &file, will, &docs::print_of_text(was));
    let Ok(docs::Rewrite::Made { whole, .. }) = made else {
        return Err(Why::Moving);
    };
    let whence = Whence::by(Way::Mirror(from.to_owned()));
    now.words_from(whence, |now| {
        now.corpus.forget(&file);
        let title = docs::titled(&whole);
        let book = book_of(now, &file, &title);
        now.retell(&file, &whole, None);
        named_anew(now, &alone, book, &file, &title);
    });
    Ok(Stirred::of(&file, was, &whole))
}
