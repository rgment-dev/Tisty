//! What waits, as the person sees it, and the only yes and no there are to it.
use serde::{Deserialize, Serialize};
use tisty_core::api::documents::awaiting::{self, Lands, NotLanded, Shelf, Shown};
use tisty_core::api::documents::docs::{self};
use tisty_core::api::documents::merge::Pick;
use tisty_core::api::mcp::agent::through_plugin;
use tisty_core::event::{Thing, Way, Whence};
use tisty_core::model::FolderId;
use tisty_core::witness::channel;
use tisty_plugin::record::Installed;
use ulid::Ulid;

use super::called::waiting_at;
use crate::answers::agent_changes::veiled_text;
use crate::answers::papers::{Making, made_as, written_by_hand};
use crate::plugins::asking::LetsIn;
use crate::plugins::kept::talked::converses;
use crate::viewing::Stirred;
use crate::{Answer, Refusal, Session, blamed};

mod landing;
mod shown;

use landing::{Proposer, is_new, made_already, may_land, not_landed, site};
pub(crate) use landing::{gone, named_here, refusal};
pub(crate) use shown::{ReviewShown, shown};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Picked {
    Mine,
    Theirs,
    Both,
}

impl From<Picked> for Pick {
    fn from(one: Picked) -> Self {
        match one {
            Picked::Mine => Self::Mine,
            Picked::Theirs => Self::Theirs,
            Picked::Both => Self::Both,
        }
    }
}

pub(crate) fn picks_of(all: Option<Vec<Picked>>) -> Vec<Pick> {
    all.unwrap_or_default()
        .into_iter()
        .map(Pick::from)
        .collect()
}

/// One that waits in a document or in a folder, for the notice that tells it there.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct ReviewTold {
    review: String,
    by: String,
    title: String,
}

/// The words the person was shown, each by its print: the window never sends any back.
#[derive(Debug, Clone, Deserialize)]
pub struct Seen {
    pub text: String,
    #[serde(default)]
    pub over: Option<String>,
}

/// Everything is judged again over what is there now, and nothing goes over words the person did not see.
pub(crate) fn taken<'a>(
    now: &mut Session,
    (lets_in, by): (LetsIn, impl Into<Proposer<'a>>),
    id: Ulid,
    picks: &[Pick],
    saw: &Seen,
) -> Answer<Option<Stirred>> {
    let shelf = Shelf::of(&now.paths);
    let proposal = shelf.read(id).ok_or_else(gone)?;
    let by = by.into();
    let new = is_new(&proposal);
    if new && made_already(now, id) {
        settled(&shelf, id, true)?;
        return Ok(None);
    }
    let shown = Shown {
        text: &saw.text,
        over: saw.over.as_deref(),
    };
    let (lands, file, folder, was) = {
        let site = site(now, &proposal)?;
        let lands = match awaiting::lands(&proposal, site.now.as_deref(), picks) {
            Err(NotLanded::There) => {
                settled(&shelf, id, true)?;
                return Ok(None);
            }
            lands => lands.map_err(not_landed)?,
        };
        may_land(now, (lets_in, by), &proposal, &site, &lands.text)?;
        let agreed = shelf
            .agree(id, site.now.as_deref(), picks, shown)
            .map_err(|e| kept_fault(e, "a yes to a proposal could not be noted"))?;
        let lands: Lands = agreed.map_err(not_landed)?;
        let file = site.kept.map(|kept| kept.file.clone());
        (lands, file, site.folder, site.now)
    };
    let from = Whence::by(Way::Approved).talking(by.record().is_some_and(converses));
    // What the person put together from both is theirs.
    let from = match picks.iter().all(|one| *one == Pick::Theirs) {
        true => from.penned(
            now.store.device(),
            Some(&through_plugin(&proposal.card.by.plugin)),
        ),
        false => from,
    };
    let stirred = now.words_from(from, |now| match file {
        Some(file) => {
            let text = lands.text;
            written_by_hand(now, file.clone(), text.clone(), None, lands.over)?;
            let hand = crate::signing(&now.state);
            now.retell_written(&file, &text, hand);
            Answer::Ok(Stirred::of(
                &file,
                was.as_deref().unwrap_or_default(),
                &text,
            ))
        }
        None => {
            let seed = &lands.text;
            let one = Making {
                id,
                folder,
                page_of: None,
                seed,
            };
            let made = made_as(now, one)?;
            Ok(Stirred::of(&made.id, "", &lands.text))
        }
    })?;
    // Written already: one that could not be taken out is told as there the next time, and blamed on the way.
    let _ = settled(&shelf, id, true);
    Ok(Some(stirred))
}

