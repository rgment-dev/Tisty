use std::collections::BTreeSet;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU8, Ordering};

use tisty_core::State;
use tisty_core::event::{Layer, Written};
use tisty_plugin::calls::Fault;
use tisty_plugin::record::Installed;

use crate::Session;
use crate::plugins::door::hears::heard;
use crate::plugins::door::news::{Stands, docs_told, stands, told, with_twins};
use crate::plugins::kept::approved::Approved;
use crate::plugins::kept::found::caught_up;
use crate::to_window::{Saved, ToWindow};

const LAYERS: [Layer; 2] = [Layer::Tasks, Layer::Docs];

const fn bit(layer: Layer) -> u8 {
    match layer {
        Layer::Tasks => 1,
        Layer::Docs => 2,
    }
}

// Zero until a plugin hears a kind the core writes, so the watch does nothing more for plugins until then.
#[derive(Default)]
pub struct Hearing(AtomicU8);

impl Hearing {
    pub fn set(&self, kinds: &[String]) {
        let wanted = LAYERS
            .iter()
            .filter(|layer| kinds.iter().any(|kind| kind == layer.name()))
            .fold(0, |all, layer| all | bit(*layer));
        self.0.store(wanted, Ordering::Release);
    }

    pub fn any(&self) -> bool {
        self.0.load(Ordering::Acquire) != 0
    }

    pub fn heard(&self, written: &BTreeSet<Layer>) -> Vec<&'static str> {
        let wanted = self.0.load(Ordering::Acquire);
        written
            .iter()
            .filter(|layer| wanted & bit(**layer) != 0)
            .map(|layer| layer.name())
            .collect()
    }
}

pub(crate) fn types_judged((was, now): (&State, &State)) -> bool {
    let of = |state: &State| (state.policies.told_by_doc_policy, state.diary_open);
    was.policies.kinds != now.policies.kinds || of(was) != of(now)
}

pub fn wanted(app: &tauri::AppHandle) -> bool {
    use tauri::Manager;
    app.try_state::<Hearing>()
        .is_some_and(|hearing| hearing.any())
}

/// What is said of a save, if any plugin hears it, once the session they read from holds it too.
pub(crate) fn news(
    session: &Mutex<Session>,
    (hearing, approved): (&Hearing, &Approved),
    written: &Written,
    before: &Stands,
    (was, state): (&State, &State),
) -> Result<Option<Saved>, Fault> {
    let now = stands(state);
    let written = &with_twins(written, before, &now);
    let kinds = hearing.heard(&written.layers);
    if kinds.is_empty() {
        return Ok(None);
    }
    caught_up(session)?;
    let mut saved = Saved {
        kinds,
        ..Saved::default()
    };
    if saved.kinds.contains(&Layer::Tasks.name()) {
        saved.tasks = hearing_of(approved, Layer::Tasks.name())
            .iter()
            .filter_map(|record| {
                let told = told(record, written, (before, &now), (was, state))?;
                Some((record.id.clone(), told))
            })
            .collect();
    }
    if saved.kinds.contains(&Layer::Docs.name()) {
        saved.docs = hearing_of(approved, Layer::Docs.name())
            .into_iter()
            .filter_map(|record| {
                let told = docs_told(&record, written, was, state)?;
                Some((record.id, told))
            })
            .collect();
    }
    Ok(Some(saved))
}

fn hearing_of(approved: &Approved, kind: &str) -> Vec<Installed> {
    let hears = |record: &Installed| heard(record).iter().any(|one| one == kind);
    approved.records().into_iter().filter(hears).collect()
}

/// Whether it was told, or had nothing to tell: what could not be read yet is told with the next save or round.
pub fn tell(
    app: &tauri::AppHandle,
    written: &Written,
    before: &Stands,
    states: (&State, &State),
) -> bool {
    use tauri::Manager;
    let (Some(session), Some(hearing), Some(approved)) = (
        app.try_state::<Mutex<Session>>(),
        app.try_state::<Hearing>(),
        app.try_state::<Approved>(),
    ) else {
        return true;
    };
    match news(&session, (&hearing, &approved), written, before, states) {
        Ok(Some(saved)) => {
            let _ = ToWindow::Saved(saved).everywhere(app);
            true
        }
        said => said.is_ok(),
    }
}

#[tauri::command]
pub fn plugins_hear(kinds: Vec<String>, hearing: tauri::State<'_, Hearing>) {
    hearing.set(&kinds);
}

#[cfg(test)]
#[path = "events_test.rs"]
mod tests;
