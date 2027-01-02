//! Where a mirror goes on this computer, asked in Settings: the person chooses the folder, or says that it does not go here.

use std::path::Path;
use std::sync::Mutex;

use serde_json::json;
use tisty_core::api::syncing::mirror::Book;
use tisty_plugin::bridge::{Method, holds};
use tisty_plugin::calls::Call;
use tisty_plugin::calls::files::{PlaceKind, PlaceUse, PlacesAsk};
use tisty_plugin::closed::{Shut, written};
use tisty_plugin::record::Installed;
use tisty_plugin::watching::MIRROR;

use crate::plugins::asking::placed::{self, Shown};
use crate::plugins::door::pass::let_in;
use crate::plugins::kept::approved::Approved;
use crate::plugins::kept::from_window::{self, record_of};
use crate::plugins::kept::mirrors::list::Looked;
use crate::plugins::kept::placed::{granted, may, read};
use crate::plugins::kept::synced::whose;
use crate::plugins::kept::watches::moved;
use crate::{Answer, Refusal, Session};

/// What the person is asked for a place of a mirror: the same sheet the plugin would open, for what the mirror does there.
fn sheet(looked: &Looked, record: &Installed, key: &str, place: &str) -> Answer<PlacesAsk> {
    let by = whose(record);
    let mut all = looked.state.mirrors();
    let union = all.find(|one| *one.whose == by && one.key == key);
    let union = union.and_then(|one| one.union);
    let goes = union.filter(|union| union.to.iter().any(|one| one.place == place));
    let union = goes.ok_or_else(|| Refusal::of("gone"))?;
    let given = read(&looked.paths.private(), &record.id).map_err(|_| Refusal::of("unwritable"))?;
    let was = given.get(place).filter(|one| one.kind == PlaceKind::Folder);
    let brought = was.filter(|one| one.uses.contains(&PlaceUse::In));
    // Which endings come in is known only to its plugin, which says them when it asks, and to whom said yes to them.
    if union.comes && brought.is_none() {
        return Err(Refusal::of("stopped"));
    }
    let to = || union.to.iter().filter(|one| one.place == place);
    let shut = |why: Shut| to().any(|one| written(Path::new(&one.at)) == Some(why));
    let runs = shut(Shut::Runs) || to().any(|one| !one.calls.is_empty());
    let ways = union.ways;
    let uses = [
        (ways.out, PlaceUse::Out, "mirror.out"),
        (ways.back, PlaceUse::In, "mirror.in"),
        (
            ways.out && shut(Shut::Obeys),
            PlaceUse::Obeyed,
            "mirror.obeyed",
        ),
        (ways.out && runs, PlaceUse::Runnable, "mirror.runnable"),
    ];
    let mut uses: Vec<PlaceUse> = uses
        .into_iter()
        .filter(|(goes, _, permission)| *goes && holds(record, permission))
        .map(|(_, one, _)| one)
        .collect();
    if uses.is_empty() {
        return Err(Refusal::of("stopped"));
    }
    let needs = |id| granted(record, id);
    // Another folder starts anew, and whatever else goes by that name would be left without what it does there.
    for one in was.iter().flat_map(|one| &one.uses) {
        if !uses.contains(one) && may(&needs, &[*one], PlaceKind::Folder, false).is_ok() {
            uses.push(*one);
        }
    }
    let mut asked = json!({ "kind": "folder", "uses": uses, "place": place });
    if let Some(was) = brought.filter(|one| !one.endings.is_empty()) {
        asked["endings"] = json!(was.endings);
    }
    serde_json::from_value(asked).map_err(|_| Refusal::of("failed"))
}

fn left_out(
    session: &Mutex<Session>,
    record: &Installed,
    (key, place): (&str, &str),
) -> Answer<()> {
    let unwritable = || Refusal::of("unwritable");
    crate::session::caught_up(session).map_err(|_| unwritable())?;
    let looked = Looked::of(session);
    let by = whose(record);
    let mut all = looked.state.mirrors();
    let set = all.find(|one| *one.whose == by && one.key == key);
    let goes = |one: &tisty_core::api::syncing::mirror::Set<'_>| {
        let mut to = one.union.iter().flat_map(|union| &union.to);
        to.any(|one| one.place == place)
    };
    let set = set.filter(goes).ok_or_else(|| Refusal::of("gone"))?;
    let given = read(&looked.paths.private(), &record.id).map_err(|_| unwritable())?;
    if given.get(place).is_some() {
        return Err(Refusal::of("gone"));
    }
    let machine = looked.machine().ok_or_else(unwritable)?;
    let said = Book::change(&looked.home(), machine, |book| {
        book.leave_out(&set.name(), place);
    });
    said.map_err(|_| unwritable())
}

/// The sheet where the person chooses the folder. Their yes goes by the same road as when the plugin asks.
#[tauri::command(async)]
pub fn plugin_mirror_place(
    window: tauri::WebviewWindow,
    app: tauri::AppHandle,
    id: String,
    mirror: String,
    place: String,
    session: tauri::State<'_, Mutex<Session>>,
    approved: tauri::State<'_, Approved>,
) -> Answer<Shown> {
    from_window::main_or_its_own(&window, &id)?;
    // The yes is taken only for one that is open.
    if approved.record(&id).is_none() {
        return Err(Refusal::of("stopped"));
    }
    crate::session::caught_up(&session).map_err(|_| Refusal::of("unwritable"))?;
    let record = record_of(&session, &id)?;
    let asked = sheet(&Looked::of(&session), &record, &mirror, &place)?;
    let failed = || Refusal::of("failed");
    let method = Method::named(PlacesAsk::NAME).ok_or_else(failed)?;
    let pass = let_in(record, method).map_err(|_| failed())?;
    placed::ask(&app, window.label(), &pass, asked, &|one| one == place).map_err(|_| failed())
}

#[tauri::command(async)]
pub fn plugin_mirror_not_here(
    window: tauri::WebviewWindow,
    app: tauri::AppHandle,
    id: String,
    mirror: String,
    place: String,
    session: tauri::State<'_, Mutex<Session>>,
) -> Answer<()> {
    from_window::main_or_its_own(&window, &id)?;
    left_out(&session, &record_of(&session, &id)?, (&mirror, &place))?;
    moved(&app, MIRROR, Some(&id));
    crate::plugins::kept::mirrors::waking::noted(&app);
    Ok(())
}

#[cfg(test)]
#[path = "placing_test.rs"]
mod tests;
