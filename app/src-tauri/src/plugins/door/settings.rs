//! Whether a plugin may read its settings, and which folders and lists they may name.

use serde_json::{Map, Value};
use tisty_core::State;
use tisty_plugin::bridge::{Target, holds, missing, reaches};
use tisty_plugin::calls::Refused;
use tisty_plugin::record::Installed;
use tisty_plugin::settings::{Kind, PERMISSION, Setting};

use crate::plugins::Pass;
use crate::plugins::kept::settings::Named;

pub fn asked(record: &Installed) -> Result<(), Refused> {
    holds(record, PERMISSION)
        .then_some(())
        .ok_or_else(|| Refused::Lacks(missing(record, PERMISSION)))
}

pub fn named(state: &State, record: &Installed) -> Named {
    Named {
        folders: folders_of(state),
        lists: lists_of(state, record),
    }
}

/// The same for a call, which leans on none of them until it is told one.
pub fn named_to(state: &State, pass: &Pass) -> Named {
    named(state, pass.judged())
}

/// What a call is told of its settings, leaning on each list one of them names.
pub fn told(pass: &Pass, settings: &[Setting], said: Map<String, Value>) -> Map<String, Value> {
    let lists = settings.iter().filter(|one| one.kind == Kind::List);
    for list in lists.filter_map(|one| said.get(&one.id)?.as_str()) {
        pass.works_in(list);
    }
    said
}

fn folders_of(state: &State) -> Vec<String> {
    state
        .folders
        .iter()
        .filter(|(_, folder)| !folder.archived)
        .map(|(id, _)| id.to_string())
        .collect()
}

// The ones the plugin reads or writes tasks in, and none it could do nothing with.
pub fn lists_of(state: &State, record: &Installed) -> Vec<String> {
    state
        .lists
        .iter()
        .filter(|(_, list)| !list.archived)
        .map(|(id, _)| id.to_string())
        .filter(|id| works_in(record, id))
        .collect()
}

pub(super) fn works_in(record: &Installed, list: &str) -> bool {
    ["tasks.read", "tasks.write"]
        .iter()
        .any(|permission| reaches(record, permission, Target::Task { list: Some(list) }))
}

#[cfg(test)]
#[path = "settings_test.rs"]
mod tests;