fn kept_fault(e: tisty_core::Error, what: &'static str) -> Refusal {
    blamed(channel::STORE, what, e)
}

fn settled(shelf: &Shelf, id: Ulid, took: bool) -> Answer<()> {
    shelf
        .settle(id, took)
        .map(|_| ())
        .map_err(|e| kept_fault(e, "a decided proposal could not be taken out"))
}

/// The person said yes and it was written, though what waits could not be taken out then.
fn taken_before(now: &Session, shelf: &Shelf, card: &awaiting::Card) -> bool {
    let left = |agreed: &String| {
        let says = shelf
            .read(card.id)
            .and_then(|one| site(now, &one).ok()?.now);
        says.is_some_and(|says| docs::print_of_text(&says) == *agreed)
    };
    made_already(now, card.id) || card.agreed.as_ref().is_some_and(left)
}

/// Only the one the person saw: another under the same name stays.
pub(crate) fn left(now: &Session, id: Ulid, print: &str) -> Answer<()> {
    let shelf = Shelf::of(&now.paths);
    let cards = shelf
        .cards()
        .map_err(|e| kept_fault(e, "what waits could not be read"))?;
    let card = cards.iter().find(|one| one.id == id).ok_or_else(gone)?;
    match card.print == print {
        // A no is a no: any other answer would tell whoever proposed it what the document says.
        true => settled(&shelf, id, taken_before(now, &shelf, card)),
        false => Err(Refusal::of("reviewChanged")),
    }
}

/// What plugins proposed about one document, or to make in one folder; with neither, what goes in no folder.
pub(crate) fn told(
    now: &Session,
    here: impl Fn(&str) -> Option<Installed>,
    doc: Option<&str>,
    folder: Option<FolderId>,
) -> Answer<Vec<ReviewTold>> {
    let of = match doc {
        Some(file) => {
            let kept = now.state.docs.values().find(|one| one.file == file);
            Some(Thing::Doc(kept.ok_or_else(|| Refusal::of("noSuchDoc"))?.id))
        }
        None => folder.map(Thing::Folder),
    };
    let mut cards = Shelf::of(&now.paths)
        .cards()
        .map_err(|e| kept_fault(e, "what waits could not be read"))?;
    cards.retain(|one| one.of == of);
    let row = |name: awaiting::Name, by: String, title: &str| ReviewTold {
        review: name.to_string(),
        by,
        title: veiled_text(title),
    };
    let words = cards.iter().map(|one| {
        let name = awaiting::Name::Proposed(one.id);
        let here = here(&one.by.plugin);
        let by = named_here(Proposer::from(here.as_ref()).of(one).record(), &one.by);
        (one.at, one.id, row(name, by, &one.title))
    });
    let calls =
        waiting_at(now, of.as_ref()).map_err(|e| kept_fault(e, "what waits could not be read"))?;
    let calls = calls.iter().map(|one| {
        let name = awaiting::Name::Called(one.id);
        let by = named_here(here(&one.by.plugin).as_ref(), &one.by);
        (one.at, one.id, row(name, by, &one.title))
    });
    let mut all: Vec<_> = words.chain(calls).collect();
    all.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    Ok(all.into_iter().map(|(_, _, told)| told).collect())
}

pub(crate) fn named(review: &str) -> Answer<Ulid> {
    match review.parse() {
        Ok(awaiting::Name::Proposed(id)) => Ok(id),
        _ => Err(gone()),
    }
}

#[cfg(test)]
#[path = "deciding_test.rs"]
mod tests;
