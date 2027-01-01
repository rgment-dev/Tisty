//! Which documents the person took out of a union with their files as they were, said to every computer. A word of these
//! only stops: one that nobody here can read stops too.

use std::collections::BTreeSet;

use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::Pause;
use crate::State;
use crate::event::{DeviceId, Op, Thing, Whose};
use crate::linked::printed;
use crate::model::DocId;
use crate::plugin_data::{Refused, Slot};

/// A drawer of Tisty's. Each word hangs from its document, and is gone when that is deleted for good.
pub const RELEASED: &str = "released";
/// How the keys that this Tisty reads begin.
const READS: &str = "1.";

/// All that is out of a union, and when each that came back did.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Released {
    pub out: BTreeSet<Pause>,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub back: BTreeSet<(Pause, Timestamp)>,
}

impl Released {
    pub(super) fn is_empty(&self) -> bool {
        self.out.is_empty() && self.back.is_empty()
    }
}

// Only their prints: how the person calls their places is not said to the log.
fn of_mirror(mirror: &str) -> String {
    let print = printed(format!("tisty.released.v1\0{mirror}").as_bytes());
    format!("{READS}{print}.")
}

fn key(mirror: &str, place: Option<&str>) -> String {
    let print = |one: &str| printed(format!("tisty.released.v1\0{mirror}\0{one}").as_bytes());
    // Both prints whole do not fit in a key.
    let place = place.map(|one| print(one).chars().take(32).collect::<String>());
    of_mirror(mirror) + &place.unwrap_or_default()
}

fn slot(what: &Pause) -> Option<Slot> {
    let doc: DocId = what.doc.as_ref()?.parse().ok()?;
    Some(Slot {
        of: Some(Thing::Doc(doc)),
        key: key(&what.mirror, what.place.as_deref()),
    })
}

impl State {
    /// What those words say of each union there is. That one is there is enough, whatever it holds.
    pub fn released(&self) -> Released {
        let mut told = Released::default();
        for set in self.mirrors() {
            let name = set.name();
            let places = set.union.iter().flat_map(|one| &one.to);
            let places = places.map(|to| Some(to.place.clone())).chain([None]);
            let places: Vec<_> = places
                .map(|one| (key(&name, one.as_deref()), one))
                .collect();
            let said = |slot: &Slot, or: Option<Option<String>>| {
                let Some(Thing::Doc(doc)) = &slot.of else {
                    return None;
                };
                let known = places.iter().find(|(key, _)| *key == slot.key);
                let place = known.map(|(_, place)| place.clone()).or(or)?;
                Some(Pause {
                    mirror: name.clone(),
                    doc: Some(doc.to_string()),
                    place,
                })
            };
            let words = self.plugin_data.drawer(set.whose, RELEASED);
            // One that a later Tisty said may be of any union of that plugin, and of all its places.
            let later = |slot: &Slot| (!slot.key.starts_with(READS)).then_some(None);
            let out = words.into_iter().flat_map(|all| all.keys());
            told.out
                .extend(out.filter_map(|slot| said(slot, later(slot))));
            let gone = self.plugin_data.all_gone(set.whose, RELEASED);
            told.back
                .extend(gone.filter_map(|(slot, gone)| Some((said(slot, None)?, gone.at))));
        }
        told
    }

    /// What takes those out of their unions, or brings them back.
    pub fn releasing(
        &self,
        by: &DeviceId,
        now: Timestamp,
        whose: &Whose,
        (what, out): (&[Pause], bool),
    ) -> Result<Vec<Op>, Refused> {
        let asked = what.iter().filter_map(slot);
        let asked = asked.map(|slot| (slot, out.then_some(Value::Bool(true))));
        self.keeping(by, now, whose, RELEASED, asked.collect())
    }

    /// What forgets all that was out of a union nobody keeps any more.
    pub fn releasing_none(
        &self,
        by: &DeviceId,
        now: Timestamp,
        whose: &Whose,
        mirror: &str,
    ) -> Result<Vec<Op>, Refused> {
        let its = of_mirror(mirror);
        let words = self.plugin_data.drawer(whose, RELEASED);
        let words = words.into_iter().flat_map(|all| all.keys());
        let words = words.filter(|slot| slot.key.starts_with(&its));
        let asked = words.map(|slot| (slot.clone(), None));
        self.keeping(by, now, whose, RELEASED, asked.collect())
    }
}

#[cfg(test)]
#[path = "released_test.rs"]
mod tests;
