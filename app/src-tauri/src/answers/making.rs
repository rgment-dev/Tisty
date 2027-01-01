use tisty_core::Op;
use tisty_core::api::documents::docs::{self, Doc};
use tisty_core::event::{DocAdd, Said};
use tisty_core::model::{DocId, FolderId};
use tisty_core::witness::channel;

use crate::{Answer, Session, blamed, signing};

/// A document to make, and where it goes.
pub(crate) struct Making<'a> {
    /// Chosen before, so what asks for it twice makes it once.
    pub id: DocId,
    pub folder: Option<FolderId>,
    pub page_of: Option<DocId>,
    pub seed: &'a str,
}

impl Making<'_> {
    fn sits_by(&self, folder: Option<FolderId>, page_of: Option<DocId>) -> bool {
        self.page_of == page_of && (page_of.is_some() || self.folder == folder)
    }
}

/// A new document holding `seed`, approved as it is written, last in its place.
pub(crate) fn made_with(
    session: &mut Session,
    folder: Option<FolderId>,
    page_of: Option<DocId>,
    seed: &str,
) -> Answer<Doc> {
    let id = ulid::Ulid::generate();
    made_as(
        session,
        Making {
            id,
            folder,
            page_of,
            seed,
        },
    )
}

pub(crate) fn made_as(session: &mut Session, one: Making<'_>) -> Answer<Doc> {
    Ok(made_all(session, &[one])?.remove(0))
}

/// Several at once, in that order: all of them are made, or none.
pub(crate) fn made_all(session: &mut Session, all: &[Making<'_>]) -> Answer<Vec<Doc>> {
    let mut made: Vec<Doc> = Vec::with_capacity(all.len());
    let mut ops: Vec<Op> = Vec::with_capacity(all.len());
    for one in all {
        match written(session, one, &ops) {
            Ok((doc, added)) => {
                made.push(doc);
                ops.push(added);
            }
            Err(why) => {
                session.unmade(made.iter().map(|doc| doc.id.as_str()));
                return Err(why);
            }
        }
    }
    session.commit_all_new(ops)?;
    Ok(made)
}

/// Its file, and what is left to say of it. `before` are those that go in ahead of it and nobody was told of yet.
fn written(session: &Session, one: &Making<'_>, before: &[Op]) -> Answer<(Doc, Op)> {
    let doc = docs::create_by(
        &session.paths.docs(),
        &session.writer(),
        &session.config.device_id,
        one.seed,
    )
    .map_err(|e| blamed(channel::WINDOW, "a document could not be made", e))?;
    let there = session.state.docs.values();
    let there = there
        .filter(|kept| one.sits_by(kept.folder, kept.page_of))
        .map(|kept| kept.order.as_str());
    let ahead = before.iter().filter_map(|op| match op {
        Op::DocAdd { d, .. } if one.sits_by(d.folder, d.page_of) => Some(d.order.as_str()),
        _ => None,
    });
    let added = Op::DocAdd {
        id: one.id,
        d: DocAdd {
            step_of: None,
            wrote: None,
            guest: false,
            sown: false,
            made: None,
            by: signing(&session.state),
            file: doc.id.clone(),
            order: tisty_core::order::last_of(there.chain(ahead)),
            said: Some(Said::of(one.seed).agreed()),
            folder: one.folder,
            page_of: one.page_of,
            task_of: None,
            edited: None,
            born_open: false,
        },
    };
    Ok((doc, added))
}

#[cfg(test)]
#[path = "making_test.rs"]
mod tests;
