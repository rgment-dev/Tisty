//! Words that come from a file outside into a document of the person's.

use std::sync::Mutex;

use tisty_core::api::documents::docs;
use tisty_core::api::documents::history;
use tisty_core::api::syncing::mirror::{Lands, Why};
use tisty_core::event::{DocAdd, Said, Way, Whence};
use tisty_core::model::{DocId, Kept};
use tisty_core::{Op, State};
use tisty_plugin::record::Installed;

use crate::Session;
use crate::answers::laying::held_alone;
use crate::answers::papers::{book_of, named_anew};
use crate::plugins::door::mirrors::StandsNow;
use crate::plugins::kept::mirrors::taking::{takes_in, takes_new};
use crate::viewing::Stirred;

/// Whether the plugin whose mirror it is may have words brought into that document.
pub type May<'a> = &'a dyn Fn(&State, &Installed, &Kept) -> bool;

/// Signed as come through that mirror, which is no one's yes: they go back out there, and nowhere else by themselves.
pub fn brought(
    session: &Mutex<Session>,
    record: &Installed,
    id: DocId,
    (from, may): (&str, May<'_>),
    was: &str,
    will: &str,
) -> Result<Stirred, Why> {
    let (mut now, alone) = held_alone(session).map_err(|_| Why::Moving)?;
    let root = now.paths.docs();
    let kept = (now.state.docs.get(&id))
        .filter(|kept| may(&now.state, record, kept))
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

/// A file that is no document yet, in the folder the person chose. Its words are of nobody Tisty knows, so they are kept
/// as such: they go nowhere else until the person lets them.
pub fn born(
    session: &Mutex<Session>,
    record: &Installed,
    (id, from): (DocId, &str),
    lands: Lands,
    words: &str,
) -> Result<(), Why> {
    let (mut now, _alone) = held_alone(session).map_err(|_| Why::Moving)?;
    let state = &now.state;
    // What came before, or the person deleted meanwhile, does not come again.
    if state.docs.contains_key(&id) || state.trash.contains_key(&id) || state.is_erased(id) {
        return Err(Why::Moving);
    }
    takes_new(&now.paths, state, &StandsNow::of(record), lands, words)?;
    let through = tisty_core::api::mcp::agent::through_plugin(&record.id);
    let by = history::Writer::now(now.paths.data(), Some(through));
    let root = now.paths.docs();
    let made = docs::create_by(&root, &by, &now.config.device_id, words);
    let made = made.map_err(|_| Why::Failed)?;
    let beside = now.state.docs.values();
    let beside = beside.filter(|one| one.page_of.is_none() && one.folder == lands.folder);
    let d = DocAdd {
        file: made.id.clone(),
        order: tisty_core::order::last_of(beside.map(|one| one.order.as_str())),
        said: Some(Said::of(words)),
        folder: lands.folder,
        ..DocAdd::default()
    };
    let whence = Whence::by(Way::Mirror(from.to_owned()));
    now.words_from(whence, |now| now.commit_new(&made.id, Op::DocAdd { id, d }))
        .map_err(|_| Why::Failed)
}
