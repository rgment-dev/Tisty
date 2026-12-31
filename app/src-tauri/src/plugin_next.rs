use serde_json::Value;
use tauri::AppHandle;
use tisty_core::model::Kept;
use tisty_plugin::bridge::holds;
use tisty_plugin::calls::{Fault, Refused};
use tisty_plugin::family::{Does, Door};
use tisty_plugin::record::Installed;
use tisty_plugin::watching::{CLOCK, DOCS as WORDS, DRAFTS, PROCESSES, TASKS};

use crate::Session;
use crate::plugin_docs::HandAt;
use crate::plugins::Pass;
use crate::plugins::calls::network;
use crate::plugins::door::reach::{doc_reached, doc_within};

mod activity;
pub mod aside;
pub mod assistants;
pub mod bars;
pub(crate) mod clock;
mod device;
pub mod drafts;
pub mod earlier;
mod files;
pub mod filing;
pub mod history;
pub mod live;
pub mod mirror;
pub(crate) mod noticed;
pub mod one_permission;
pub mod reviews;
pub mod running;
pub mod scripts;
pub mod selected;
pub mod selected_tasks;
pub mod store;
#[cfg(tisty_flag = "plugin_talks")]
pub mod talks;
mod tending;
pub mod texts;

const DOCS: &str = "docs.read";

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

/// The same for a family that does not ask the pass yet, with all that was granted.
#[allow(dead_code)]
pub struct Asked<'a> {
    pub app: &'a AppHandle,
    pub label: &'a str,
    pub record: &'a Installed,
    pub door: &'static Door,
    pub args: &'a Value,
    pub page: Option<&'a str>,
    pub hand: Option<&'a HandAt>,
    pub pressed: bool,
    pub stopped: &'a dyn Fn() -> bool,
    pub asking: &'a dyn Fn(bool),
}

impl<'a> From<&'a Called<'a>> for Asked<'a> {
    fn from(called: &'a Called<'a>) -> Self {
        Self {
            app: called.app,
            label: called.label,
            record: called.pass.whole(),
            door: called.door,
            args: called.args,
            page: called.page,
            hand: called.hand,
            pressed: called.pressed,
            stopped: called.stopped,
            asking: called.asking,
        }
    }
}

// What it could not read by itself is not there for it, and a folder the person narrowed its reading to holds here too.
fn reached(now: &Session, record: &Installed, kept: &Kept, permission: &str) -> bool {
    doc_within(&now.state, record, kept, permission)
        && (!holds(record, DOCS) || doc_reached(&now.state, record, kept))
}

// Where it learns what a document says, or said: that opens no more than reading it does.
fn read_through(now: &Session, record: &Installed, kept: &Kept, permission: &str) -> bool {
    doc_within(&now.state, record, kept, permission) && doc_reached(&now.state, record, kept)
}

type Answers = fn(&Asked<'_>) -> Result<Value, Fault>;
type AnswersWithAPass = fn(&Called<'_>) -> Result<Value, Fault>;

/// The families that ask the pass for each thing, and never see what was granted.
fn passed(name: &str) -> Option<AnswersWithAPass> {
    Some(match name.split_once('.')?.0 {
        "clock" => clock::answer,
        _ => return None,
    })
}

/// Each piece answers in its own file, by the first word of the call, or by the whole name when it shares that word.
fn answers(name: &str) -> Option<Answers> {
    Some(match name {
        "docs.setFields" | "docs.move" | "docs.createFolder" => filing::answer,
        "docs.removeEntries" => filing::answer,
        "tasks.update" | "tasks.close" => tending::answer,
        "files.setAside" | "files.putBack" | "files.listAside" => aside::answer,
        "network.askSite" | "network.signIn" => network::answer,
        "processes.keep" | "processes.list" | "processes.drop" => scripts::answer,
        _ => match name.split_once('.')?.0 {
            "activity" => activity::answer,
            "device" => device::answer,
            "drafts" => drafts::answer,
            "files" | "places" => files::answer,
            "history" => history::answer,
            "live" => live::answer,
            "mirror" => mirror::answer,
            "reviews" => reviews::answer,
            "store" => store::answer,
            #[cfg(tisty_flag = "plugin_talks")]
            "talks" => talks::answer,
            "texts" => texts::answer,
            _ => return None,
        },
    })
}

pub fn answer(called: &Called<'_>) -> Result<Value, Fault> {
    let name = called.door.name;
    let said = match passed(name) {
        Some(answer) => answer(called),
        None => answers(name).ok_or(Refused::Unknown)?(&called.into()),
    };
    // Also when it failed, for it may have written a part; and to every plugin, but for what no other may read.
    if let Some(area) = moves(called.door) {
        let only = [CLOCK, PROCESSES]
            .contains(&area)
            .then_some(called.pass.id());
        live::moved(called.app, area, only);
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
