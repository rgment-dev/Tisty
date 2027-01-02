//! The entries of the hooks approved before a script had a yes of its own. A piece that calls one of those scripts for
//! the same assistant takes the place of its entry.

use std::collections::{BTreeMap, BTreeSet};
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
use crate::answers::user_hooks::running;
use crate::wiring::{self, agents::whose, hook_calls, hooks, places::Place, user_hooks};

#[derive(Debug)]
struct Approved {
    distro: Option<String>,
    yes: HookYes,
    /// None once it is gone.
    doc: Option<DocId>,
}

/// Where the assistants of this computer, or of one of its Linux, have their files.
type Home = fn(Option<&str>) -> Option<Place>;

#[derive(Debug)]
pub struct HooksBefore {
    scripts: PathBuf,
    /// The Linux each place of Agents is in.
    places: BTreeMap<String, Option<String>>,
    approved: Vec<Approved>,
    /// Where nobody can tell now what was approved.
    unsure: BTreeSet<Option<String>>,
    home: Home,
}

/// An entry that calls what a piece calls.
struct Calls<'a> {
    name: &'a str,
    agents: Vec<&'a str>,
    put: Put<'a>,
}

enum Put<'a> {
    By(&'a HookYes),
    /// Nobody tells of it any more, so it runs nothing.
    Untold,
    /// The script does not say what it is of, so nobody can tell whether both are the same.
    Unclear,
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
        let (mut approved, mut unsure) = (Vec::new(), BTreeSet::new());
        let mut adds = |distro: Option<&str>, file: &str, yes: &HookYes| {
            let doc = state.docs.iter().find(|(_, one)| one.file == file);
            approved.push(Approved {
                distro: distro.map(str::to_owned),
                yes: yes.clone(),
                doc: doc.map(|(doc, _)| *doc),
            });
        };
        let distros: BTreeSet<Option<&str>> = places.values().map(Option::as_deref).collect();
        for distro in distros {
            let book = match distro {
                Some(name) => wiring::distro_id(name)
                    .and_then(|id| Ledger::sure(data, &here, Some(&id)))
                    .map(|book| (book, HooksWent::default())),
                None => Ledger::sure(data, &here, None).zip(HooksWent::open(data, &here)),
            };
            let Some((book, went)) = book else {
                unsure.insert(distro.map(str::to_owned));
                continue;
            };
            book.hooks().for_each(|(file, yes)| adds(distro, file, yes));
            // One that is paused is out of that book, and its entry stays.
            went.all()
                .filter(|(file, _)| book.hook_yes(file).is_none())
                .for_each(|(file, yes)| adds(distro, file, yes));
        }
        EarlierHere(Some(Rc::new(Self {
            scripts: paths.plugins(),
            places,
            approved,
            unsure,
            home: |distro| wiring::hooks_place(distro).ok(),
        })))
    }

    /// The entries that run what that line of a script runs, each with the assistants Tisty put it for.
    fn calls<'a>(
        &'a self,
        distro: Option<&str>,
        one: &'a Called,
        agent: &'a str,
    ) -> Result<Vec<Calls<'a>>, Why> {
        let doc = match scripts::kept(&self.scripts, OWNER, &one.script) {
            Kept::Here(one) => one.manner.of,
            Kept::Absent => return Ok(Vec::new()),
            Kept::Unread => return Err(Why::Unread),
        };
        let here = || {
            let all = self.approved.iter();
            all.filter(|old| old.distro.as_deref() == distro)
        };
        let of_agent = |yes: &'a HookYes| {
            let all = yes.agents.iter().map(String::as_str);
            all.filter(|one| base(one) == agent).collect::<Vec<_>>()
        };
        let mut all: Vec<_> = here()
            .filter(|old| doc.is_some() && doc == old.doc.map(Thing::Doc))
            .map(|old| Calls {
                name: &old.yes.name,
                agents: of_agent(&old.yes),
                put: Put::By(&old.yes),
            })
            .filter(|one| !one.agents.is_empty())
            .collect();
        let own = match distro {
            Some(distro) => {
                let prefix = format!("wsl.{}.", distro.to_lowercase());
                one.script.strip_prefix(&prefix)
            }
            None => Some(one.script.as_str()),
        };
        let told = |own: &str| here().any(|old| old.yes.name == own);
        // Of that name from another document, it is another hook.
        let put = |own: &str| match told(own) {
            false => Some(Put::Untold),
            true => doc.is_none().then_some(Put::Unclear),
        };
        all.extend(own.and_then(|name| {
            Some(Calls {
                name,
                agents: vec![agent],
                put: put(name)?,
            })
        }));
        Ok(all)
    }
}

/// Whether the entry of a hook is as Tisty put it. What the person made of it is theirs.
fn as_put(
    distro: Option<&str>,
    home: &Place,
    (kind, text): (hooks::Kind, &str),
    yes: &HookYes,
) -> bool {
    let id = distro.and_then(wiring::distro_id);
    let id = id.and_then(|id| Ledger::distro_key(&id));
    running(Some(yes), id.as_deref())
        .is_some_and(|(hook, _)| user_hooks::as_put(kind, text, home, &hook))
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
        if !text.contains("run-hook") {
            return Ok(None);
        }
        if self.unsure.contains(distro) {
            return Err(Why::Unread);
        }
        let mut now = text.to_owned();
        for (one, _) in lines {
            let Some(agent) = one.line.as_deref() else {
                continue;
            };
            let Some(kind) = hooks::kind(agent) else {
                continue;
            };
            for old in self.calls(distro.as_deref(), one, agent)? {
                // What does not read is told by whoever puts the piece in.
                if hook_calls::called_in(&now, old.name) != Some(true) {
                    continue;
                }
                let home = (self.home)(distro.as_deref()).ok_or(Why::Repeated)?;
                if !hook_calls::goes_in(&home, &old.agents, at) {
                    continue;
                }
                let goes = match old.put {
                    Put::By(yes) => as_put(distro.as_deref(), &home, (kind, &now), yes),
                    Put::Untold => true,
                    Put::Unclear => false,
                };
                if !goes {
                    return Err(Why::Repeated);
                }
                now = hook_calls::without(kind, at, &now, old.name).ok_or(Why::Repeated)?;
            }
        }
        Ok((now != text).then_some(now))
    }
}

#[cfg(test)]
#[path = "earlier_test.rs"]
mod tests;
