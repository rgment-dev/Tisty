//! What waits, as the person sees it, and the only yes and no there are to it.
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use tisty_core::api::documents::awaiting::{self, Lands, NotLanded, Shelf, Shown};
use tisty_core::api::documents::docs::{self};
use tisty_core::api::documents::merge::Pick;
use tisty_core::api::mcp::agent::through_plugin;
use tisty_core::event::{Thing, Way, Whence};
use tisty_core::model::FolderId;
use tisty_core::paths::Paths;
use tisty_core::witness::channel;
use tisty_plugin::record::Installed;
use tisty_plugin::watching::REVIEWS;
use ulid::Ulid;

use super::brought::made_of_draft;
use super::called::waiting_at;
use super::{calls, judging, made};
use crate::answers::agent_changes::veiled_text;
use crate::answers::papers::{Making, made_as, written_by_hand};
use crate::plugins::kept::approved::Approved;
use crate::plugins::kept::from_window::only;
use crate::plugins::kept::talked::converses;
use crate::plugins::kept::watches;
use crate::to_window::{wrote_beyond, wrote_in};
use crate::viewing::Stirred;
use crate::{Answer, Refusal, Session, blamed, held};

mod landing;
mod shown;

use landing::{Proposer, gone, is_new, made_already, may_land, not_landed, site};
pub(crate) use landing::{named_here, refusal};
pub use shown::ReviewShown;
use shown::shown;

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

fn picks_of(all: Option<Vec<Picked>>) -> Vec<Pick> {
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
fn taken<'a>(
    now: &mut Session,
    by: impl Into<Proposer<'a>>,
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
        may_land(now, by, &proposal, &site, &lands.text)?;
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
fn left(now: &Session, id: Ulid, print: &str) -> Answer<()> {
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
fn told(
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

fn named(review: &str) -> Answer<Ulid> {
    match review.parse() {
        Ok(awaiting::Name::Proposed(id)) => Ok(id),
        _ => Err(gone()),
    }
}

/// Who is here under that id, and whether it is on.
fn here(paths: &Paths, approved: &Approved, plugin: &str) -> Option<(Installed, bool)> {
    let on = approved.record(plugin).map(|record| (record, true));
    let there = || tisty_plugin::approved::record(&paths.plugins(), plugin);
    on.or_else(|| there().map(|record| (record, false)))
}

/// Who proposed it, while it is still here.
fn proposer(session: &Mutex<Session>, approved: &Approved, id: Ulid) -> Option<(Installed, bool)> {
    let paths = held(session).paths.clone();
    let mut cards = Shelf::of(&paths).cards().ok()?.into_iter();
    here(&paths, approved, &cards.find(|one| one.id == id)?.by.plugin)
}

#[tauri::command(async)]
pub fn review_shown(
    window: tauri::WebviewWindow,
    session: tauri::State<'_, Mutex<Session>>,
    approved: tauri::State<'_, Approved>,
    review: String,
    picks: Option<Vec<Picked>>,
    bared: bool,
) -> Answer<ReviewShown> {
    only(&window, "main")?;
    let id = named(&review)?;
    let record = proposer(&session, &approved, id);
    let mut now = held(&session);
    now.reload()?;
    shown(&now, record.as_ref(), id, &picks_of(picks), bared)
}

#[tauri::command(async)]
pub fn review_take(
    window: tauri::WebviewWindow,
    session: tauri::State<'_, Mutex<Session>>,
    approved: tauri::State<'_, Approved>,
    review: String,
    picks: Option<Vec<Picked>>,
    seen: Seen,
) -> Answer<()> {
    use tauri::Manager;
    only(&window, "main")?;
    let id = named(&review)?;
    let record = proposer(&session, &approved, id);
    let stirred = {
        let mut now = held(&session);
        now.reload()?;
        taken(&mut now, record.as_ref(), id, &picks_of(picks), &seen)?
    };
    let app = window.app_handle();
    if let Some(stirred) = stirred {
        wrote_in(app, stirred);
    }
    wrote_beyond(app);
    watches::moved(app, REVIEWS, None);
    Ok(())
}

#[tauri::command(async)]
pub fn review_leave(
    window: tauri::WebviewWindow,
    session: tauri::State<'_, Mutex<Session>>,
    review: String,
    print: String,
) -> Answer<()> {
    use tauri::Manager;
    only(&window, "main")?;
    let now = held(&session);
    match review.parse() {
        Ok(awaiting::Name::Called(id)) => calls::left(&now, id, &print)?,
        _ => left(&now, named(&review)?, &print)?,
    }
    drop(now);
    watches::moved(window.app_handle(), REVIEWS, None);
    Ok(())
}

/// What a plugin is told of it once the window where the person decides is closed. `doc` is what came out of a draft.
#[tauri::command(async)]
pub fn plugin_review_made(
    window: tauri::WebviewWindow,
    session: tauri::State<'_, Mutex<Session>>,
    approved: tauri::State<'_, Approved>,
    id: String,
    review: String,
    doc: Option<String>,
) -> Answer<Vec<tisty_plugin::calls::things::Thing>> {
    only(&window, "main")?;
    let record = approved.record(&id).ok_or_else(gone)?;
    let Some(pass) = judging(&record) else {
        return Ok(Vec::new());
    };
    let now = held(&session);
    let things = match doc {
        Some(file) => made_of_draft(&now, &pass, &review, &file),
        None => made(&now, &pass, &review),
    };
    things.map_err(refusal)
}

#[tauri::command(async)]
pub fn reviews_told(
    window: tauri::WebviewWindow,
    session: tauri::State<'_, Mutex<Session>>,
    approved: tauri::State<'_, Approved>,
    doc: Option<String>,
    folder: Option<String>,
) -> Answer<Vec<ReviewTold>> {
    only(&window, "main")?;
    let folder = folder
        .map(|at| at.parse().map_err(|_| Refusal::of("noSuchFolder")))
        .transpose()?;
    let now = held(&session);
    let here = |id: &str| here(&now.paths, &approved, id).map(|(record, _)| record);
    told(&now, here, doc.as_deref(), folder)
}

#[cfg(test)]
#[path = "deciding_test.rs"]
mod tests;
