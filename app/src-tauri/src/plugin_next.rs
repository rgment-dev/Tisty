use serde_json::Value;
use tauri::AppHandle;
use tisty_plugin::calls::{Fault, Refused};
use tisty_plugin::family::{Does, Door};
use tisty_plugin::watching::{CLOCK, DOCS as WORDS, DRAFTS, PROCESSES, TASKS};

use crate::plugins::Pass;
use crate::plugins::asking::writing::HandAt;
use crate::plugins::calls::{
    self, activity, clock, device, files, history, network, scripts, settings, store, tasks, texts,
};
pub(crate) use crate::plugins::kept::watches as live;

pub mod assistants;
pub mod bars;
pub mod mirror;
pub(crate) mod noticed;
pub mod one_permission;
#[cfg(tisty_flag = "plugin_talks")]
pub mod talks;

/// What the mirrors name of it while they have no folder.
pub(crate) mod reviews {
    pub(crate) use crate::plugins::asking::reviews::looked as deciding;
    #[cfg(test)]
    pub(crate) use crate::plugins::calls::reviews::told_to;
}

/// One call of the next minor, let in already: the plugin holds what opens it. What it reaches is for whoever answers to judge.
pub struct Called<'a> {
    pub app: &'a AppHandle,
    /// The window it came from.
    pub label: &'a str,
    pub pass: &'a Pass,
    pub door: &'static Door,
    pub args: &'a Value,
    /// The page of that window, one from another of the same plugin.
    pub page: Option<&'a str>,
    /// Where the person was pressing or typing right then, if they were.
    pub hand: Option<&'a HandAt>,
    /// Whether the person did it right before, in a call whose family in the window asks for it. Nobody but the window says it.
    pub pressed: bool,
    /// Whether it is to end: the plugin gave it up, or the person took something back. Whoever waits or writes asks it right before.
    pub stopped: &'a dyn Fn() -> bool,
    /// Said with `true` when it begins to wait on the person, and with `false` once it no longer does.
    pub asking: &'a dyn Fn(bool),
}

type Answers = fn(&Called<'_>) -> Result<Value, Fault>;

/// Each piece answers in its own file, by the first word of the call.
fn answers(name: &str) -> Option<Answers> {
    Some(match name.split_once('.')?.0 {
        "activity" => activity::answer,
        "clock" => clock::answer,
        "device" => device::answer,
        "docs" => calls::filing::answer,
        "drafts" => calls::drafts::answer,
        "files" | "places" => files::answer,
        "history" => history::answer,
        "live" => calls::live::answer,
        "mirror" => mirror::answer,
        "network" => network::answer,
        "processes" => scripts::answer,
        "reviews" => calls::reviews::answer,
        "settings" => settings::answer,
        "store" => store::answer,
        "tasks" => tasks::tending::answer,
        #[cfg(tisty_flag = "plugin_talks")]
        "talks" => talks::answer,
        "texts" => texts::answer,
        _ => return None,
    })
}

pub fn answer(called: &Called<'_>) -> Result<Value, Fault> {
    let said = answers(called.door.name).ok_or(Refused::Unknown)?(called);
    // Also when it failed, for it may have written a part; and to every plugin, but for what no other may read.
    if let Some(area) = moves(called.door) {
        let only = [CLOCK, PROCESSES]
            .contains(&area)
            .then_some(called.pass.id());
        live::moved(called.app, area, only);
        if area == PROCESSES {
            // A mirror may name one, and a hook that went over leaves with its script.
            crate::plugin_mirroring::wake(called.app, crate::plugin_mirroring::Wake::Look);
        }
    }
    said
}

/// What a call leaves otherwise than it was, for whoever watches it. One that asks only shows: who writes after the yes says
/// it. A task, a document or a draft says it as it is saved, and only to who reaches it.
fn moves(door: &Door) -> Option<&'static str> {
    let (area, _) = door.name.split_once('.')?;
    (door.does == Does::Writes && ![TASKS, WORDS, DRAFTS].contains(&area)).then_some(area)
}

fn holds_leaving(door: &Door) -> bool {
    door.does == Does::Writes
}

/// The same, counted from end to end when it writes. One that asks waits on the person, and Tisty never waits for that to
/// close: it counts what it writes by itself, from their yes. What something says is told only to who may still have it; what is
/// done is told as done.
pub fn answered(called: &Called<'_>) -> Result<Value, Fault> {
    let _asked = holds_leaving(called.door).then(|| crate::UNFINISHED.after());
    let said = answer(called)?;
    match called.door.gives && (called.stopped)() {
        true => Err(Refused::Cancelled.into()),
        false => Ok(said),
    }
}

#[cfg(test)]
#[path = "plugin_next_test.rs"]
mod tests;
