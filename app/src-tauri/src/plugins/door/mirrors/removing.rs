//! A mirror the person removes in Settings. It goes by the same road as the one its plugin asks to undo, and the plugin
//! may be turned off.

use std::sync::Mutex;

use serde::Serialize;
use tisty_plugin::bridge::holds;
use tisty_plugin::calls::mirror::MirrorDrop;
use tisty_plugin::record::Installed;

use crate::plugins::asking::mirrors::undoing::{self, Looks, OUT, Shown, Undoing, on_this_one};
use crate::plugins::door::mirrors::StandsNow;
use crate::plugins::kept::from_window::{self, record_of};
use crate::plugins::kept::mirrors::list::Looked;
use crate::plugins::kept::mirrors::pausing::{Who, unkept};
use crate::plugins::kept::synced::whose;
use crate::{Answer, Refusal, Session};

/// What the person is being shown, apart from what a plugin asks them: neither takes the place of the other.
#[derive(Default)]
pub struct Removing(Undoing);

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Removal {
    #[serde(flatten)]
    shown: Shown,
    /// Whether Tisty may take its files away too.
    may_take: bool,
}

fn ask(
    session: &Mutex<Session>,
    removing: &Removing,
    record: &Installed,
    window: &str,
    asked: &MirrorDrop,
    looks: Looks<'_>,
) -> Answer<Removal> {
    let shown = undoing::ask(
        session,
        &removing.0,
        &StandsNow::of(record),
        (window, Who::Person),
        asked,
        looks,
    );
    let shown = shown.map_err(|why| unkept(&why))?;
    let looked = Looked::of(session);
    let by = whose(record);
    let mut all = looked.state.mirrors();
    let one = all.find(|one| *one.whose == by && one.key == asked.mirror.as_str());
    let union = one.and_then(|one| one.union);
    Ok(Removal {
        shown,
        may_take: holds(record, OUT) && union.is_some_and(|union| union.ways.out),
    })
}

/// What removing it would do. Nothing is done until they say yes to what this tells.
#[tauri::command(async)]
pub fn plugin_mirror_removal(
    window: tauri::WebviewWindow,
    id: String,
    asked: MirrorDrop,
    removing: tauri::State<'_, Removing>,
    session: tauri::State<'_, Mutex<Session>>,
) -> Answer<Removal> {
    from_window::main_or_its_own(&window, &id)?;
    let record = record_of(&session, &id)?;
    crate::session::caught_up(&session).map_err(|_| Refusal::of("unwritable"))?;
    let looks = &on_this_one;
    ask(&session, &removing, &record, window.label(), &asked, looks)
}

#[tauri::command(async)]
pub fn plugin_mirror_remove(
    window: tauri::WebviewWindow,
    app: tauri::AppHandle,
    id: String,
    sheet: String,
    removing: tauri::State<'_, Removing>,
    session: tauri::State<'_, Mutex<Session>>,
) -> Answer<()> {
    from_window::main_or_its_own(&window, &id)?;
    let still = || record_of(&session, &id).ok();
    let asked = (&*id, &*sheet, window.label());
    let told = undoing::said_yes(&app, &removing.0, asked, &still);
    // Its plugin was changed or taken away meanwhile. Nothing of it was running for this.
    let told = told.map_err(|why| match why.code {
        "stopped" => Refusal::of("undoneChanged"),
        _ => why,
    });
    told.map(|_| ())
}

#[cfg(test)]
#[path = "removing_test.rs"]
mod tests;
