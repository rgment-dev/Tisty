use std::sync::Mutex;

use serde_json::Value;
use tisty_core::State;
use tisty_core::api::syncing::mirror::{Of, Union};
use tisty_core::model::{DocId, FolderId, Kept};
use tisty_plugin::bridge::{holds, unlocks};
use tisty_plugin::calls::mirror::{
    MirrorAsked, MirrorDrop, MirrorList, MirrorPause, MirrorRun, MirrorSet,
};
use tisty_plugin::calls::things::{Outcome, Settled, Thing};
use tisty_plugin::calls::{Fault, Refused, json, read};
use tisty_plugin::record::Installed;
use tisty_plugin::watching::MIRROR;

use super::Asked;
use crate::Session;
use crate::answers::agents_switched::{self, LetGo};
use crate::plugin_bridge::lacks;
use crate::plugins::door::folders::{folder_judged, folder_known};
use crate::plugins::door::reach::{doc_judged, doc_reached, doc_within};
use crate::plugins::kept::found::caught_up;
use crate::plugins::kept::found::doc_named;
use crate::plugins::kept::stored as store;

mod asked;
pub mod clashes;
mod dropping;
pub mod forming;
pub mod found;
pub mod here;
pub mod in_settings;
pub mod kept;
pub mod keys;
pub mod leaving;
pub mod leeway;
pub(crate) mod list;
mod naming;
pub mod pausing;
pub mod placing;
pub mod removing;
mod running;
pub mod setting;
pub mod shape;
pub(crate) mod staying;
pub mod unborn;
pub mod undoing;
pub mod yeses;

pub(crate) use asked::needs;

const DOCS: &str = "docs.read";

pub fn answer(asked: &Asked<'_>) -> Result<Value, Fault> {
    use tauri::Manager;
    let session = asked.app.state::<Mutex<Session>>();
    if crate::plugin_mirroring::goes_over_first(asked.app, asked.record) {
        return Err(Refused::Busy.into());
    }
    match asked.door.name {
        // What the person is shown: the window asks them with it, and the plugin is told only what came of it.
        "mirror.set" => {
            let args = read::<MirrorSet>(asked.args)?;
            caught_up(&session)?;
            let setting = asked.app.state::<setting::Setting>();
            let (record, window) = (asked.record, asked.label);
            let tries = &setting::on_this_one;
            let shown = setting::ask(&session, &setting, record, window, args, tries)?;
            Ok(json(&shown)?)
        }
        "mirror.list" => {
            let args = read::<MirrorList>(asked.args)?;
            caught_up(&session)?;
            Ok(json(&list::list(&session, asked.record, args)?)?)
        }
        // Shown to the person too, and the plugin hears only how it ended.
        "mirror.drop" => {
            let args = read::<MirrorDrop>(asked.args)?;
            caught_up(&session)?;
            let undoing = asked.app.state::<undoing::Undoing>();
            let (record, window) = (asked.record, asked.label);
            let looks = &undoing::on_this_one;
            let shown = undoing::ask(
                &session,
                &undoing,
                record,
                (window, pausing::Who::Plugin),
                &args,
                looks,
            )?;
            Ok(json(&shown)?)
        }
        "mirror.run" => {
            let args = read::<MirrorRun>(asked.args)?;
            caught_up(&session)?;
            let goes = || crate::plugin_mirroring::now(asked.app, &asked.record.id, asked.stopped);
            Ok(json(&running::run(&session, asked.record, &args, &goes)?)?)
        }
        "mirror.pause" => {
            let args = read::<MirrorPause>(asked.args)?;
            caught_up(&session)?;
            let mirror = args.mirror.0.as_ref().map(|one| one.as_str());
            let place = args.place.0.as_ref().map(|one| one.as_str());
            let (id, let_go) = (&asked.record.id, LetGo { mirror, place });
            let off = !args.paused
                && agents_switched::off_by_switch(&session, id, &let_go)
                    .map_err(|_| Refused::Failed)?;
            if off {
                return Ok(json(&settled(Outcome::Waiting))?);
            }
            let answer = pausing::pause(&session, asked.record, &args, pausing::Who::Plugin)?;
            super::live::moved(asked.app, MIRROR, Some(id));
            crate::plugin_mirroring::noted(asked.app);
            Ok(json(&settled(answer))?)
        }
        _ => Err(Refused::Unknown.into()),
    }
}

fn settled(answer: Outcome) -> Settled {
    Settled {
        answer,
        things: Vec::new(),
        print: None,
        review: None,
    }
}

/// The union one mirror asks for, once the plugin holds what each of its ways takes and reaches what it names.
fn union(looked: &list::Looked, record: &Installed, one: MirrorAsked) -> Result<Union, Fault> {
    let state: &State = &looked.state;
    let needs: Vec<_> = asked::needs(asked::ways(one.way)).collect();
    if let Some(lacking) = needs.iter().find(|one| !holds(record, one)) {
        return Err(lacks::of(record, lacking).into());
    }
    let finds = |id: &str| -> Option<DocId> {
        let kept = doc_named(state, id)?;
        (needs.iter())
            .all(|permission| reached(state, record, kept, permission))
            .then_some(kept.id)
    };
    let names = asked::Names {
        docs: &finds,
        keeps: &|key| store::keeps(state, &looked.paths.private(), record, key),
    };
    let union = asked::union_of(one, &names)?;
    allowed(state, record, &union)?;
    Ok(union)
}

