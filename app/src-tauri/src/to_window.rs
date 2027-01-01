use std::collections::BTreeMap;

use serde::Serialize;
use tauri::{Emitter, Runtime};
use tisty_plugin::calls::Partly;
use tisty_plugin::calls::changes::TaskChange;

use crate::answers::carrying::Afoot;
use crate::answers::freeing::Freeing;
use crate::answers::relocating::Wiping;
use crate::answers::storing::Bringing;
use crate::answers::updating::Underway;
use crate::moving::Along;
use crate::sealing::Told;
use crate::viewing::Stirred;

#[derive(Debug, Default, Serialize, PartialEq, Eq)]
pub(crate) struct Saved {
    pub kinds: Vec<&'static str>,
    pub tasks: BTreeMap<String, Partly<TaskChange>>,
    /// By plugin, and only those that reach a document or a folder of those saved.
    pub docs: BTreeMap<String, Partly<TaskChange>>,
}

/// The folders in which something changed, on their way to the one plugin that listens to them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PlacesTold {
    pub ticket: String,
    pub plugin: String,
    pub places: Vec<String>,
}

/// A time that came, on its way to the one plugin that asked for it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Rang {
    pub ticket: String,
    pub plugin: String,
    pub alarm: String,
    pub at: String,
    pub late: bool,
}

/// A piece of a file on its way to the one plugin that turns it into something else.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ToShape {
    pub ticket: String,
    pub plugin: String,
    /// How long its page has once it is open, in milliseconds.
    pub within: u64,
    /// What `mirror.shape` takes, and all the plugin is told.
    pub piece: serde_json::Value,
}

/// Something the pages of the plugins may be watching is no longer as it was: of one plugin alone, or of any.
#[derive(Debug, Serialize, PartialEq, Eq)]
pub(crate) struct Moved {
    pub area: &'static str,
    pub plugin: Option<String>,
}

