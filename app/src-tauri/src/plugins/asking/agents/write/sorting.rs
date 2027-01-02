use serde::Serialize;
use tisty_core::api::documents::docs;
use tisty_core::api::syncing::agents::{self, Card};
use tisty_core::model::{FolderId, Kept};
use tisty_core::{Op, State};
use tisty_plugin::calls::Fault;
use tisty_plugin::calls::filing::FieldsOf;

use super::worded::{Beyond, Cards};
use super::{Change, Desk};
use crate::answers::agents_draft::Drafts;
use crate::answers::agents_homes::Rooms;
use crate::answers::agents_sync::root_of;
use crate::plugin_bridge::Refused;
use crate::plugins::asking::writing::many::Rewritten;
use crate::plugins::asking::writing::moving::{folder_told, sorted};

/// One that goes to another folder, as the person is told it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(super) struct Goes {
    title: String,
    /// What its folder is called, or nothing when it is to be in none.
    to: Option<String>,
    #[serde(skip)]
    file: String,
    /// Its folder, once there is one.
    #[serde(skip)]
    into: Option<FolderId>,
}

/// What puts each in its folder along with its words.
#[derive(Debug, Clone, Default)]
pub(super) struct Sorts {
    pub goes: Vec<Goes>,
    pub ops: Vec<Op>,
    /// Whether no word of any changes.
    pub alone: bool,
}

/// A folder still to be made has another id each time it is worked out, so it is what the person is told that counts.
impl PartialEq for Sorts {
    fn eq(&self, other: &Self) -> bool {
        (&self.goes, self.alone) == (&other.goes, other.alone)
    }
}

pub(super) fn told(change: &Change) -> &[Goes] {
    match &change.beyond {
        Some(Beyond::Sorts(one)) => &one.goes,
        _ => &[],
    }
}

/// A document and the folder it is told to go to.
type Told<'a> = (&'a str, Option<FolderId>);

/// A document and whom it is for now.
type Follower<'a> = (&'a str, &'a str);

impl Desk<'_> {
    /// Each goes where the call says. Told nothing, one in the folder this computer gives to whom it was for goes to that
    /// of whom it is for now when it may, and one that the person put anywhere else stays there.
    pub(super) fn sorts(
        &self,
        items: &[FieldsOf],
        all: &[Rewritten],
        cards: &Cards<'_>,
    ) -> Result<Sorts, Fault> {
        let state = &self.session.state;
        let (mut goes, mut follow) = (Vec::new(), Vec::new());
        for (item, one) in items.iter().zip(all) {
            let file = one.file.as_str();
            match (folder_told(item.folder), cards.get(file)) {
                (Some(into), card) => {
                    let theirs = into.is_some_and(|at| agents::holds_folder(state, at));
                    if card.is_some() && (!theirs || self.stands_apart(file)) {
                        return Err(Refused::Unfit.into());
                    }
                    goes.push((file, into));
                }
                (None, Some((was, now))) if was.level != now.level && self.in_own(file, was) => {
                    follow.push((file, now.level.as_str()));
                }
                _ => {}
            }
        }
        let mut put = self.put(&goes, &follow, all, cards);
        // Nobody asked for these to move, so none of them is why the call is refused.
        if put.is_err() && !follow.is_empty() {
            follow.retain(|one| self.put(&[], &[*one], all, cards).is_ok());
            put = self.put(&goes, &follow, all, cards);
            put = put.or_else(|_| self.put(&goes, &[], all, cards));
        }
        let ops = put?;
        let drafts = Drafts::over(self.session).told(ops.iter().cloned());
        let goes = gone(state, drafts.state(), all)?;
        Ok(Sorts {
            ops: if goes.is_empty() { Vec::new() } else { ops },
            goes,
            alone: !all.iter().any(Rewritten::changed),
        })
    }

    fn rooms(&self) -> Option<Rooms> {
        let state = &self.session.state;
        root_of(state).map(|root| Rooms::of(state, root, self.session.store.device()))
    }

    /// Whether it is for this computer and stands in the folder Tisty gives there to whom it is for.
    fn in_own(&self, file: &str, card: &Card) -> bool {
        let state = &self.session.state;
        let at = state.docs.values().find(|kept| kept.file == file);
        let own = self.rooms();
        card.computer.as_ref() == Some(self.session.store.device())
            && own.map(|mut own| own.of_assistant(state, &card.level))
                == at.and_then(|kept| kept.folder)
            && at.is_some_and(|kept| kept.folder.is_some())
    }

    fn put(
        &self,
        goes: &[Told<'_>],
        follow: &[Follower<'_>],
        all: &[Rewritten],
        cards: &Cards<'_>,
    ) -> Result<Vec<Op>, Fault> {
        let (mut goes, mut made) = (goes.to_vec(), Vec::new());
        if let Some(mut own) = self.rooms().filter(|_| !follow.is_empty()) {
            for (file, level) in follow {
                let into = own.of_assistant(&self.session.state, level);
                goes.push((*file, Some(into)));
            }
            made = own.ops;
        }
        let ops = sorted(self.session, self.pass, &goes, made, true)?;
        let drafts = Drafts::over(self.session).told(ops.iter().cloned());
        self.each_lands(drafts.state(), all, cards)?;
        Ok(ops)
    }

    /// One for assistants goes only to where its header says it is for, and none that the call does not name goes along.
    fn each_lands(
        &self,
        then: &State,
        all: &[Rewritten],
        cards: &Cards<'_>,
    ) -> Result<(), Refused> {
        for (was, goes) in moved(&self.session.state, then) {
            let fits = match cards.get(was.file.as_str()) {
                Some((_, card)) => card.computer == agents::computer_of(then, goes.folder),
                None => all.iter().any(|one| one.file == was.file) || !self.obeyed(was)?,
            };
            if !fits {
                return Err(Refused::Unfit);
            }
        }
        Ok(())
    }

    fn obeyed(&self, kept: &Kept) -> Result<bool, Refused> {
        let body = docs::read(&self.session.paths.docs(), &kept.file);
        body.map(|body| agents::claimed(&body))
            .map_err(|_| Refused::Failed)
    }
}

fn moved<'a>(before: &'a State, then: &'a State) -> impl Iterator<Item = (&'a Kept, &'a Kept)> {
    let both = before.docs.values().filter_map(|was| {
        let goes = then.docs.get(&was.id)?;
        Some((was, goes))
    });
    both.filter(|(was, goes)| was.folder != goes.folder)
}

/// In the order of the call, and after them those that go along.
fn gone(before: &State, then: &State, all: &[Rewritten]) -> Result<Vec<Goes>, Refused> {
    let place = |file: &str| all.iter().position(|one| one.file == file);
    let mut those: Vec<_> = moved(before, then).collect();
    those.sort_by_key(|(was, _)| place(&was.file).unwrap_or(all.len()));
    let told = those.into_iter().map(|(was, goes)| {
        let folder = |at: FolderId| then.folders.get(&at).ok_or(Refused::Missing);
        Ok(Goes {
            title: was.title.clone().unwrap_or_default(),
            to: goes
                .folder
                .map(folder)
                .transpose()?
                .map(|one| one.name.clone()),
            file: was.file.clone(),
            into: goes.folder.filter(|at| before.folders.contains_key(at)),
        })
    });
    told.collect()
}
