use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use serde_json::Value;
use tisty_core::State;
use tisty_core::api::documents::address;
use tisty_core::api::documents::docs::print_of_text;
use tisty_core::model::{Hand, Kept};
use tisty_plugin::bridge::{Method, holds};
use tisty_plugin::calls::docs::DocsOpenLink;
use tisty_plugin::calls::fault::Fault;
use tisty_plugin::calls::{Refused, read};
use tisty_plugin::record::Installed;
use url::Url;

use super::calls::Calls;
use super::entries::reached;
use super::words::Words;
use super::{admitted, caught_up, lacks, read_whole, why};
use crate::plugin_sends::{Answered, Door, Heard, Leaves, Leaving, Link, To};
use crate::plugins::door::reach::doc_reached;
use crate::plugins::kept::approved::Approved;
use crate::plugins::kept::found::doc_named;
use crate::{Session, held, plugin_letting, plugin_sends, plugin_sites};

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
    record: &Installed,
    words: Option<&Words<'_>>,
    args: &Value,
) -> Result<Aimed, Fault> {
    led(state, record, args, &|file| read_whole(docs, file, words)).map(|led| led.to)
}

/// Where a link leads and the very words it was read in, so who wrote them is told of those and no others.
struct Led<'a> {
    to: Aimed,
    kept: &'a Kept,
    whole: String,
}

fn led<'a>(
    state: &'a State,
    record: &Installed,
    args: &Value,
    read_doc: &dyn Fn(&str) -> Result<String, Fault>,
) -> Result<Led<'a>, Fault> {
    admitted(record, Method::DocsGet)?;
    if !holds(record, OPENS) {
        return Err(lacks::of(record, OPENS).into());
    }
    let DocsOpenLink { id, print, link } = read(args)?;
    let kept = doc_named(state, id.as_str())
        .filter(|kept| doc_reached(state, record, kept))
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

/// Whose words the link stands in, as far as the plugin that asks is told apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stands {
    /// In a text of its own.
    InItsText,
    /// In a document it wrote in and the person did not approve since, or in the page of a task or a step: it opens with
    /// words of theirs, which may be the plugin's.
    ItMayHaveWritten,
    InADocument,
}

impl Stands {
    fn of(kept: &Kept, plugin: &str) -> Self {
        let its = |hand: &Hand| matches!(hand, Hand::Plugin(id) | Hand::Sheet(id) if id == plugin);
        let of_a_task = kept.task_of.is_some() || kept.step_of.is_some();
        match of_a_task || kept.hands.iter().any(its) {
            true => Self::ItMayHaveWritten,
            false => Self::InADocument,
        }
    }

    /// An address the plugin may have made is seen each time: no site of it is let through.
    fn every_time(self) -> bool {
        self != Self::InADocument
    }
}

/// `always`: whether the person may let every link to that site through. One that talked with an agent never gets it, nor
/// does a link in words of the plugin.
struct Opening {
    to: Url,
    own_words: bool,
    always: bool,
}

impl Leaves for Opening {
    fn leaving(&self) -> Leaving {
        Leaving {
            to: To::browser(&self.to),
            items: Vec::new(),
            with_key: None,
        }
    }

    fn link(&self) -> Option<Link> {
        Some(Link {
            site: plugin_sites::plain(&self.to).filter(|_| self.always),
            own_words: self.own_words,
        })
    }
}

/// What the person already let through, or the address they are to see first. With `seen`, each one is: a plugin that
/// talked with an agent, or that wrote the words, may have made the address.
fn let_through(private: &Path, id: &str, to: &Url, seen: bool) -> bool {
    !seen
        && plugin_sites::plain(to)
            .is_some_and(|site| plugin_sites::always(private, id).contains(&site))
        && !plugin_sends::holds_a_key(&To::browser(to))
}

/// What the person is shown before an address opens, or nothing where they let it through.
fn to_show(private: &Path, id: &str, (to, stands): (&Url, Stands), talks: bool) -> Option<Opening> {
    let seen = talks || stands.every_time();
    (!let_through(private, id, to, seen)).then(|| Opening {
        to: to.clone(),
        own_words: stands == Stands::InItsText,
        always: !seen,
    })
}

