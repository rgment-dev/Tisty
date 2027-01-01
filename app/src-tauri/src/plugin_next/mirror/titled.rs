//! A mirror in the words its sheet and Settings share.

use serde::Serialize;
use serde_json::{Value, json};
use tisty_core::State;
use tisty_core::api::syncing::mirror::{Union, Ways};
use tisty_core::model::DocId;
use tisty_plugin::calls::mirror::MirrorWay;

/// Which documents, by what the person calls them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownOf {
    /// Nothing for one with no title.
    pub titles: Vec<Option<String>>,
    /// What the plugin keeps for itself, by its own names.
    pub own: Vec<String>,
    pub folder: Option<Called>,
    pub under: Option<Called>,
    pub kinds: Vec<String>,
    pub tags: Value,
    pub fields: Value,
    pub made_here: bool,
    /// Only those of some computers.
    pub computers: bool,
}

/// What limits a mirror, with its name or with none.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Called {
    pub title: Option<String>,
}

pub fn of(state: &State, union: &Union) -> ShownOf {
    let of = &union.of;
    let title = |id: &DocId| state.docs.get(id)?.title.clone();
    let folder = |id| state.folders.get(id).map(|one| one.name.clone());
    ShownOf {
        titles: of.docs.iter().map(title).collect(),
        own: union.own.iter().cloned().collect(),
        folder: of.folder.as_ref().map(|id| Called { title: folder(id) }),
        under: of.parent.as_ref().map(|id| Called { title: title(id) }),
        kinds: of.kinds.iter().cloned().collect(),
        tags: json!(of.tags),
        fields: json!(of.fields),
        made_here: of.made_here,
        computers: !of.computers.is_empty(),
    }
}

pub fn way(ways: Ways) -> MirrorWay {
    match (ways.out, ways.back) {
        (true, false) => MirrorWay::Out,
        (false, true) => MirrorWay::In,
        _ => MirrorWay::Both,
    }
}
