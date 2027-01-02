//! Words that come from a file outside into a document of the person's.

use std::sync::Mutex;

use tisty_core::api::documents::docs::{self, BODY_AT_MOST};
use tisty_core::api::documents::kinds::{self, Rewrite};
use tisty_core::api::documents::places::{Making, Places};
use tisty_core::api::documents::tongues::TRANSLATION_KEY;
use tisty_core::api::documents::{history, policy};
use tisty_core::api::links::brainstorm;
use tisty_core::api::syncing::agents;
use tisty_core::api::syncing::mirror::{Lands, Why};
use tisty_core::api::tasks::task_docs;
use tisty_core::event::{DocAdd, Said, Way, Whence};
use tisty_core::model::{DocId, Kept};
use tisty_core::{Op, Paths, State};
use tisty_markdown::front;
use tisty_plugin::record::Installed;

use crate::Session;
use crate::answers::laying::held_alone;
use crate::answers::papers::{book_of, named_anew, writable};
use crate::plugins::door::mirrors::StandsNow;
use crate::plugins::kept::kinds::class_kept;
use crate::plugins::kept::linked_book::linked_to;
use crate::plugins::kept::mirrors::Mirrored;
use crate::viewing::Stirred;

/// Whether the plugin whose mirror it is may have words brought into that document.
pub type May<'a> = &'a dyn Fn(&State, &Installed, &Kept) -> bool;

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

/// What its header ties it to: a task, whose words go with it, or the same document in another language.
pub fn ties(words: &str) -> Vec<front::Field> {
    let ties = [task_docs::KEY, task_docs::WITH_KEY, TRANSLATION_KEY];
    let mut all = front::fields(words);
    all.retain(|one| ties.iter().any(|tie| one.key.eq_ignore_ascii_case(tie)));
    all
}

/// Whether it says nothing that makes it a page of the diary, a sheet of ideas or what some plugin shows as its own.
fn plain(words: &str) -> bool {
    let own = front::diary(words) || front::brainstorm(words) || !front::kinds(words).is_empty();
    !own && brainstorm::ideas(words) == 0
}

/// Whether a file that is no document yet can be made one there, which its yes does not change.
pub fn takes_new(
    paths: &Paths,
    state: &State,
    record: &Installed,
    lands: Lands,
    words: &str,
) -> Result<(), Why> {
    let places = Places::read(&paths.docs(), state);
    if !StandsNow::of(record).brings_to(state, lands)
        || places.may_make(lands.folder, Making::Doc).is_err()
    {
        return Err(Why::Unagreed);
    }
    if words.len() as u64 > BODY_AT_MOST {
        return Err(Why::TooBig);
    }
    match agents::claimed(words) || !plain(words) || !ties(words).is_empty() {
        true => Err(Why::Barred),
        false => Ok(()),
    }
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
    takes_new(&now.paths, state, record, lands, words)?;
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
