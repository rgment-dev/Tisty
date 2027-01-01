//! Takes the hooks the person approved for their assistants over to the scripts of Agents, without asking them again, and
//! has the old book say what they say of those since.

use std::path::Path;

use tisty_core::api::syncing::agents::hooks_went::{Ground, HooksWent, Plugin};
use tisty_core::api::syncing::agents::{HookYes, Ledger, Seen};
use tisty_core::event::Thing;
use tisty_plugin::approved;
use tisty_plugin::bridge::holds;
use tisty_plugin::health::Marks;

use super::Crossing;
use crate::answers::agents_gate::gated_on;
use crate::answers::agents_sync::agents_write;
use crate::answers::hooks_earlier::{self, Earlier, Which};
use crate::plugin_sheets::mirrors_agents;
use crate::plugins::kept::community::community_on;
use crate::plugins::kept::scripts::KEEP;
use crate::wiring::agents::whose;
use crate::wiring::places::Place;
use crate::{Session, held};

impl Crossing<'_> {
    /// Whether any went. It comes after the rest of what Agents had, as their book is one, and what cannot go now waits for
    /// the next look. `place` is where the programs of this computer keep their files.
    pub fn hooks(&self, place: &dyn Fn() -> Option<Place>) -> Option<bool> {
        // It asks for the session too. Off in the window, its scripts go on, so only what goes over waits for it.
        let opens =
            (self.standing)(&whose()).is_some_and(|one| mirrors_agents(&one) && holds(&one, KEEP));
        let session = held(self.session);
        let (data, home) = (session.paths.data(), session.paths.plugins());
        let mut went = HooksWent::open(data, self.machine)?;
        let left = |went: &HooksWent| {
            let ledger = Ledger::whole(data, self.machine)?;
            let any = ledger.hooks().any(|(file, _)| !went.has(file));
            any.then_some(ledger)
        };
        if went.is_empty() && !(opens && left(&went).is_some()) {
            return Some(false);
        }
        let out = |yes: &HookYes| taken_out(data, yes, place());
        let on = Ground {
            data,
            home: &home,
            here: self.machine,
            plugin: stands(&session)?,
            out: agents_write(&*session).then_some(&out as &dyn Fn(&HookYes) -> bool),
        };
        went.agree(&on);
        let Some(ledger) = left(&went).filter(|_| opens) else {
            return Some(false);
        };
        let (state, device) = (&session.state, &session.config.device_id);
        let gate = gated_on((state, &session.paths, device), &ledger);
        let mut any = false;
        for (id, doc) in &state.docs {
            let file = doc.file.as_str();
            let stands = gate.seen(file) == Some(Seen::HookRegistered);
            if stands && ledger.hook_yes(file).is_some() && !went.has(file) {
                any |= went.go(&on, file, Thing::Doc(*id)).is_some();
            }
        }
        Some(any)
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
