//! What the drafts of a page do once it is gone.

use std::time::Duration;

use tauri::{AppHandle, Manager};
use tisty_plugin::record::Installed;

use super::pass::again;
use crate::plugins::calls::drafts::pages::{before, saved_alone};
use crate::plugins::kept::approved::Approved;
use crate::plugins::kept::drafts::{AREA, Drafts, SavesAlone, id_in, key_of, writer};
use crate::plugins::kept::synced::whose;
use crate::plugins::kept::watches::moved;

/// How what no page asks for is saved.
pub const SAVES_ALONE: SavesAlone = SavesAlone {
    left,
    open: all_gone,
    window: window_gone,
};

/// What a plugin held when Tisty was cut or closed goes where it was going.
fn left(app: &AppHandle, record: &Installed) {
    before(app, &key_of(&whose(record)), &record.id, again(record));
}

/// Pages that are gone: each draft no other page has open does what its last one said.
fn gone(app: &AppHandle, pages: impl Fn(&str) -> bool) {
    let _asked = crate::UNFINISHED.after();
    let drafts = app.state::<Drafts>();
    for (key, id) in drafts.held.closed(pages) {
        let record = app.state::<Approved>().record(id_in(&key));
        match record.filter(|one| key_of(&whose(one)) == key) {
            Some(record) => saved_alone(app, again(&record), std::iter::once(id.as_str())),
            // Closed or changing right now: looked at again once it is back.
            None => drafts.begins_again(&key),
        }
    }
}

fn all_gone(app: &AppHandle, within: Duration) {
    let app = app.clone();
    let (done, ended) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        gone(&app, |_| true);
        let _ = done.send(());
    });
    let _ = ended.recv_timeout(within);
}

/// The window says a page of its own is gone, once all the page had asked is answered.
#[tauri::command(async)]
pub fn plugin_page_gone(window: tauri::WebviewWindow, page: String) {
    let page = writer(window.label(), Some(&page));
    gone(window.app_handle(), |one| one == page);
}

/// That page was given again all that a document or its entries say, each by its print.
#[tauri::command(async)]
pub fn plugin_page_read(
    window: tauri::WebviewWindow,
    approved: tauri::State<'_, Approved>,
    drafts: tauri::State<'_, Drafts>,
    id: String,
    page: String,
    prints: Vec<String>,
) {
    if let Some(record) = approved.record(&id) {
        let page = writer(window.label(), Some(&page));
        for print in &prints {
            drafts
                .held
                .read_again(&key_of(&whose(&record)), &page, print);
        }
    }
}

/// A window went with all its pages, which had no time to say so. Told on the thread of the windows, which never waits.
fn window_gone(app: &AppHandle, label: &str) {
    let (app, window, label) = (app.clone(), label.to_owned(), writer(label, None));
    std::thread::spawn(move || {
        for key in app.state::<Drafts>().let_go(&window) {
            moved(&app, AREA, Some(id_in(&key)));
        }
        gone(&app, |one| one.starts_with(&label));
    });
}
