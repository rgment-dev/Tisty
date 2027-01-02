//! A call over documents of assistants that waits for the person. What waits is the call: opening it judges it all again as
//! if it were made now, the person reads what it would do now, and their yes judges it once more.
use std::sync::Mutex;

use serde::Serialize;
use serde_json::Value;
use tisty_core::api::documents::awaiting::{Called, Name, Shelf};
use tisty_core::api::documents::docs;
use tisty_core::model::DocId;
use tisty_core::witness::channel;
use tisty_plugin::bridge::Method;
use tisty_plugin::calls::things::{Outcome, Settled};
use tisty_plugin::calls::{Fault, Refused};
use tisty_plugin::record::Installed;
use tisty_plugin::trust::Provenance;
use ulid::Ulid;

use super::called::{Taking, leave, method_of, reads, taking};
use super::deciding::{named_here, refusal};
use super::{PROPOSE, judging};
use crate::answers::agents_sync;
use crate::plugin_bridge::agents::again;
use crate::plugins::Pass;
use crate::plugins::asking::agents::write::{self, Written};
use crate::plugins::kept::approved::Approved;
use crate::plugins::kept::found::doc_named;
use crate::plugins::kept::from_window::only;
use crate::plugins::kept::synced::whose;
use crate::plugins::kept::waiting::laid;
use crate::plugins::kept::who::provenance_name;
use crate::plugins::kept::why;
use crate::wiring::agents::Homes;
use crate::{Answer, Refusal, Session, blamed, held};

/// What the window asks with, or why it can only be left.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CallShown {
    review: String,
    /// The plugin it comes from, by its id, and by its name while that very one is here.
    pub(crate) plugin: String,
    pub(crate) by: String,
    /// Who answers for it: a name can be any other's.
    pub(crate) provenance: &'static str,
    pub(crate) title: String,
    at: String,
    pub(crate) print: String,
    /// The same question the call would ask now.
    pub(crate) question: Option<Value>,
    /// Some of its documents says something else than when it was left.
    pub(crate) stale: bool,
    pub(crate) shut: Option<Refusal>,
}

fn gone() -> Refusal {
    Refusal::of("reviewGone")
}

fn id_of(review: &str) -> Answer<Ulid> {
    match review.parse() {
        Ok(Name::Called(id)) => Ok(id),
        _ => Err(gone()),
    }
}

/// Whoever left it, as it is now.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Caller<'a> {
    On(&'a Installed),
    /// Installed and turned off, or stopped by Tisty.
    Off(&'a Installed),
    Gone,
}

impl<'a> Caller<'a> {
    fn record(self) -> Option<&'a Installed> {
        match self {
            Self::On(record) | Self::Off(record) => Some(record),
            Self::Gone => None,
        }
    }
}

/// Another may be here by now under the same id, and it left nothing.
fn provenance_of(record: Option<&Installed>, call: &Called) -> &'static str {
    let same = record.filter(|record| whose(record) == call.by);
    // Of one that is gone, no more than what its call tells of it.
    let gone = match call.by.loose {
        true => Provenance::Loose,
        false => Provenance::Listed,
    };
    provenance_name(same.map_or(gone, |record| record.provenance))
}

/// What may answer for it now: whoever left it, still here and on, with what the call needs.
fn answers(caller: Caller<'_>, call: &Called) -> Answer<(Pass, Method)> {
    let same = caller.record().filter(|record| whose(record) == call.by);
    let record = same.ok_or_else(|| Refusal::of("reviewByNobody"))?;
    if matches!(caller, Caller::Off(_)) {
        return Err(Refusal::of("reviewByOff"));
    }
    let method = method_of(call).ok_or_else(|| Refusal::of("reviewUnfit"))?;
    let unreached = || Refusal::of("reviewOutOfReach");
    let pass = again(record)(method).map_err(|_| unreached())?;
    if !pass.holds(PROPOSE) {
        return Err(unreached());
    }
    Ok((pass, method))
}