/// What a mirror takes of its plugin besides its ways and each thing it names.
fn allowed(state: &State, record: &Installed, union: &Union) -> Result<(), Fault> {
    if let Some(folder) = union.of.folder {
        let known = |one: &str| folder_known(state, record, one, folder);
        let sees = |one: &str| known(one) && (!holds(record, DOCS) || known(DOCS));
        if !asked::needs(union.ways).all(sees) {
            return Err(Refused::Missing.into());
        }
    }
    if chosen_by_words(union) && !holds(record, DOCS) {
        return Err(lacks::of(record, DOCS).into());
    }
    // Whatever the file is, another program runs what goes there.
    let runs = union.to.iter().any(|one| !one.calls.is_empty());
    if runs && !holds(record, here::RUNNABLE) {
        return Err(lacks::of(record, here::RUNNABLE).into());
    }
    Ok(())
}

/// Whether its plugin could set a mirror again with what it says now, which another computer may have said.
fn settable(looked: &list::Looked, record: &Installed, union: &Union) -> bool {
    let state: &State = &looked.state;
    let may = |kept: &Kept| asked::needs(union.ways).all(|one| reached(state, record, kept, one));
    let there = |id: &DocId| state.papers().find(|one| one.id == *id).is_some_and(may);
    let keeps = |key: &String| store::keeps(state, &looked.paths.private(), record, key);
    asked::needs(union.ways).all(|one| holds(record, one))
        && (union.of.docs.iter().chain(&union.of.parent)).all(there)
        && union.own.iter().all(|key| matches!(keeps(key), Ok(true)))
        && allowed(state, record, union).is_ok()
}

/// The one thing a call names. What the plugin does not see, or none of its mirrors keeps, is as if it were not there.
fn one_of(
    looked: &list::Looked,
    record: &Installed,
    of: &Thing,
    seen: &dyn Fn(&Kept) -> bool,
) -> Result<Of, Fault> {
    let state: &State = &looked.state;
    match of {
        Thing::Doc {
            doc,
            entry: None,
            version: None,
        } => {
            let kept = doc_named(state, doc.as_str()).filter(|kept| seen(kept));
            Ok(kept.ok_or(Refused::Missing)?.id.into())
        }
        Thing::Own { own, version: None } => {
            let by = crate::plugins::kept::synced::whose(record);
            let its = state.mirrors().filter(|set| *set.whose == by);
            let mut its = its.filter_map(|set| set.union);
            match its.any(|union| union.own.contains(own.as_str())) {
                true => Ok(Of::own(&by, own.as_str())),
                false => Err(Refused::Missing.into()),
            }
        }
        _ => Err(Fault::invalid("of")),
    }
}

/// Whether which documents it takes, or where each goes, says what is in them.
fn chosen_by_words(union: &Union) -> bool {
    let of = &union.of;
    let kind = !of.kinds.is_empty();
    let header = kind || !of.fields.is_empty() || !of.beside.is_empty() || of.marked.is_some();
    header || !of.tags.is_empty() || union.to.iter().any(|one| !one.when.is_empty())
}

/// Whether all it keeps is what its plugin keeps for itself.
fn only_own(union: &Union) -> bool {
    !union.own.is_empty() && union.of == Default::default() && !chosen_by_words(union)
}

// What the plugin could not read by itself is not there for it, and a folder the person narrowed its reading to holds here too.
pub(crate) fn reached(state: &State, record: &Installed, kept: &Kept, permission: &str) -> bool {
    doc_within(state, record, kept, permission)
        && (!holds(record, DOCS) || doc_reached(state, record, kept))
}

/// Whether a mirror goes on with a document that came by it. That takes no permission to read it, and gives none.
pub(crate) fn keeps(state: &State, record: &Installed, kept: &Kept) -> bool {
    let shut = !unlocks(record) && state.shut(kept.id);
    doc_judged(state, record, kept, "mirror.in", shut)
}

/// The same, for whoever says by itself what is held back.
fn reached_when(
    state: &State,
    record: &Installed,
    kept: &Kept,
    permission: &str,
    held_back: bool,
) -> bool {
    let judged = |one| doc_judged(state, record, kept, one, held_back);
    judged(permission) && (!holds(record, DOCS) || judged(DOCS))
}

/// Whether the plugin sees the folder of a mirror it set. One it does not see is as one that is not there: what is in a
/// folder below it, which it may see, would tell that the one above holds it.
// What the person put away since stays in its mirror, and there it waits.
pub(crate) fn folder_seen(
    state: &State,
    record: &Installed,
    folder: FolderId,
    permission: &str,
) -> bool {
    let judged = |one: &str| {
        let shut = |kept: &Kept| !unlocks(record) && state.shut(kept.id);
        let takes = |kept: &Kept| reached_when(state, record, kept, one, shut(kept));
        folder_judged(state, record, one, folder, (false, &takes))
    };
    judged(permission) && (!holds(record, DOCS) || judged(DOCS))
}

/// Whether some permission of the mirrors lets the plugin see that a document is there.
fn seen_by(state: &State, record: &Installed, kept: &Kept) -> bool {
    let shut = !unlocks(record) && state.shut(kept.id);
    let any = ["mirror.out", "mirror.in"];
    any.iter()
        .any(|one| holds(record, one) && reached_when(state, record, kept, one, shut))
}

#[cfg(test)]
#[path = "mirror_test.rs"]
mod tests;
