//! Which words from a file outside a document of the person's may take.

use tisty_core::api::documents::docs::BODY_AT_MOST;
use tisty_core::api::documents::kinds::{self, Rewrite};
use tisty_core::api::documents::places::{Making, Places};
use tisty_core::api::documents::policy;
use tisty_core::api::documents::tongues::TRANSLATION_KEY;
use tisty_core::api::links::brainstorm;
use tisty_core::api::syncing::agents;
use tisty_core::api::syncing::mirror::{Lands, Why};
use tisty_core::api::tasks::task_docs;
use tisty_core::model::Kept;
use tisty_core::{Paths, State};
use tisty_markdown::front;

use super::Mirrored;
use crate::answers::papers::writable;
use crate::plugins::kept::kinds::class_kept;
use crate::plugins::kept::linked_book::linked_to;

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
    plugin: &dyn Mirrored,
    lands: Lands,
    words: &str,
) -> Result<(), Why> {
    let places = Places::read(&paths.docs(), state);
    if !plugin.brings_to(state, lands) || places.may_make(lands.folder, Making::Doc).is_err() {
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
