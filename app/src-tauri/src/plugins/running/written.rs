use std::path::PathBuf;
use std::sync::Mutex;

use jiff::Timestamp;
use tisty_core::api::documents::docs;
use tisty_core::model::Task;
use tisty_core::state::State;
use tisty_plugin::record::Installed;

use crate::plugins::door::reach::{doc_reached, doc_writable, task_reached};
use crate::{Answer, Refusal, Session, held};

// As the person wrote them, whatever quote or list the plugin put them in.
fn bare(line: &str) -> &str {
    let line = line.trim_start_matches(|one: char| one == '>' || one.is_whitespace());
    line.strip_prefix("- ").unwrap_or(line).trim()
}

/// Whether the words stand in that text, as whole lines one after the other.
fn stands_in(body: &str, words: &str) -> bool {
    let words: Vec<&str> = words.trim().lines().map(bare).collect();
    if words.iter().all(|line| line.is_empty()) {
        return false;
    }
    let body: Vec<&str> = body.lines().map(bare).collect();
    body.windows(words.len()).any(|lines| lines == words)
}

fn made_at(task: &Task) -> i64 {
    i64::try_from(task.id.timestamp_ms()).unwrap_or_default()
}

fn on_a_task(state: &State, record: &Installed, words: &str, since: Timestamp) -> bool {
    state
        .tasks
        .values()
        .filter(|task| task_reached(record, task))
        .any(|task| {
            task.log
                .iter()
                .any(|note| note.at >= since && stands_in(&note.body, words))
                || (made_at(task) >= since.as_millisecond() && task.title.trim() == words.trim())
        })
}

// The sheets the plugin may write that changed since: who signed them says nothing, as Tisty's own sign as the person.
fn changed_since(state: &State, record: &Installed, since: Timestamp) -> Vec<String> {
    state
        .docs
        .values()
        .filter(|kept| kept.wrote.is_some_and(|at| at >= since))
        .filter(|kept| doc_reached(state, record, kept) || doc_writable(state, record, kept))
        .map(|kept| kept.file.clone())
        .collect()
}

fn written(session: &Mutex<Session>, id: &str, words: &str, since: Timestamp) -> bool {
    let (root, files): (PathBuf, Vec<String>) = {
        let now = held(session);
        let Some(record) = tisty_plugin::approved::record(&now.paths.plugins(), id) else {
            return false;
        };
        if on_a_task(&now.state, &record, words, since) {
            return true;
        }
        (now.paths.docs(), changed_since(&now.state, &record, since))
    };
    files
        .iter()
        .any(|file| docs::read(&root, file).is_ok_and(|body| stands_in(&body, words)))
}

/// Whether what was handed to a plugin, with Tisty closed before it answered, is already where it writes.
#[tauri::command(async)]
pub fn plugin_capture_written(
    window: tauri::WebviewWindow,
    session: tauri::State<'_, Mutex<Session>>,
    plugin: String,
    text: String,
    since: i64,
) -> Answer<bool> {
    crate::plugins::kept::from_window::only(&window, crate::plugins::running::capture::FROM)?;
    let since = Timestamp::from_millisecond(since).map_err(|_| Refusal::of("internal"))?;
    Ok(written(&session, &plugin, &text, since))
}

#[cfg(test)]
#[path = "written_test.rs"]
mod tests;