// The page keeps what it was drawn as long as it likes, so what it may show is looked at again each time.
fn still_cites(
    state: &State,
    docs: &Path,
    record: &Installed,
    words: Option<&Words<'_>>,
    (doc, to): (&str, &str),
) -> Result<(), Fault> {
    admitted(record, Method::DocsDraw)?;
    let (kept, _) = reached(state, record, doc)?;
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
    let words = Words::of(&session, &record);
    aimed(&state, &docs, &record, Some(&words), &args).map_err(why::told_out)
}

/// Opens in the browser the link a plugin named. The person sees the whole address first, unless they wrote it.
#[tauri::command]
pub async fn plugin_follow(
    app: tauri::AppHandle,
    calls: tauri::State<'_, Calls>,
    id: String,
    call: String,
    args: Value,
) -> Result<(), Fault> {
    at_ease(app, &calls, (&id, &call), args, followed).await
}

/// What a link asks for, and whether whoever asked is still there to hear it.
pub type Follows<T> =
    fn(&tauri::AppHandle, &Installed, &Value, &dyn Fn() -> bool) -> Result<T, Fault>;

/// The person takes the time they need, so it holds no thread the window needs.
pub async fn at_ease<T: Send + 'static>(
    app: tauri::AppHandle,
    calls: &Calls,
    (id, call): (&str, &str),
    args: Value,
    follows: Follows<T>,
) -> Result<T, Fault> {
    use tauri::Manager;
    let record = app.state::<Approved>().record(id).ok_or(Refused::Stopped)?;
    let asked = Arc::new((record, args));
    super::calls::until_free(calls, (id, call), None, |ticket| {
        let (app, asked) = (app.clone(), Arc::clone(&asked));
        let work = tauri::async_runtime::spawn_blocking(move || {
            let (record, args) = &*asked;
            follows(&app, record, args, &|| ticket.stopped()).map_err(why::told_out)
        });
        async { work.await.map_err(|_| Refused::Failed)? }
    })
    .await
}

fn followed(
    app: &tauri::AppHandle,
    record: &Installed,
    args: &Value,
    left: &dyn Fn() -> bool,
) -> Result<(), Fault> {
    use tauri::Manager;
    let session = app.state::<Mutex<Session>>();
    let approved = app.state::<Approved>();
    let (state, docs) = now_of(&session);
    let words = Words::of(&session, record);
    let read_doc = |file: &str| read_whole(&docs, file, Some(&words));
    let Led { to, kept, whole } = led(&state, record, args, &read_doc)?;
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
    plugin_letting::allowed_now(&session, record)?;
    if theirs {
        return crate::linking::sent_out(to.as_str()).map_err(|_| Refused::Failed.into());
    }
    let gone = || left() || !approved.stands(record, Method::DocsGet);
    let stands = Stands::of(kept, &record.id);
    shown_first(app, record, (to, stands), &gone).map(drop)
}

/// Opens an address once the person saw it whole, or at once where they let that site through. Whether it opened.
/// One that talked with an agent has each one shown, and so has one in words of the plugin, whatever they let through before.
pub fn shown_first(
    app: &tauri::AppHandle,
    record: &Installed,
    (to, stands): (Url, Stands),
    stopped: &dyn Fn() -> bool,
) -> Result<bool, Fault> {
    use tauri::Manager;
    let session = app.state::<Mutex<Session>>();
    let private = held(&session).paths.private();
    let talks = plugin_letting::allowed_now(&session, record)?;
    if let Some(opening) = to_show(&private, &record.id, (&to, stands), talks) {
        let who = crate::answers::plugins::who(record);
        let heard = Heard {
            tell: &|| plugin_sends::tell(app),
            stopped: &|| stopped() || plugin_letting::allowed_now(&session, record).is_err(),
        };
        let door = app.state::<Door>();
        let Answered::Let(pass) = door.out(who, true, opening, heard)? else {
            return Ok(false);
        };
        let always = pass.always();
        let Opening { to, .. } = pass.spent();
        if let Some(site) = plugin_sites::plain(&to).filter(|_| always)
            && let Err(why) = plugin_sites::keep(&private, &record.id, &site)
        {
            log::warn!("a site a plugin may always open could not be kept: {why}");
        }
    }
    crate::linking::sent_out(to.as_str())
        .map(|()| true)
        .map_err(|_| Refused::Failed.into())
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
    let words = Words::of(&session, &record);
    still_cites(&state, &docs, &record, Some(&words), (&doc, &to)).map_err(why::told_out)
}

#[cfg(test)]
#[path = "plugin_bridge_aimed_test.rs"]
mod tests;