pub(crate) fn asked(
    session: &Mutex<Session>,
    caller: Caller<'_>,
    (homes, here): (&Homes, &str),
    id: Ulid,
) -> Answer<Option<CallShown>> {
    let (shelf, call, stale, reads) = {
        let mut now = held(session);
        now.reload()?;
        let shelf = Shelf::of(&now.paths);
        let call = shelf.call(id).ok_or_else(gone)?;
        // They said yes and it was written, though it could not be taken out then: it is not offered twice.
        let made = call.agreed.as_deref().zip(method_of(&call));
        if let Some(made) =
            made.and_then(|(agreed, method)| write::landed(&now, method, &call.docs, agreed))
        {
            done(&shelf, id, made)?;
            return Ok(None);
        }
        let moved = |(id, print): (&DocId, &String)| {
            let kept = now.state.docs.get(id);
            let says = kept.and_then(|kept| docs::read(&now.paths.docs(), &kept.file).ok());
            says.is_none_or(|says| docs::print_of_text(&says) != *print)
        };
        let stale = call.docs.iter().any(moved);
        let reads =
            (caller.record().and_then(judging)).is_some_and(|pass| reads(&now, &pass, &call));
        (shelf, call, stale, reads)
    };
    let judged = answers(caller, &call).and_then(|(pass, method)| {
        let args = args_of(&shelf, &call)?;
        write::answered(session, &pass, homes, here, method, &args)
            .map_err(|fault| refusal(why::told_out(fault)))
    });
    let (question, shut) = match judged {
        // Everything says so already. That tells what its documents say, so only who reads them hears that it is done.
        Ok(said) if said["kind"] == "settled" => {
            match reads {
                true => done(&shelf, id, None)?,
                false => drop(shelf.let_go(id).map_err(unkept)?),
            }
            return Ok(None);
        }
        Ok(said) => (Some(said), None),
        Err(why) => (None, Some(why)),
    };
    Ok(Some(CallShown {
        review: Name::Called(id).to_string(),
        plugin: call.by.plugin.clone(),
        by: named_here(caller.record(), &call.by),
        provenance: provenance_of(caller.record(), &call),
        title: call.title,
        at: call.at.to_string(),
        print: call.print,
        question,
        stale,
        shut,
    }))
}

fn unkept(e: tisty_core::Error) -> Refusal {
    blamed(channel::STORE, "a decided call could not be taken out", e)
}

fn args_of(shelf: &Shelf, call: &Called) -> Answer<Value> {
    let args = shelf.args(call);
    args.and_then(|args| serde_json::from_str(&args).ok())
        .ok_or_else(|| Refusal::of("reviewUnfit"))
}

fn done(shelf: &Shelf, id: Ulid, made: Option<DocId>) -> Answer<()> {
    let settled = match made {
        Some(made) => shelf.settle_made(id, made),
        None => shelf.settle(id, true),
    };
    settled.map(|_| ()).map_err(unkept)
}

/// The yes to the question that ticket showed, which has to be of this very call.
pub(crate) fn taken(
    session: &Mutex<Session>,
    caller: Caller<'_>,
    (homes, here): (&Homes, &str),
    id: Ulid,
    ticket: &str,
) -> Answer<Written> {
    let _taking = Taking::begins(id).ok_or_else(gone)?;
    let shelf = Shelf::of(&held(session).paths);
    let call = shelf.call(id).ok_or_else(gone)?;
    let (pass, method) = answers(caller, &call)?;
    let args = args_of(&shelf, &call)?;
    let leaves = write::agreed_in(pass.id(), ticket, method, &args)
        .ok_or_else(|| Refusal::of("reviewChanged"))?;
    if let Some(leaves) = leaves {
        let agreed = shelf.agree_call(id, &leaves);
        agreed.map_err(|e| blamed(channel::STORE, "a yes could not be kept", e))?;
    }
    let let_in = |method| pass.also(method);
    let written = write::write(session, (pass.id(), &let_in), homes, here, ticket)
        .map_err(|why| Refusal::of(crate::plugins::kept::why::undone(why)))?;
    // Written already: one that could not be taken out is told apart the next time it is opened.
    let made = written.id.as_deref();
    let made = made.and_then(|file| doc_named(&held(session).state, file).map(|kept| kept.id));
    let _ = done(&shelf, id, made);
    Ok(written)
}

