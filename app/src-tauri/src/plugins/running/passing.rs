//! What the person said of the passwords found in each place, for them to look at and take back.

use std::collections::BTreeMap;
use std::sync::Mutex;

use serde::Serialize;
use tauri::Manager;

use super::setup::main_or_its_own;
use crate::plugins::door::passing::let_go;
use crate::plugins::kept::given_sites::private_of;
use crate::plugins::kept::mirrors::waking::{Wake, noted, wake};
use crate::plugins::kept::passing::kept::{self, Kept};
use crate::plugins::kept::passing::{Toward, Word};
use crate::{Answer, Refusal};

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct KeptShown {
    toward: Toward,
    place: String,
    title: String,
    /// Of whatever comes from there, when they said so.
    word: Option<Word>,
    /// How many files of it they said something of apart.
    files: usize,
}

fn by_place(all: Vec<Kept>) -> Vec<KeptShown> {
    let mut shown: BTreeMap<(Toward, String), KeptShown> = BTreeMap::new();
    for one in all {
        let row = shown
            .entry((one.toward, one.place.clone()))
            .or_insert_with(|| KeptShown {
                toward: one.toward,
                place: one.place,
                title: String::new(),
                word: None,
                files: 0,
            });
        row.title = one.title;
        match one.about {
            Some(_) => row.files += 1,
            None => row.word = Some(one.word),
        }
    }
    shown.into_values().collect()
}

/// What was said of each place, on this computer.
#[tauri::command(async)]
pub fn plugin_passing_kept(
    id: String,
    session: tauri::State<'_, Mutex<crate::Session>>,
) -> Answer<Vec<KeptShown>> {
    let private = private_of(&session, &id)?;
    let all = kept::all(&private, &id).map_err(|_| Refusal::of("unwritable"))?;
    Ok(by_place(all))
}

/// Asked again from the next time on.
#[tauri::command(async)]
pub fn plugin_passing_forget(
    window: tauri::WebviewWindow,
    id: String,
    toward: Toward,
    place: String,
    session: tauri::State<'_, Mutex<crate::Session>>,
) -> Answer<()> {
    main_or_its_own(&window, &id)?;
    let private = private_of(&session, &id)?;
    let_go(window.app_handle(), &private, (&id, &place), Some(toward))
        .map_err(|_| Refusal::of("unwritable"))?;
    // What was to stay in for it waits to be asked again.
    noted(window.app_handle());
    wake(window.app_handle(), Wake::Look);
    Ok(())
}

#[cfg(test)]
#[path = "passing_test.rs"]
mod tests;
