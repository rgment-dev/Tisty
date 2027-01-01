use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use serde_json::Value;
use tisty_core::State;
use tisty_core::api::documents::address;
use tisty_core::api::documents::docs::print_of_text;
use tisty_core::model::Kept;
use tisty_plugin::bridge::Method;
use tisty_plugin::calls::docs::DocsOpenLink;
use tisty_plugin::calls::fault::Fault;
use tisty_plugin::calls::{Refused, read};
use url::Url;

use crate::plugin_bridge::agents::again;
use crate::plugin_bridge::calls::Calls;
use crate::plugin_bridge::words::{Words, read_whole};
use crate::plugins::Pass;
use crate::plugins::asking::letting;
use crate::plugins::asking::opening::{Stands, at_ease, shown_first};
use crate::plugins::kept::approved::Approved;
use crate::plugins::kept::found::{caught_up, doc_named};
use crate::plugins::kept::why;
use crate::{Session, held};

const OPENS: &str = "ui.open";

/// What a link of a document opens: what its address names, or the widget of its card, by its words.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Aimed {
    To(String),
    Widget(String),
}

// Told to the window alone: the plugin says which link of a document it reads, and never sees or picks the address.
fn aimed(
    state: &State,
    docs: &Path,
    pass: &Pass,
    words: Option<&Words<'_>>,
    args: &Value,
) -> Result<Aimed, Fault> {
    led(state, pass, args, &|file| read_whole(docs, file, words)).map(|led| led.to)
}

/// Where a link leads and the very words it was read in, so who wrote them is told of those and no others.
struct Led<'a> {
    to: Aimed,
    kept: &'a Kept,
    whole: String,
}

fn led<'a>(
    state: &'a State,
    pass: &Pass,
    args: &Value,
    read_doc: &dyn Fn(&str) -> Result<String, Fault>,
) -> Result<Led<'a>, Fault> {
    pass.needs(OPENS)?;
    let DocsOpenLink { id, print, link } = read(args)?;
    let kept = doc_named(state, id.as_str())
        .filter(|kept| pass.reads(state, kept))
        .ok_or(Refused::Missing)?;
    let whole = read_doc(&kept.file)?;
    if print_of_text(&whole) != print {
        return Err(Refused::Changed.into());
    }
    let at = usize::try_from(link).map_err(|_| Refused::Missing)?;
    let to = tisty_markdown::link_at(&whole, at)
        .map(Aimed::To)
        .or_else(|| tisty_markdown::diagrams::widget_at(&whole, at).map(Aimed::Widget))
        .ok_or(Refused::Missing)?;
    Ok(Led { to, kept, whole })
}

/// Whether the person typed in Tisty all the document says now. What nobody can tell, or came through a plugin, they did not.
/// The page of a task opens with the words of the task, which anyone may have written.
fn by_the_person(kept: &Kept, whole: &str) -> bool {
    !kept.guest
        && !kept.talked
        && kept.task_of.is_none()
        && kept.step_of.is_none()
        && kept.print.as_deref() == Some(print_of_text(whole).as_str())
        && kept.hands.is_empty()
}

// The page keeps what it was drawn as long as it likes, so what it may show is looked at again each time.
fn still_cites(
    state: &State,
    docs: &Path,
    pass: &Pass,
    words: Option<&Words<'_>>,
    (doc, to): (&str, &str),
) -> Result<(), Fault> {
    let kept = doc_named(state, doc)
        .filter(|kept| pass.reads(state, kept))
        .ok_or(Refused::Missing)?;
    let whole = read_whole(docs, &kept.file, words)?;
    tisty_markdown::cites(&whole, to)
        .then_some(())
        .ok_or_else(|| Refused::Missing.into())
}

fn now_of(session: &Mutex<Session>) -> (Arc<State>, PathBuf) {
    if held(session).behind() {
        let _ = caught_up(session);
    }
    let now = held(session);
    (Arc::clone(&now.state), now.paths.docs())
}

#[tauri::command(async)]
pub fn plugin_link(
    session: tauri::State<'_, Mutex<Session>>,
    approved: tauri::State<'_, Approved>,
    id: String,
    args: Value,
) -> Result<Aimed, Fault> {
    let record = approved.record(&id).ok_or(Refused::Stopped)?;
    let (state, docs) = now_of(&session);
    let pass = again(&record)(Method::DocsGet)?;
    let words = Words::of(&session, pass.whole());
    aimed(&state, &docs, &pass, Some(&words), &args).map_err(why::told_out)
}

/// Opens in the browser the link a plugin named. The person sees the whole address first, unless they wrote it.
#[tauri::command]
pub async fn plugin_follow(
    app: tauri::AppHandle,
    approved: tauri::State<'_, Approved>,
    calls: tauri::State<'_, Calls>,
    id: String,
    call: String,
    args: Value,
) -> Result<(), Fault> {
    let record = approved.record(&id).ok_or(Refused::Stopped)?;
    let pass = again(&record)(Method::DocsGet)?;
    at_ease(app, &calls, &call, (pass, args), followed).await
}

fn followed(
    app: &tauri::AppHandle,
    pass: &Pass,
    args: &Value,
    left: &dyn Fn() -> bool,
) -> Result<(), Fault> {
    use tauri::Manager;
    let session = app.state::<Mutex<Session>>();
    let approved = app.state::<Approved>();
    let (state, docs) = now_of(&session);
    let words = Words::of(&session, pass.whole());
    let read_doc = |file: &str| read_whole(&docs, file, Some(&words));
    let Led { to, kept, whole } = led(&state, pass, args, &read_doc)?;
    let Aimed::To(to) = to else {
        return Err(Refused::Missing.into());
    };
    let theirs = by_the_person(kept, &whole);
    if let Some(doc) = address::doc_asked(&to) {
        crate::viewing::to_doc(app, doc);
        return Ok(());
    }
    let to = Url::parse(to.trim()).map_err(|_| Refused::Failed)?;
    // One that talked with an agent and may not ask sends nothing, not even an address the person wrote.
    letting::allowed_now(&session, pass.whole())?;
    if theirs {
        return crate::linking::sent_out(to.as_str()).map_err(|_| Refused::Failed.into());
    }
    let gone = || left() || !pass.stands(&approved);
    let stands = Stands::of(kept, pass.id());
    shown_first(app, pass.whole(), (to, stands), &gone).map(drop)
}

/// Whether that plugin still reads a document, and the document still links to that address.
#[tauri::command(async)]
pub fn plugin_cites(
    session: tauri::State<'_, Mutex<Session>>,
    approved: tauri::State<'_, Approved>,
    id: String,
    doc: String,
    to: String,
) -> Result<(), Fault> {
    let record = approved.record(&id).ok_or(Refused::Stopped)?;
    let (state, docs) = now_of(&session);
    let pass = again(&record)(Method::DocsDraw)?;
    let words = Words::of(&session, pass.whole());
    still_cites(&state, &docs, &pass, Some(&words), (&doc, &to)).map_err(why::told_out)
}

#[cfg(test)]
#[path = "followed_test.rs"]
mod tests;
