//! Takes the hooks the person approved for their assistants over to the scripts of Agents, without asking them again, and
//! has the old book say what they say of those since.

use std::path::Path;

use tisty_core::api::programs::scripts::each_of;
use tisty_core::api::syncing::agents::hook_script::OWNER;
use tisty_core::api::syncing::agents::hooks_went::{Ground, HooksWent, Plugin};
use tisty_core::api::syncing::agents::{HookYes, Ledger, Seen};
use tisty_core::event::Thing;
use tisty_core::witness::channel;
use tisty_plugin::approved;
use tisty_plugin::bridge::holds;
use tisty_plugin::health::Marks;

use super::Crossing;
use crate::answers::agents_gate::gated_on;
use crate::answers::agents_sync::agents_write;
use crate::answers::hooks_earlier::{self, Earlier, Which};
use crate::answers::hooks_scripted::Its;
use crate::answers::user_hooks::{gone_from, ledger_at};
use crate::plugins::kept::community::community_on;
use crate::plugins::kept::scripts::KEEP;
use crate::plugins::running::agents_folder::mirrors_agents;
use crate::session::{Aside, Reads};
use crate::surviving::survived;
use crate::wiring::agents::whose;
use crate::wiring::places::Place;
use crate::{Session, held};

impl Crossing<'_> {
    /// Whether the scripts of Agents changed. It comes after the rest of what Agents had, as their book is one, and what
    /// cannot go now waits for the next look. `place` is where the programs of this computer keep their files.
    pub fn hooks(&self, place: &dyn Fn() -> Option<Place>) -> bool {
        let broke = "handing the approved hooks over broke halfway";
        survived(|| self.hands(place), channel::HOOK, broke, &[]).flatten() == Some(true)
    }

    fn hands(&self, place: &dyn Fn() -> Option<Place>) -> Option<bool> {
        // It asks for the session too. Off in the window, its scripts go on, so only what goes over waits for it.
        let opens =
            (self.standing)(&whose()).is_some_and(|one| mirrors_agents(&one) && holds(&one, KEEP));
        let seen = Aside::of(&held(self.session));
        let (data, home) = (seen.paths().data(), seen.paths().plugins());
        let mut went = HooksWent::open(data, self.machine)?;
        let ledger = Ledger::whole(data, self.machine);
        let left = ledger.as_ref().is_some_and(|ledger| {
            let mut all = ledger.hooks();
            all.any(|(file, _)| !went.has(file))
        });
        let plugin = stands(&held(self.session))?;
        let back = plugin == Plugin::Earlier;
        let freed = back && self.lets_go_in_distros(&seen, &home);
        // Nothing of an earlier one is looked at but where a later one left a script.
        let left = left && (opens || back && !each_of(&home, OWNER).is_empty());
        if went.is_empty() && !left {
            return Some(freed);
        }
        let by = (seen.state(), seen.paths(), seen.device());
        let gate = ledger.map(|ledger| gated_on(by, &ledger));
        let session = held(self.session);
        let out = |yes: &HookYes| taken_out(data, yes, place());
        let took = |file: &str, yes: &HookYes| {
            let its = Its {
                home: &home,
                state: &session.state,
                distro: None,
            };
            place().map_or_else(Vec::new, |place| its.took(&place, file, yes))
        };
        let on = Ground {
            data,
            home: &home,
            here: self.machine,
            plugin,
            out: agents_write(&*session).then_some(&out as &dyn Fn(&HookYes) -> bool),
            took: &took,
        };
        let was = went.clone();
        if let Some(gate) = &gate {
            went.end(&on, &|file| gone_from(&*session, gate, file));
        }
        went.agree(&on);
        if let Some(gate) = gate.filter(|_| opens) {
            for (id, doc) in &session.state.docs {
                let file = doc.file.as_str();
                let stands = gate.seen(file) == Some(Seen::HookRegistered);
                if stands && !went.has(file) && !gone_from(&*session, &gate, file) {
                    let _ = went.go(&on, file, Thing::Doc(*id));
                }
            }
        }
        Some(freed || went != was)
    }

    /// An earlier Agents has no scripts, so what one of them ran inside a Linux waits for the person's yes again.
    fn lets_go_in_distros(&self, seen: &Aside, home: &Path) -> bool {
        if !agents_write(seen) || !each_of(home, OWNER).iter().any(|one| one.in_a_distro) {
            return false;
        }
        // Reading the files of a stopped one would start it, so that one waits.
        let all = crate::wiring::running_distros();
        let freed = all
            .iter()
            .filter(|name| self.lets_go_in(seen, home, name) == Some(true));
        freed.count() > 0
    }

    fn lets_go_in(&self, seen: &Aside, home: &Path, distro: &str) -> Option<bool> {
        let (ledger, _) = ledger_at(seen, Some(distro)).ok()?;
        ledger.hooks().next()?;
        let place = crate::wiring::hooks_place(Some(distro)).ok()?;
        let its = Its {
            home,
            state: seen.state(),
            distro: Some(distro),
        };
        let replaced = its.replaced(&place, &ledger);
        // Reading there takes long, and the person may have said something of it meanwhile.
        let session = held(self.session);
        let (mut ledger, _) = ledger_at(&*session, Some(distro)).ok()?;
        Some(its.lets_go(session.paths.data(), replaced, &mut ledger))
    }
}

/// As whoever runs its scripts goes by. None when what says it does not read now.
fn stands(session: &Session) -> Option<Plugin> {
    let home = session.paths.plugins();
    let Some(record) = approved::looked_for(&home, &whose().plugin).ok()? else {
        return Some(Plugin::Rests);
    };
    if !record.speaks_next() {
        return Some(Plugin::Earlier);
    }
    let may = holds(&record, KEEP) && (record.is_official() || community_on(session));
    let runs = may && Marks::under(&home)?.withdrawn(&record).is_none();
    Some(match runs {
        true => Plugin::Keeps,
        false => Plugin::Rests,
    })
}

fn taken_out(data: &Path, yes: &HookYes, place: Option<Place>) -> bool {
    let one = Earlier {
        which: Which {
            distro: None,
            name: yes.name.clone(),
        },
        yes: yes.clone(),
    };
    place.is_some_and(|place| hooks_earlier::withdrawn(data, &one, Some(&place)).is_ok())
}

#[cfg(test)]
#[path = "hooks_test.rs"]
mod tests;
