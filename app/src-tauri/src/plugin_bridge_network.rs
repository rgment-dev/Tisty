//! links.getNetwork as the next minor asks for it: only the nodes that meet a filter, and what each group is.

use std::collections::{BTreeSet, HashMap};
use std::sync::{Arc, Mutex};

use serde_json::Value;
use tisty_core::api::documents::selecting;
use tisty_core::api::syncing::agents;
use tisty_core::cache::Cache;
use tisty_core::model::{DocId, Kept};
use tisty_core::{DeviceId, Paths, State, Task};
use tisty_plugin::bridge::Method;
use tisty_plugin::calls::links::cards::LinkGroup;
use tisty_plugin::calls::links::{LinksGetNetwork, Network, NodeFilter, NodeKind};
use tisty_plugin::calls::things::Filter;
use tisty_plugin::calls::{Fault, Id, Text};
use tisty_plugin::record::Installed;

use super::{Drawn, Planned, Refused, Sight, cards, doc_named, finish_until, sight};
use crate::plugin_next::selected::selection;
use crate::plugin_next::selected_tasks::Wanted;
use crate::{Session, held};

pub fn answers(method: Method, args: &Value) -> bool {
    method == Method::LinksGetNetwork && args.get("every").is_some()
}

pub fn answered(
    session: &Mutex<Session>,
    record: &Installed,
    args: &Value,
    stopped: &dyn Fn() -> bool,
) -> Result<Value, Fault> {
    let LinksGetNetwork { near, every } = tisty_plugin::calls::read(args)?;
    let (state, paths, computer) = {
        let now = held(session);
        let computer = now.store.device().clone();
        (Arc::clone(&now.state), now.paths.clone(), computer)
    };
    let mut seen = sight(&state, record).in_the_brain(&paths.docs(), &state);
    if let Some(every) = every.0 {
        let desk = Desk {
            state: &state,
            paths: &paths,
            computer: &computer,
            record,
            stopped,
        };
        desk.narrow(&mut seen, *every)?;
    }
    let drawn = Drawn::of(&state, record, seen, near.0.map(Text::into_string));
    drop(state);
    finish_until(Planned::Network(drawn), &paths, None, stopped)
}

struct Desk<'a> {
    state: &'a State,
    paths: &'a Paths,
    computer: &'a DeviceId,
    record: &'a Installed,
    stopped: &'a dyn Fn() -> bool,
}

impl Desk<'_> {
    fn narrow(&self, sight: &mut Sight, every: NodeFilter) -> Result<(), Fault> {
        let state = self.state;
        let NodeFilter { kinds, docs, tasks } = every;
        let kinds: Vec<NodeKind> = kinds.0.into_iter().flatten().collect();
        let wants = |kind| kinds.is_empty() || kinds.contains(&kind);
        let tasks = match tasks.0 {
            Some(asked) => Wanted::of(*asked, "every")?,
            None => Wanted::default(),
        };
        let docs = match docs.0 {
            Some(asked) => Some(self.picked(sight, *asked)?),
            None => None,
        };
        let meets = |task: &Task| {
            sight.shown.contains(&task.id.to_string()) && tasks.holds(state, self.record, task)
        };
        let of_kind = |kept: &Kept| match kept.page_of {
            Some(_) => NodeKind::Page,
            None => NodeKind::Doc,
        };
        let comes = |kept: &Kept| match state.of_a_task(kept) {
            Some(task) => state.tasks.get(&task).is_some_and(meets),
            None => docs.as_ref().is_none_or(|all| all.contains(&kept.id)),
        };
        let of_tasks = state
            .tasks
            .values()
            .filter(|task| wants(NodeKind::Task) && meets(task))
            .map(|task| task.id.to_string());
        let of_docs = state
            .docs
            .values()
            .filter(|kept| sight.shown.contains(&kept.file) && wants(of_kind(kept)) && comes(kept))
            .map(|kept| kept.file.clone());
        let shown = of_tasks.chain(of_docs).collect();
        let (without_tags, without_files) = (!wants(NodeKind::Tag), !wants(NodeKind::File));
        sight.shown = shown;
        sight.without_tags = without_tags;
        sight.without_files = without_files;
        Ok(())
    }

    /// Those that meet the filter among what the plugin sees. One that names what it cannot find lets nothing in.
    fn picked(&self, sight: &Sight, asked: Filter) -> Result<BTreeSet<DocId>, Fault> {
        // A folder the plugin is not told of is as one that is not there, whatever it holds that it does see.
        let hidden = |one: &Id| !cards::folder_reached(self.state, self.record, one.0);
        if asked.folder.0.as_ref().is_some_and(hidden) {
            return Ok(BTreeSet::new());
        }
        let sees = |kept: &Kept| sight.shown.contains(&kept.file);
        let finds = |id: &str| {
            let kept = doc_named(self.state, id).filter(|kept| sees(kept))?;
            Some(kept.id)
        };
        let wanted = match selection(asked, &finds, "every") {
            Err(fault) if fault.why == Refused::Missing => return Ok(BTreeSet::new()),
            wanted => wanted?,
        };
        let reaches = |kept: &Kept| !(self.stopped)() && sees(kept);
        // Without it each header is read from its file.
        let cache = Cache::open(self.paths.cache()).ok().flatten();
        let selected = wanted.over(&selecting::Sight {
            state: self.state,
            root: &self.paths.docs(),
            cache: cache.as_ref(),
            computer: self.computer,
            reaches: &reaches,
        });
        Ok(selected.picked.iter().map(|one| one.kept.id).collect())
    }
}

/// Every folder and list by its id. One made for 1.0 is told none here, as always: the window names them.
pub fn groups(state: &State, record: &Installed) -> HashMap<String, LinkGroup> {
    if !record.speaks_next() {
        return HashMap::new();
    }
    let kept = agents::trees(state);
    let folders = state.folders.values().map(|one| {
        let reserved = kept.contains(&one.id);
        (one.id.to_string(), &one.name, &one.color, reserved)
    });
    let lists = state.lists.values();
    let lists = lists.map(|one| (one.id.to_string(), &one.name, &one.color, false));
    let all = folders.chain(lists).map(|(id, name, color, reserved)| {
        let group = LinkGroup {
            id: id.clone(),
            name: name.clone(),
            color: color.clone(),
            agents: reserved,
            reserved,
        };
        (id, group)
    });
    all.collect()
}

/// Only those some node of it is in.
pub fn grouped(network: Network, mut groups: HashMap<String, LinkGroup>) -> Network {
    let used = network.nodes.iter().filter_map(|one| one.group.as_ref());
    let used: BTreeSet<&String> = used.collect();
    let groups = used
        .into_iter()
        .filter_map(|id| groups.remove(id))
        .collect();
    Network { groups, ..network }
}

#[cfg(test)]
#[path = "plugin_bridge_network_test.rs"]
mod tests;