// Untagged, so each word carries its payload alone, as `app/src/api/events.ts` reads it.
#[derive(Serialize)]
#[serde(untagged)]
pub(crate) enum ToWindow {
    /// The person let assistants in Tisty, or shut them out.
    AgentsDoor,
    /// Who may read the diary was chosen here, or an ask about it was answered.
    DiaryDoor,
    AgentsTurned,
    Bringing(Bringing),
    Brought(Option<tisty_session::round::Stuck>),
    BlockWritten(crate::plugins::kept::blocks::BlockWritten),
    BlockLeaving(u64),
    CaptureFiled(String),
    PluginCapture(crate::plugins::running::capture::Handed),
    // Said only behind the flag of the next plugin API.
    #[allow(dead_code)]
    PluginRang(Rang),
    #[allow(dead_code)]
    PluginShape(ToShape),
    #[allow(dead_code)]
    PluginPlaces(PlacesTold),
    PluginDoc(crate::plugins::asking::writing::Told),
    /// The process of a frame ended, with the addresses the engine names, or none when it only knows that one is gone.
    PluginFell(Vec<String>),
    PluginItems,
    // Said only behind the flag of the next minor, so unused while it is off.
    #[allow(dead_code)]
    PluginMirrors,
    // Said only behind the flag of the next minor, so unused while it is off.
    #[allow(dead_code)]
    PluginMoved(Moved),
    PluginTask(crate::plugins::asking::tasks::Told),
    PluginTrees,
    PluginUndoable(crate::plugins::kept::undo::Offered),
    // Said only behind the flag of the next minor, so unused while it is off.
    #[allow(dead_code)]
    PluginPassing,
    /// Something waits for the person that did not, or no longer does.
    #[allow(dead_code)]
    Reviews,
    PluginRuns(Vec<crate::plugins::kept::runs::Going>),
    PluginSend,
    PluginSettings(String),
    PluginPermission(Option<String>),
    PluginAtMirror(Option<String>),
    PluginsChanged(crate::plugins::running::setup::Changed),
    PluginNotice(crate::plugin_bridge::NoticePressed),
    Calendar,
    Carried(&'static str),
    Carrying(Afoot),
    Chime(&'static str),
    Closing,
    Door {
        door: String,
        again: bool,
    },
    // Said only on one system or behind the relay flag, so unused on the others.
    #[allow(dead_code)]
    Ending(u64),
    Freeing(Freeing),
    /// The guide written after the welcome let the person in, by its cover.
    GuideReady(String),
    #[allow(dead_code)]
    Help,
    #[allow(dead_code)]
    Keeping,
    #[allow(dead_code)]
    PastePlainly,
    #[allow(dead_code)]
    Whole,
    Jotted,
    LinkQuestion,
    Material(bool),
    Moving(Along),
    Parting,
    Rung,
    Brain,
    // Said only behind the plugins flag, so unused while it is off.
    #[allow(dead_code)]
    Saved(Saved),
    #[allow(dead_code)]
    Relayed(&'static str),
    Sealing(Option<Told>),
    ShowDoc(String),
    ShowTask,
    Sow(Option<String>),
    Stirred(Option<Stirred>),
    Told,
    Unstuck,
    Updating(Underway),
    ViewEdit,
    Wiping(Wiping),
    Withdrawn,
}

impl ToWindow {
    pub(crate) const fn name(&self) -> &'static str {
        match self {
            Self::AgentsDoor => "agentsDoor",
            Self::DiaryDoor => "diaryDoor",
            Self::AgentsTurned => "agentsTurned",
            Self::Bringing(_) => "bringing",
            Self::Brought(_) => "brought",
            Self::BlockWritten(_) => "blockWritten",
            Self::BlockLeaving(_) => "blockLeaving",
            Self::CaptureFiled(_) => "captureFiled",
            Self::PluginCapture(_) => "pluginCapture",
            Self::PluginRang(_) => "pluginRang",
            Self::PluginShape(_) => "pluginShape",
            Self::PluginPlaces(_) => "pluginPlaces",
            Self::PluginDoc(_) => "pluginDoc",
            Self::PluginFell(_) => "pluginFell",
            Self::PluginItems => "pluginItems",
            Self::PluginMirrors => "pluginMirrors",
            Self::PluginMoved(_) => "pluginMoved",
            Self::PluginTask(_) => "pluginTask",
            Self::PluginTrees => "pluginTrees",
            Self::PluginUndoable(_) => "pluginUndoable",
            Self::PluginPassing => "pluginPassing",
            Self::Reviews => "reviews",
            Self::PluginRuns(_) => "pluginRuns",
            Self::PluginSend => "pluginSend",
            Self::PluginSettings(_) => "pluginSettings",
            Self::PluginPermission(_) => "pluginPermission",
            Self::PluginAtMirror(_) => "pluginAtMirror",
            Self::PluginsChanged(_) => "pluginsChanged",
            Self::PluginNotice(_) => "pluginNotice",
            Self::Calendar => "calendar",
            Self::Carried(_) => "carried",
            Self::Carrying(_) => "carrying",
            Self::Chime(_) => "chime",
            Self::Closing => "closing",
            Self::Door { .. } => "door",
            Self::Ending(_) => "ending",
            Self::Freeing(_) => "freeing",
            Self::GuideReady(_) => "guideReady",
            Self::Help => "help",
            Self::Keeping => "keeping",
            Self::PastePlainly => "paste-plainly",
            Self::Whole => "whole",
            Self::Jotted => "jotted",
            Self::LinkQuestion => "linkquestion",
            Self::Material(_) => "material",
            Self::Moving(_) => "moving",
            Self::Parting => "parting",
            Self::Rung => "rung",
            Self::Brain => "brain",
            Self::Saved(_) => "saved",
            Self::Relayed(_) => "relayed",
            Self::Sealing(_) => "sealing",
            Self::ShowDoc(_) => "showdoc",
            Self::ShowTask => "showtask",
            Self::Sow(_) => "sow",
            Self::Stirred(_) => "stirred",
            Self::Told => "told",
            Self::Unstuck => "unstuck",
            Self::Updating(_) => "updating",
            Self::ViewEdit => "view-edit",
            Self::Wiping(_) => "wiping",
            Self::Withdrawn => "withdrawn",
        }
    }

    pub(crate) fn everywhere<R: Runtime>(&self, by: &impl Emitter<R>) -> tauri::Result<()> {
        by.emit(self.name(), self)
    }

    pub(crate) fn to<R: Runtime>(&self, by: &impl Emitter<R>, label: &str) -> tauri::Result<()> {
        by.emit_to(label, self.name(), self)
    }
}

/// What a plugin or a window of its own just wrote in a document: the main window shows it, and carries it at the pace of
/// an agent's bell. `Stirred` alone cannot ask for that round, since a round says it too.
pub(crate) fn wrote_in<R: Runtime>(by: &impl Emitter<R>, stirred: Stirred) {
    let _ = ToWindow::Stirred(Some(stirred)).to(by, "main");
    let _ = ToWindow::Rung.to(by, "main");
}

/// The same for what is not one document: every window looks again.
pub(crate) fn wrote_beyond<R: Runtime>(by: &impl Emitter<R>) {
    let _ = ToWindow::Stirred(None).everywhere(by);
    let _ = ToWindow::Rung.to(by, "main");
}

#[cfg(test)]
#[path = "to_window_test.rs"]
mod tests;