/// Only the one the person saw.
pub(crate) fn left(now: &Session, id: Ulid, print: &str) -> Answer<()> {
    let taking = taking();
    if taking.contains(&id) {
        return Err(gone());
    }
    let shelf = Shelf::of(&now.paths);
    let call = shelf.call(id).ok_or_else(gone)?;
    if call.print != print {
        return Err(Refusal::of("reviewChanged"));
    }
    match shelf.settle(id, false).map_err(unkept)? {
        true => Ok(()),
        false => Err(gone()),
    }
}

/// Whoever left it, and whether it is on.
fn caller_of(session: &Mutex<Session>, approved: &Approved, id: Ulid) -> Option<(Installed, bool)> {
    let now = held(session);
    let plugin = Shelf::of(&now.paths).call(id)?.by.plugin;
    let on = approved.record(&plugin).map(|record| (record, true));
    let there = || tisty_plugin::approved::record(&now.paths.plugins(), &plugin);
    on.or_else(|| there().map(|record| (record, false)))
}

fn as_caller(found: Option<&(Installed, bool)>) -> Caller<'_> {
    match found {
        Some((record, true)) => Caller::On(record),
        Some((record, false)) => Caller::Off(record),
        None => Caller::Gone,
    }
}

/// The window sends here what it has no hand of the person for: Tisty, not the window, says whether it may wait.
#[tauri::command(async)]
pub fn plugin_call_left(
    app: tauri::AppHandle,
    session: tauri::State<'_, Mutex<Session>>,
    approved: tauri::State<'_, Approved>,
    id: String,
    method: String,
    args: Value,
) -> Result<Settled, Fault> {
    let record = approved.record(&id).ok_or(Refused::Stopped)?;
    let method = Method::named(&method)
        .filter(|one| write::waits(*one))
        .ok_or(Refused::Unknown)?;
    let pass = again(&record)(method)?;
    let done = leave(&session, &pass, method, &args).map_err(why::told_out)?;
    if done.answer == Outcome::Waiting {
        laid(&app);
    }
    Ok(done)
}

#[tauri::command(async)]
pub fn call_shown(
    window: tauri::WebviewWindow,
    session: tauri::State<'_, Mutex<Session>>,
    approved: tauri::State<'_, Approved>,
    review: String,
) -> Answer<Option<CallShown>> {
    use tauri::Manager;
    only(&window, "main")?;
    let id = id_of(&review)?;
    let found = caller_of(&session, &approved, id);
    let (homes, here) = (agents_sync::homes()?, agents_sync::here());
    let shown = asked(&session, as_caller(found.as_ref()), (&homes, &here), id)?;
    if shown.is_none() {
        laid(window.app_handle());
    }
    Ok(shown)
}

#[tauri::command(async)]
pub fn call_take(
    window: tauri::WebviewWindow,
    session: tauri::State<'_, Mutex<Session>>,
    approved: tauri::State<'_, Approved>,
    review: String,
    ticket: String,
) -> Answer<Written> {
    use tauri::Manager;
    only(&window, "main")?;
    let id = id_of(&review)?;
    let found = caller_of(&session, &approved, id);
    let _asked = crate::UNFINISHED.after();
    if let Some((record, true)) = &found {
        crate::plugins::asking::letting::allowed_now(&session, record)
            .map_err(|why| Refusal::of(crate::plugins::kept::why::undone(why)))?;
    }
    let (homes, here) = (agents_sync::homes()?, agents_sync::here());
    let written = taken(
        &session,
        as_caller(found.as_ref()),
        (&homes, &here),
        id,
        &ticket,
    )?;
    crate::to_window::wrote_beyond(window.app_handle());
    laid(window.app_handle());
    Ok(written)
}
