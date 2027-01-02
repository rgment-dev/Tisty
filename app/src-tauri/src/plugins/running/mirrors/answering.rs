//! What the person answers, from a window, of what waits in a mirror.

use std::sync::Mutex;

use tauri::Manager;
use tisty_core::api::syncing::mirror::{Answer as Told, Book, unsigned};
use tisty_plugin::calls::Refused;
use tisty_plugin::record::Installed;
use tisty_plugin::watching::MIRROR;

use crate::plugins::door::mirrors::as_it_stands;
use crate::plugins::kept::approved::Approved;
use crate::plugins::kept::from_window::{main_or_its_own, only};
use crate::plugins::kept::mirrors::clashes::{
    Asks, Chosen, ClashTold, Keep, Seen, Shown, Spotted, Table, name,
};
use crate::plugins::kept::mirrors::here::{Ground, named};
use crate::plugins::kept::mirrors::keys::Unsaid;
use crate::plugins::kept::mirrors::list::Looked;
use crate::plugins::kept::mirrors::waking::{Wake, noted, wake};
use crate::plugins::kept::placed::standing::on_this_computer;
use crate::plugins::kept::watches;
use crate::{Answer, Refusal, Session};

/// `wanted` are all the plugins the person wants on, whoever's the mirror is.
pub(super) fn on_table<T>(
    session: &Mutex<Session>,
    wanted: impl FnOnce(&Looked) -> Vec<Installed>,
    look: impl FnOnce(&Table<'_>) -> Answer<T>,
) -> Answer<T> {
    // A store nobody can read now is no reason to stop: what was read last still tells which two they are.
    let _ = crate::session::caught_up(session);
    let looked = Looked::of(session);
    let records = wanted(&looked);
    laid_out(&looked, &records, look)
}

pub(super) fn laid_out<T>(
    looked: &Looked,
    records: &[Installed],
    look: impl FnOnce(&Table<'_>) -> Answer<T>,
) -> Answer<T> {
    let failed = || Refusal::of("clashUnread");
    let book = looked.book().map_err(|_| failed())?;
    let told = on_this_computer(|on| {
        let ground = Ground::of(
            on,
            &looked.paths,
            (as_it_stands, records),
            named(&looked.state),
        );
        let laid = ground.laid(&looked.state, &looked.here, &book);
        look(&Table::of((looked, &ground, &book), records, &laid.due))
    });
    told.ok_or_else(failed)?
}

/// Besides the main window, the one Tisty has for a plugin, and there what waits in a mirror of that plugin alone.
pub(super) fn may_answer(
    window: &tauri::WebviewWindow,
    session: &Mutex<Session>,
    review: &str,
) -> Answer<()> {
    only(window, "main")
        .or_else(|_| main_or_its_own(window, &whose_is(session, Looked::wanted, review)?))
}

/// The plugin that keeps the mirror it waits in.
pub(crate) fn whose_is(
    session: &Mutex<Session>,
    wanted: impl FnOnce(&Looked) -> Vec<Installed>,
    review: &str,
) -> Answer<String> {
    on_table(session, wanted, |table| {
        let mut all = table.seen.iter().zip(&table.things);
        all.find(|(seen, one)| name(one.from, seen) == review)
            .and_then(|(_, one)| unsigned(one.from))
            .map(|(by, _, _)| by.plugin)
            .ok_or_else(|| Refusal::of("clashGone"))
    })
}

#[tauri::command(async)]
pub fn clash_shown(
    window: tauri::WebviewWindow,
    session: tauri::State<'_, Mutex<Session>>,
    review: String,
    bared: bool,
) -> Answer<Shown> {
    may_answer(&window, &session, &review)?;
    shown(&session, Looked::wanted, (&review, bared))
}

pub(crate) fn shown(
    session: &Mutex<Session>,
    wanted: impl FnOnce(&Looked) -> Vec<Installed>,
    (review, bared): (&str, bool),
) -> Answer<Shown> {
    on_table(session, wanted, |table| match table.asks(review) {
        _ if table.asks_of_keys(review) => Ok(Shown::Keys {
            review: review.to_owned(),
            asks: Asks::Keys,
        }),
        true => table
            .yes_shown(review, bared)
            .map(|one| Shown::Yes(Box::new(one))),
        false => table
            .shown(review, bared)
            .map(|one| Shown::Clash(Box::new(one))),
    })
}

#[tauri::command(async)]
pub fn clash_settle(
    window: tauri::WebviewWindow,
    session: tauri::State<'_, Mutex<Session>>,
    review: String,
    keep: Keep,
    seen: Seen,
) -> Answer<()> {
    may_answer(&window, &session, &review)?;
    let tells = settled(&session, Looked::wanted, (&review, keep, &seen))?;
    heard(window.app_handle(), tells);
    Ok(())
}

pub(super) fn heard(app: &tauri::AppHandle, tells: Option<String>) {
    if let Some(plugin) = tells {
        watches::moved(app, MIRROR, Some(&plugin));
    }
    noted(app);
}

/// Written down alone: the next round looks at both again and does it.
pub(crate) fn settled(
    session: &Mutex<Session>,
    wanted: impl FnOnce(&Looked) -> Vec<Installed>,
    (review, keep, saw): (&str, Keep, &Seen),
) -> Answer<Option<String>> {
    let chosen = on_table(session, wanted, |table| table.answered(review, keep, saw))?;
    written(session, chosen)
}

/// All of it or none: what one yes lets go is of one document.
pub(super) fn written(session: &Mutex<Session>, chosen: Chosen) -> Answer<Option<String>> {
    noted_down(&Looked::of(session), chosen.told)?;
    Ok(chosen.tells)
}

pub(super) fn noted_down(looked: &Looked, all: Vec<(Spotted, Told)>) -> Answer<()> {
    let failed = || Refusal::of("clashUnread");
    let machine = looked.machine().ok_or_else(failed)?;
    Book::change(&looked.home(), machine, |book| {
        for (one, told) in all {
            book.answer(one.spot(), told);
        }
    })
    .map_err(|_| failed())
}

/// What waits so in one document. It costs nothing where no mirror is kept.
#[tauri::command(async)]
pub fn clashes_told(
    window: tauri::WebviewWindow,
    session: tauri::State<'_, Mutex<Session>>,
    doc: String,
) -> Answer<Vec<ClashTold>> {
    only(&window, "main")?;
    if crate::held(&session).state.mirrors().next().is_none() {
        return Ok(Vec::new());
    }
    on_table(&session, Looked::wanted, |table| Ok(table.told(&doc)))
}

#[tauri::command(async)]
pub fn waiting_let(
    window: tauri::WebviewWindow,
    session: tauri::State<'_, Mutex<Session>>,
    review: String,
    print: String,
) -> Answer<()> {
    may_answer(&window, &session, &review)?;
    let tells = let_go(&session, Looked::wanted, (&review, &print))?;
    heard(window.app_handle(), tells);
    Ok(())
}

/// Written down alone: the next round looks at all of it again and does it.
pub(crate) fn let_go(
    session: &Mutex<Session>,
    wanted: impl FnOnce(&Looked) -> Vec<Installed>,
    (review, print): (&str, &str),
) -> Answer<Option<String>> {
    let chosen = on_table(session, wanted, |table| table.let_go(review, print))?;
    written(session, chosen)
}

/// Asked in the main window of Tisty, whoever's window it is asked from. Whether they said something.
#[tauri::command]
pub async fn mirror_keys_ask(window: tauri::WebviewWindow, review: String) -> Answer<bool> {
    // It waits for the person, however long they take.
    let asked = tauri::async_runtime::spawn_blocking(move || asked(&window, &review));
    asked.await.map_err(|_| Refusal::of("clashUnread"))?
}

fn asked(window: &tauri::WebviewWindow, review: &str) -> Answer<bool> {
    let app = window.app_handle();
    let session = app.state::<Mutex<Session>>();
    may_answer(window, &session, review)?;
    let Unsaid { plugin, from, all } =
        on_table(&session, Looked::wanted, |table| table.unsaid(review))?;
    let record = app.state::<Approved>().record(&plugin);
    let record = record.ok_or_else(|| Refusal::of("clashGone"))?;
    let stopped = || app.get_webview_window(window.label()).is_none();
    match crate::plugins::door::passing::asked_in_a_review(app, &record, &all, &from, &stopped) {
        Ok(_) => {}
        Err(Refused::Cancelled) => return Ok(false),
        Err(Refused::Changed) => return Err(Refusal::of("reviewChanged")),
        Err(Refused::Failed) => return Err(Refusal::of("unwritable")),
        Err(_) => return Err(Refusal::of("clashGone")),
    }
    let said = crate::plugins::door::passing::kept_of(app, &record, &from, &all[0]).is_some();
    if said {
        noted(app);
        wake(app, Wake::Look);
    }
    Ok(said)
}
