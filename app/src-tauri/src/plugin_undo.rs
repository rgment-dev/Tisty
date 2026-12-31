use std::collections::VecDeque;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use serde::Serialize;
use tisty_core::text::{one_line, plainly};
use tisty_plugin::manifest::hidden_or_reordering;
use tisty_plugin::record::Installed;
use ulid::Ulid;

use crate::to_window::ToWindow;
use crate::{Answer, Refusal};

/// As many as one plugin may do in a row and the notice counts.
pub const MOST_EACH: usize = 2_000;

/// What was done, as the notice words it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
#[expect(dead_code, reason = "each call that can be undone brings its own")]
pub enum Did {
    FileKept,
    TaskChanged,
    TaskClosed,
    TaskReopened,
    DocMade,
    DocChanged,
    DocMoved,
    DocArchived,
    FolderMade,
    /// Entries taken out of that document.
    EntriesGone,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Done {
    pub did: Did,
    pub title: String,
    /// How many, of what comes by several at once.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub count: Option<usize>,
}

impl Done {
    #[cfg_attr(
        not(any(test, tisty_flag = "plugin_api_next")),
        expect(dead_code, reason = "only the calls of the next minor use it")
    )]
    pub fn new(did: Did, title: &str) -> Self {
        Self {
            did,
            title: as_seen(title),
            count: None,
        }
    }

    #[cfg(tisty_flag = "plugin_api_next")]
    pub fn several(self, count: usize) -> Self {
        Self {
            count: Some(count),
            ..self
        }
    }
}

/// What a plugin calls something, on one line and with nothing that hides or turns around what the person reads.
#[cfg_attr(
    not(any(test, tisty_flag = "plugin_api_next")),
    expect(dead_code, reason = "only the calls of the next minor use it")
)]
pub fn as_seen(said: &str) -> String {
    plainly(&one_line(said))
        .chars()
        .filter(|one| !hidden_or_reordering(*one))
        .collect()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Offered {
    pub plugin: String,
    pub ticket: String,
    pub done: Vec<Done>,
}

pub type Back = Arc<dyn Fn(&tauri::AppHandle) -> Answer<()> + Send + Sync>;

struct Held<B> {
    plugin: String,
    ticket: String,
    back: B,
}

/// How to take back what plugins did, each way under a ticket that only Tisty's window ever holds.
pub struct Offers<B>(Mutex<VecDeque<Held<B>>>);

pub type Undoing = Offers<Back>;

impl<B> Default for Offers<B> {
    fn default() -> Self {
        Self(Mutex::default())
    }
}

impl<B: Clone> Offers<B> {
    fn all(&self) -> MutexGuard<'_, VecDeque<Held<B>>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn keep(&self, held: Held<B>) {
        let mut all = self.all();
        // One plugin that never stops writing pushes out its own oldest, never those of another.
        if all.iter().filter(|one| one.plugin == held.plugin).count() >= MOST_EACH
            && let Some(oldest) = all.iter().position(|one| one.plugin == held.plugin)
        {
            all.remove(oldest);
        }
        all.push_back(held);
    }

    pub fn add(&self, plugin: &str, done: Vec<Done>, back: B) -> Offered {
        let ticket = Ulid::generate().to_string();
        self.keep(Held {
            plugin: plugin.to_owned(),
            ticket: ticket.clone(),
            back,
        });
        Offered {
            plugin: plugin.to_owned(),
            ticket,
            done,
        }
    }

    /// Taken out while it runs, so a second press never undoes twice; one that fails goes back, to be tried again.
    pub fn undone(&self, ticket: &str, run: impl FnOnce(&B) -> Answer<()>) -> Answer<()> {
        let held = {
            let mut all = self.all();
            let at = all.iter().position(|one| one.ticket == ticket);
            at.and_then(|at| all.remove(at))
        }
        .ok_or_else(|| Refusal::of("undoGone"))?;
        run(&held.back).inspect_err(|_| self.keep(held))
    }

    pub fn forget(&self, tickets: &[String]) {
        self.all().retain(|one| !tickets.contains(&one.ticket));
    }
}

/// Tells the person what a plugin did, with a way to take it back. `back` judges for itself whether it still can.
#[cfg_attr(
    not(tisty_flag = "plugin_api_next"),
    expect(dead_code, reason = "only the calls of the next minor use it")
)]
pub fn offer(
    app: &tauri::AppHandle,
    record: &Installed,
    done: Vec<Done>,
    back: impl Fn(&tauri::AppHandle) -> Answer<()> + Send + Sync + 'static,
) {
    use tauri::Manager;
    if done.is_empty() {
        return;
    }
    let offered = app.state::<Undoing>().add(&record.id, done, Arc::new(back));
    let _ = ToWindow::PluginUndoable(offered).to(app, "main");
}

fn only_main(window: &tauri::WebviewWindow) -> Answer<()> {
    match window.label() == "main" {
        true => Ok(()),
        false => Err(Refusal::of("internal")),
    }
}

#[tauri::command(async)]
pub fn plugin_undo(
    window: tauri::WebviewWindow,
    undoing: tauri::State<'_, Undoing>,
    ticket: String,
) -> Answer<()> {
    use tauri::Manager;
    only_main(&window)?;
    let _asked = crate::UNFINISHED.after();
    undoing.undone(&ticket, |back| back(window.app_handle()))
}

#[tauri::command(async)]
pub fn plugin_undo_forget(
    window: tauri::WebviewWindow,
    undoing: tauri::State<'_, Undoing>,
    tickets: Vec<String>,
) -> Answer<()> {
    only_main(&window)?;
    undoing.forget(&tickets);
    Ok(())
}

#[cfg(test)]
#[path = "plugin_undo_test.rs"]
mod tests;
