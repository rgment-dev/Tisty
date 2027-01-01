use std::collections::BTreeMap;

use jiff::Timestamp;
use jiff::civil::Date;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ulid::Ulid;

use crate::event::{DeviceId, Event, OWN, Op, OwnKept, OwnLetGo, Thing, Whose};
use crate::state::State;

pub const LONGEST_KEY: usize = 128;
pub const LARGEST_VALUE: usize = 16 * 1024;
/// Of one drawer of one plugin, each value counted with its key and what it hangs from. What hangs from a closed task is
/// history and fills nothing, or years of closed turns would leave no room for today's.
pub const LARGEST_DRAWER: usize = 1024 * 1024;
pub const MOST_KEYS: usize = 10_000;
/// What one computer writes for one drawer in a day, counted in UTC: the log only grows, so what is written over stays.
pub const MOST_A_DAY: usize = 4 * 1024 * 1024;
// What a line of the log weighs around the value it carries.
const LINE: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refused {
    Invalid,
    /// What it would hang from is not there.
    Missing,
    TooBig,
    Full,
    /// Full for today: tomorrow it writes again.
    Spent,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Held {
    pub value: Value,
    pub at: Timestamp,
    pub by: DeviceId,
    pub bytes: usize,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Usage {
    pub keys: usize,
    pub bytes: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Slot {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub of: Option<Thing>,
    pub key: String,
}

pub type Drawer = BTreeMap<Slot, Held>;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Writer {
    pub by: DeviceId,
    #[serde(flatten)]
    pub whose: Whose,
    pub drawer: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Day {
    pub on: Date,
    pub bytes: usize,
}

/// When and where something was last let go.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Gone {
    pub at: Timestamp,
    pub by: DeviceId,
}

/// What plugins keep in the log, which travels to the person's other computers. The last word on a key stands, so two
/// computers that write different keys keep both.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PluginData {
    pub(crate) drawers: BTreeMap<(Whose, String), Drawer>,
    pub(crate) spent: BTreeMap<Writer, Day>,
    /// Of Tisty's own drawers alone: a yes given to what one held ends when it is let go, though it comes back the same.
    pub(crate) gone: BTreeMap<(Whose, String), BTreeMap<Slot, Gone>>,
}

fn weight(value: &Value) -> usize {
    serde_json::to_vec(value).map_or(usize::MAX, |bytes| bytes.len())
}

fn takes(of: Option<&Thing>, key: &str, value: &Value) -> usize {
    let hung = of.map_or(0, |thing| thing.to_string().len());
    weight(value).saturating_add(key.len() + hung)
}

pub fn day_of(at: Timestamp) -> Date {
    at.to_zoned_datetime(jiff::tz::TimeZone::UTC).date()
}

/// What these operations take from what a computer may write in a day.
pub fn spends(ops: &[Op]) -> usize {
    let of_one = |op: &Op| match op {
        Op::OwnKept { d } => d.value.as_ref().map_or(0, |value| {
            takes(d.of.as_ref(), &d.key, value).saturating_add(LINE)
        }),
        _ => 0,
    };
    ops.iter().map(of_one).sum()
}

/// When a computer that wrote all it may in a day may write again.
pub fn next_day(now: Timestamp) -> Option<Timestamp> {
    let next = day_of(now).tomorrow().ok()?;
    jiff::tz::TimeZone::UTC
        .to_timestamp(next.at(0, 0, 0, 0))
        .ok()
}

pub fn key_ok(key: &str) -> bool {
    let length = key.chars().count();
    (1..=LONGEST_KEY).contains(&length) && !key.chars().any(char::is_control)
}

impl PluginData {
    pub fn drawer(&self, whose: &Whose, drawer: &str) -> Option<&Drawer> {
        self.drawers.get(&(whose.clone(), drawer.to_owned()))
    }

    pub fn usage(&self, whose: &Whose, drawer: &str) -> Usage {
        self.drawer(whose, drawer)
            .map_or_else(Usage::default, |all| Usage {
                keys: all.len(),
                bytes: all.values().map(|one| one.bytes).sum(),
            })
    }

    pub fn is_empty(&self) -> bool {
        self.drawers.is_empty()
    }

    fn put(&mut self, event: &Event, d: &OwnKept) {
        let at = (d.whose.clone(), d.drawer.clone());
        let slot = Slot {
            of: d.of.clone(),
            key: d.key.clone(),
        };
        let Some(value) = &d.value else {
            let Some(all) = self.drawers.get_mut(&at) else {
                return;
            };
            let was = all.remove(&slot).is_some();
            if all.is_empty() {
                self.drawers.remove(&at);
            }
            if was {
                self.left(event, at, [slot]);
            }
            return;
        };
        let bytes = takes(d.of.as_ref(), &d.key, value);
        let held = Held {
            value: value.clone(),
            at: event.timestamp,
            by: event.device.clone(),
            bytes,
        };
        self.drawers.entry(at).or_default().insert(slot, held);
        self.spend(event, d, bytes);
    }

    fn spend(&mut self, event: &Event, d: &OwnKept, bytes: usize) {
        let on = day_of(event.timestamp);
        let day = self
            .spent
            .entry(Writer {
                by: event.device.clone(),
                whose: d.whose.clone(),
                drawer: d.drawer.clone(),
            })
            .or_insert(Day { on, bytes: 0 });
        if day.on != on {
            *day = Day { on, bytes: 0 };
        }
        day.bytes = day.bytes.saturating_add(bytes.saturating_add(LINE));
    }

    fn let_go(&mut self, event: &Event, d: &OwnLetGo) {
        let named = |(whose, drawer): &(Whose, String)| {
            *whose == d.whose && d.drawer.as_ref().is_none_or(|one| one == drawer)
        };
        let going: Vec<_> = self
            .drawers
            .keys()
            .filter(|at| named(at))
            .cloned()
            .collect();
        for at in going {
            let slots = self.drawers.remove(&at).unwrap_or_default();
            self.left(event, at, slots.into_keys());
        }
    }

    fn left(&mut self, event: &Event, at: (Whose, String), slots: impl IntoIterator<Item = Slot>) {
        if at.1 == OWN {
            return;
        }
        let gone = Gone {
            at: event.timestamp,
            by: event.device.clone(),
        };
        let slots = slots.into_iter().map(|slot| (slot, gone.clone()));
        self.gone.entry(at).or_default().extend(slots);
    }

    pub fn last_gone(&self, whose: &Whose, drawer: &str, slot: &Slot) -> Option<&Gone> {
        self.gone
            .get(&(whose.clone(), drawer.to_owned()))?
            .get(slot)
    }

    /// Each that was last let go and is not there again.
    pub(crate) fn all_gone(
        &self,
        whose: &Whose,
        drawer: &str,
    ) -> impl Iterator<Item = (&Slot, &Gone)> {
        let now = self.drawer(whose, drawer);
        let gone = self.gone.get(&(whose.clone(), drawer.to_owned()));
        (gone.into_iter().flatten())
            .filter(move |(slot, _)| now.is_none_or(|now| !now.contains_key(slot)))
    }

    /// What hung from something deleted goes with it, whichever delete took it along.
    pub(crate) fn follow(&mut self, erased: impl Fn(Ulid) -> bool) {
        let stays = |slot: &Slot| {
            let anchor = slot.of.as_ref().and_then(Thing::anchor);
            !anchor.is_some_and(&erased)
        };
        for all in self.drawers.values_mut() {
            all.retain(|slot, _| stays(slot));
        }
        self.drawers.retain(|_, all| !all.is_empty());
        for all in self.gone.values_mut() {
            all.retain(|slot, _| stays(slot));
        }
        self.gone.retain(|_, all| !all.is_empty());
    }
}

pub(crate) fn applied(state: &mut State, event: &Event) {
    match &event.op {
        Op::OwnKept { d } => {
            let named = !d.whose.plugin.is_empty() && !d.drawer.is_empty() && key_ok(&d.key);
            // Tisty's own drawers rule what leaves for the disk, so no assistant has a word on them.
            let let_in = d.drawer == OWN || !state.assistants.contains(&event.device);
            let erased =
                d.of.as_ref()
                    .and_then(Thing::anchor)
                    .is_some_and(|id| state.is_erased(id));
            if named && let_in && !erased {
                state.plugin_data.put(event, d);
            }
        }
        Op::OwnLetGo { d } => state.plugin_data.let_go(event, d),
        _ => {}
    }
}

impl State {
    /// Whether what a value hangs from is there to be shown. An entry is in its document's words, which arrive apart from
    /// the log: here it stands with its document, and whoever reads those words says the rest.
    pub fn thing_stands(&self, thing: &Thing) -> bool {
        match thing {
            Thing::Task(id) => self.tasks.contains_key(id),
            Thing::Doc(id) | Thing::Entry(id, _) => self.docs.contains_key(id),
            Thing::Folder(id) => self.folders.contains_key(id),
            Thing::Unknown(_) => false,
        }
    }

    /// What a drawer holds of things that are there: what hangs from a document in the trash waits for it, unseen.
    pub fn held_for(&self, whose: &Whose, drawer: &str) -> impl Iterator<Item = (&Slot, &Held)> {
        self.plugin_data
            .drawer(whose, drawer)
            .into_iter()
            .flatten()
            .filter(|(slot, _)| slot.of.as_ref().is_none_or(|one| self.thing_stands(one)))
    }

    fn fills(&self, slot: &Slot) -> bool {
        match &slot.of {
            Some(Thing::Task(id)) => self.tasks.get(id).is_none_or(crate::Task::is_open),
            _ => true,
        }
    }

    /// How much of its limits a drawer has taken.
    pub fn room_taken(&self, whose: &Whose, drawer: &str) -> Usage {
        self.plugin_data
            .drawer(whose, drawer)
            .into_iter()
            .flatten()
            .filter(|(slot, _)| self.fills(slot))
            .fold(Usage::default(), |all, (_, one)| Usage {
                keys: all.keys + 1,
                bytes: all.bytes + one.bytes,
            })
    }

    /// The operations that leave these keys as asked, all of them or none; what already stands so is not written again.
    pub fn keeping(
        &self,
        by: &DeviceId,
        now: Timestamp,
        whose: &Whose,
        drawer: &str,
        asked: Vec<(Slot, Option<Value>)>,
    ) -> Result<Vec<Op>, Refused> {
        let held = self.plugin_data.drawer(whose, drawer);
        let was = self.room_taken(whose, drawer);
        let mut now_held: BTreeMap<Slot, Option<Value>> = BTreeMap::new();
        for (slot, value) in asked {
            let nameless = match &slot.of {
                Some(Thing::Entry(_, entry)) => entry.is_empty(),
                Some(Thing::Unknown(_)) => true,
                _ => false,
            };
            if !key_ok(&slot.key) || nameless {
                return Err(Refused::Invalid);
            }
            if value
                .as_ref()
                .is_some_and(|one| weight(one) > LARGEST_VALUE)
            {
                return Err(Refused::TooBig);
            }
            let hung = slot.of.as_ref();
            if value.is_some() && hung.is_some_and(|one| !self.thing_stands(one)) {
                return Err(Refused::Missing);
            }
            now_held.insert(slot, value);
        }
        now_held.retain(|slot, value| {
            held.and_then(|all| all.get(slot)).map(|one| &one.value) != value.as_ref()
        });

        let (mut keys, mut bytes, mut written) = (was.keys, was.bytes, 0);
        for (slot, value) in &now_held {
            let fills = self.fills(slot);
            if let Some(one) = held.and_then(|all| all.get(slot)).filter(|_| fills) {
                keys -= 1;
                bytes -= one.bytes;
            }
            if let Some(value) = value {
                let weighs = takes(slot.of.as_ref(), &slot.key, value);
                written += weighs + LINE;
                if fills {
                    keys += 1;
                    bytes += weighs;
                }
            }
        }
        // Two computers can fill a drawer past its size between them: what makes it no bigger is still let in.
        if (keys > MOST_KEYS && keys > was.keys) || (bytes > LARGEST_DRAWER && bytes > was.bytes) {
            return Err(Refused::Full);
        }
        if written > 0 && self.spent_today(by, now, whose, drawer) + written > MOST_A_DAY {
            return Err(Refused::Spent);
        }
        Ok(now_held
            .into_iter()
            .map(|(Slot { of, key }, value)| Op::OwnKept {
                d: OwnKept {
                    whose: whose.clone(),
                    drawer: drawer.to_owned(),
                    of,
                    key,
                    value,
                },
            })
            .collect())
    }

    // A day other than today counts for nothing, one still to come included: a clock once set ahead would shut it for good.
    fn spent_today(&self, by: &DeviceId, now: Timestamp, whose: &Whose, drawer: &str) -> usize {
        let writer = Writer {
            by: by.clone(),
            whose: whose.clone(),
            drawer: drawer.to_owned(),
        };
        self.plugin_data
            .spent
            .get(&writer)
            .filter(|day| day.on == day_of(now))
            .map_or(0, |day| day.bytes)
    }

    /// The next turn of a routine starts with what plugins hung from this one.
    pub(crate) fn kept_along(&self, was: Ulid, born: Ulid) -> Vec<Op> {
        self.plugin_data
            .drawers
            .iter()
            .filter(|((_, drawer), _)| drawer == OWN)
            .flat_map(|((whose, drawer), all)| {
                all.iter()
                    .filter(|(slot, _)| slot.of == Some(Thing::Task(was)))
                    .map(|(slot, held)| Op::OwnKept {
                        d: OwnKept {
                            whose: whose.clone(),
                            drawer: drawer.clone(),
                            of: Some(Thing::Task(born)),
                            key: slot.key.clone(),
                            value: Some(held.value.clone()),
                        },
                    })
            })
            .collect()
    }
}

#[cfg(test)]
#[path = "plugin_data_test.rs"]
mod tests;
