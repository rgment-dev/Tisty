//! The entries of the hooks approved before a script had a yes of its own. A piece that calls one of those scripts for
//! the same assistant takes the place of its entry.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use tisty_core::api::programs::scripts::{self, Kept};
use tisty_core::api::syncing::agents::hook_script::{OWNER, base};
use tisty_core::api::syncing::agents::hooks_went::HooksWent;
use tisty_core::api::syncing::agents::{HookYes, Ledger};
use tisty_core::api::syncing::mirror::{Called, Earlier, EarlierHere, Line, Why, unsigned};
use tisty_core::event::Thing;
use tisty_core::model::DocId;
use tisty_core::{Paths, State};

use crate::answers::agents_sync;
use crate::wiring::{self, agents::whose, hook_calls, hooks, places::Place};

#[derive(Debug)]
struct Approved {
    distro: Option<String>,
    name: String,
    agents: Vec<String>,
    doc: DocId,
}

/// Where the assistants of this computer, or of one of its Linux, have their files.
type Home = fn(Option<&str>) -> Option<Place>;

#[derive(Debug)]
pub struct HooksBefore {
    scripts: PathBuf,
    /// The Linux each place of Agents is in.
    places: BTreeMap<String, Option<String>>,
    approved: Vec<Approved>,
    home: Home,
}

impl HooksBefore {
    pub fn of(
        paths: &Paths,
        state: &State,
        places: BTreeMap<String, Option<String>>,
    ) -> EarlierHere {
        if places.is_empty() {
            return EarlierHere::default();
        }
        let (data, here) = (paths.data(), agents_sync::here());
        let mut approved = Vec::new();
        let mut adds = |distro: Option<&str>, file: &str, yes: &HookYes| {
            let doc = state.docs.iter().find(|(_, one)| one.file == file);
            approved.extend(doc.map(|(doc, _)| Approved {
                distro: distro.map(str::to_owned),
                name: yes.name.clone(),
                agents: yes.agents.clone(),
                doc: *doc,
            }));
        };
        if let Some(ledger) = Ledger::told(data, &here) {
            ledger.hooks().for_each(|(file, yes)| adds(None, file, yes));
        }
        // One that is paused is out of that book, and its entry stays.
        if let Some(went) = HooksWent::open(data, &here) {
            went.all().for_each(|(file, yes)| adds(None, file, yes));
        }
        let mut distros: Vec<&str> = places.values().filter_map(Option::as_deref).collect();
        distros.sort_unstable();
        distros.dedup();
        for name in distros {
            let id = wiring::distro_id(name);
            if let Some(ledger) = id.and_then(|id| Ledger::of_distro(data, &here, &id)) {
                let all = ledger.hooks();
                all.for_each(|(file, yes)| adds(Some(name), file, yes));
            }
        }
        EarlierHere(Some(Rc::new(Self {
            scripts: paths.plugins(),
            places,
            approved,
            home: |distro| wiring::hooks_place(distro).ok(),
        })))
    }

    /// The hooks that run what that line of a script runs, each with the assistants Tisty wrote it for.
    fn hooks<'a>(
        &'a self,
        distro: Option<&str>,
        one: &'a Called,
        agent: &'a str,
    ) -> Vec<(&'a str, Vec<&'a str>)> {
        let doc = match scripts::kept(&self.scripts, OWNER, &one.script) {
            Kept::Here(one) => one.manner.of,
            Kept::Absent | Kept::Unread => None,
        };
        let here = |old: &&Approved| old.distro.as_deref() == distro;
        let of_it = |old: &Approved| doc == Some(Thing::Doc(old.doc));
        let of_agent = |old: &'a Approved| {
            let all = old.agents.iter().map(String::as_str);
            all.filter(|one| base(one) == agent).collect::<Vec<_>>()
        };
        let mut all: Vec<_> = (self.approved.iter().filter(here))
            .filter(|old| of_it(old))
            .map(|old| (old.name.as_str(), of_agent(old)))
            .filter(|(_, agents)| !agents.is_empty())
            .collect();
        let own = match distro {
            Some(distro) => {
                let prefix = format!("wsl.{}.", distro.to_lowercase());
                one.script.strip_prefix(&prefix)
            }
            None => Some(one.script.as_str()),
        };
        // One nobody tells of in the book any more runs nothing. Of that name from another document, it is another hook.
        let known = |own: &str| {
            self.approved
                .iter()
                .any(|old| here(&old) && old.name == own)
        };
        all.extend(own.filter(|own| !known(own)).map(|own| (own, vec![agent])));
        all
    }
}

impl Earlier for HooksBefore {
    fn without(
        &self,
        from: &str,
        at: &Path,
        text: &str,
        lines: &[Line],
    ) -> Result<Option<String>, Why> {
        let (by, _, place) = unsigned(from).ok_or(Why::Unread)?;
        let Some(distro) = self.places.get(place).filter(|_| by == whose()) else {
            return Ok(None);
        };
        let mut now = text.to_owned();
        for (one, _) in lines {
            let Some(agent) = one.line.as_deref() else {
                continue;
            };
            let Some(kind) = hooks::kind(agent) else {
                continue;
            };
            for (name, agents) in self.hooks(distro.as_deref(), one, agent) {
                // What does not read is told by whoever puts the piece in.
                if hook_calls::called_in(&now, name) != Some(true) {
                    continue;
                }
                let home = (self.home)(distro.as_deref()).ok_or(Why::Repeated)?;
                if hook_calls::goes_in(&home, &agents, at) {
                    now = hook_calls::without(kind, at, &now, name).ok_or(Why::Repeated)?;
                }
            }
        }
        Ok((now != text).then_some(now))
    }
}

#[cfg(test)]
#[path = "earlier_test.rs"]
mod tests;
