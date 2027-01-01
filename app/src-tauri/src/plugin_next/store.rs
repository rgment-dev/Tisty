use std::collections::BTreeMap;
use std::sync::Mutex;

use jiff::Timestamp;
use serde_json::{Value, json as said};
use tisty_core::api::programs::plugin_data::{self, Slot};
use tisty_core::api::syncing::mirror::{Owned, Why};
use tisty_core::event::{self, DeviceId, OWN, Op};
use tisty_core::state::State;
use tisty_plugin::bridge::{Method, holds};
use tisty_plugin::calls::own::{Deleted, Key, StoreDelete, StoreGet, StoreList, StoreSet, Stored};
use tisty_plugin::calls::store::{MOST_AT_ONCE, SYNCED, StoreCard, StoreGetAll};
use tisty_plugin::calls::things::Thing;
use tisty_plugin::calls::{Fault, Listed, Refused, json, read};
use tisty_plugin::own::PERMISSION;
use tisty_plugin::record::Installed;

use super::Asked;
use crate::plugin_bridge::{admitted, cards, lacks};
use crate::plugins::door::reach::{doc_reached, task_within};
use crate::plugins::kept::aside::{self, Aside};
use crate::plugins::kept::found::doc_named;
use crate::plugins::kept::own;
use crate::plugins::kept::synced::{heard, marking, whose};
use crate::{Session, held};

// Of what one answer brings, so it fits a message whole.
const LARGEST_PAGE: usize = 500_000;

pub fn answers(method: Method) -> bool {
    matches!(
        method,
        Method::StoreGet | Method::StoreSet | Method::StoreDelete | Method::StoreList
    )
}

pub fn answer(asked: &Asked<'_>) -> Result<Value, Fault> {
    use tauri::Manager;
    let session = asked.app.state::<Mutex<Session>>();
    if held(&session).behind() {
        let _ = crate::plugins::kept::found::caught_up(&session);
    }
    all(&session, asked.record, asked.args)
}

pub fn call(
    session: &Mutex<Session>,
    record: &Installed,
    method: Method,
    args: &Value,
    stopped: &dyn Fn() -> bool,
) -> Result<Value, Fault> {
    admitted(record, method)?;
    let store = Store::of(record);
    match method {
        Method::StoreGet => {
            let StoreGet { key, of } = read(args)?;
            let (state, private) = store.seen(session)?;
            let slot = slot(&state, record, key, of.0)?;
            let value = store.found(&state, &private, &slot)?.map(|one| one.value);
            Ok(json(&Stored {
                value: value.unwrap_or_default(),
            })?)
        }
        Method::StoreList => {
            let StoreList { of, synced } = read(args)?;
            let (state, private) = store.seen(session)?;
            let of = of.0.map(|of| hung(&state, record, &of)).transpose()?;
            let kept = store.kept(&state, &private)?.into_iter();
            let names = kept
                .filter(|(slot, one)| slot.of == of && synced.0.is_none_or(|it| it == one.synced))
                .map(|(slot, _)| Key(slot.key));
            Ok(json(&Listed::whole(names.collect()))?)
        }
        Method::StoreSet => {
            store.set(session, read(args)?, stopped)?;
            Ok(Value::Null)
        }
        Method::StoreDelete => {
            let StoreDelete { key, of } = read(args)?;
            let deleted = store.delete(session, key, of.0, stopped)?;
            Ok(json(&Deleted { deleted })?)
        }
        _ => Err(Refused::Unknown.into()),
    }
}

fn all(session: &Mutex<Session>, record: &Installed, args: &Value) -> Result<Value, Fault> {
    let StoreGetAll { key, after } = read(args)?;
    let store = Store::of(record);
    let (state, private) = store.seen(session)?;
    let after = after.0.map(|after| after.into_string());
    let mut listed = Listed::whole(Vec::new());
    let (mut size, mut last) = (0, None);
    let kept = store.kept(&state, &private)?.into_iter();
    // In the order of the text a page is asked from, which is not the one of the things.
    let kept: BTreeMap<_, _> = kept.map(|one| (place_of(&one.0), one)).collect();
    for (at, (slot, one)) in kept {
        let asked = key.0.as_ref().is_none_or(|key| key.0 == slot.key);
        if !asked || after.as_ref().is_some_and(|after| at <= *after) {
            continue;
        }
        let of = match &slot.of {
            Some(of) => match told(&state, record, of) {
                Some(of) => Some(of),
                None => continue,
            },
            None => None,
        };
        let weighs = one.value.to_string().len();
        if !listed.items.is_empty()
            && (listed.items.len() == MOST_AT_ONCE || size + weighs > LARGEST_PAGE)
        {
            listed.next = last;
            break;
        }
        size += weighs;
        last = Some(at);
        listed.items.push(StoreCard {
            key: slot.key,
            of,
            value: one.value,
            synced: one.synced,
        });
    }
    Ok(json(&listed)?)
}

// It comes back trimmed: ended in a mark, a key ending in a space is still itself. A key takes no tab.
fn place_of(slot: &Slot) -> String {
    let of = slot.of.as_ref().map(ToString::to_string);
    format!("{}\t{}.", of.unwrap_or_else(|| "-".to_owned()), slot.key)
}

fn slot(state: &State, record: &Installed, key: Key, of: Option<Thing>) -> Result<Slot, Fault> {
    let of = of.map(|of| hung(state, record, &of)).transpose()?;
    Ok(Slot { of, key: key.0 })
}

/// What it would hang from, as the log names it. Out of the plugin's reach it is as if it were not there.
pub fn hung(state: &State, record: &Installed, of: &Thing) -> Result<event::Thing, Fault> {
    let missing = || Fault::from(Refused::Missing);
    match of {
        Thing::Task { task } => state
            .tasks
            .get(&task.0)
            .filter(|task| task_within(record, task))
            .map(|task| event::Thing::Task(task.id))
            .ok_or_else(missing),
        Thing::Doc {
            doc,
            entry,
            version: None,
        } => {
            let kept = doc_named(state, doc.as_str())
                .filter(|kept| doc_reached(state, record, kept))
                .ok_or_else(missing)?;
            Ok(match entry {
                Some(entry) => event::Thing::Entry(kept.id, entry.as_str().to_owned()),
                None => event::Thing::Doc(kept.id),
            })
        }
        Thing::Folder { folder } => Some(folder.0)
            .filter(|id| {
                state.folders.contains_key(id) && cards::folder_reached(state, record, *id)
            })
            .map(event::Thing::Folder)
            .ok_or_else(missing),
        _ => Err(Fault::invalid("of")),
    }
}

/// The same thing as a plugin names it, or nothing when it is out of its reach by now.
pub fn told(state: &State, record: &Installed, of: &event::Thing) -> Option<Thing> {
    let named = match of {
        event::Thing::Task(id) => said!({ "task": id }),
        event::Thing::Folder(id) => said!({ "folder": id }),
        event::Thing::Doc(id) => said!({ "doc": state.docs.get(id)?.file }),
        event::Thing::Entry(id, entry) => {
            said!({ "doc": state.docs.get(id)?.file, "entry": entry })
        }
        event::Thing::Unknown(_) => return None,
    };
    let named = serde_json::from_value(named).ok()?;
    hung(state, record, &named).ok().map(|_| named)
}

struct Found {
    value: Value,
    synced: bool,
    /// Which computer wrote it, when it travels.
    by: Option<DeviceId>,
}

/// Whether the plugin keeps something under that name for itself, wherever it is. It needs the permission of its part.
pub fn keeps(
    state: &State,
    private: &std::path::Path,
    record: &Installed,
    key: &str,
) -> Result<bool, Fault> {
    let store = Store::of(record);
    if !(store.here || store.synced) {
        return Err(lacks::of(record, PERMISSION).into());
    }
    let key = key.to_owned();
    let slot = Slot { of: None, key };
    Ok(store.found(state, private, &slot)?.is_some())
}

/// What it keeps under that name, for a mirror of its own to take.
pub fn owned(
    state: &State,
    private: &std::path::Path,
    record: &Installed,
    key: &str,
) -> Result<Option<Owned>, Why> {
    let store = Store::of(record);
    if !(store.here || store.synced) {
        return Err(Why::Unagreed);
    }
    let key = key.to_owned();
    let slot = Slot { of: None, key };
    let found = store.found(state, private, &slot);
    Ok(found.map_err(|_| Why::Failed)?.map(|one| Owned {
        value: one.value,
        by: one.by,
    }))
}

/// When what travels under that name was last written. What stays on this computer may have no date.
pub fn wrote(state: &State, record: &Installed, key: &str) -> Option<Timestamp> {
    let key = key.to_owned();
    let drawer = state.plugin_data.drawer(&whose(record), OWN)?;
    Some(drawer.get(&Slot { of: None, key })?.at)
}

/// What one plugin keeps, wherever it is: in its names, beside them, or in the log. Each part answers only to its own
/// permission.
struct Store<'a> {
    record: &'a Installed,
    here: bool,
    synced: bool,
}

impl<'a> Store<'a> {
    fn of(record: &'a Installed) -> Self {
        Self {
            record,
            here: holds(record, PERMISSION),
            synced: holds(record, SYNCED),
        }
    }

    fn seen(
        &self,
        session: &Mutex<Session>,
    ) -> Result<(std::sync::Arc<State>, std::path::PathBuf), Refused> {
        let session = held(session);
        let (state, private) = (
            std::sync::Arc::clone(&session.state),
            session.paths.private(),
        );
        drop(session);
        if self.synced {
            heard(&private, self.record, &state)?;
        }
        Ok((state, private))
    }

    fn aside(&self, private: &std::path::Path) -> Result<Aside, Refused> {
        match self.here {
            true => aside::read(private, &self.record.id),
            false => Ok(Aside::default()),
        }
    }

    fn names(&self, private: &std::path::Path) -> Result<BTreeMap<String, Value>, Refused> {
        match self.here {
            true => own::every(private, &self.record.id),
            false => Ok(BTreeMap::new()),
        }
    }

    /// Of the same name in two places the last one written stands, as between two computers; a name with no date is
    /// older than any.
    fn found(
        &self,
        state: &State,
        private: &std::path::Path,
        slot: &Slot,
    ) -> Result<Option<Found>, Refused> {
        let far = self.synced.then(|| {
            let drawer = state.plugin_data.drawer(&whose(self.record), OWN)?;
            drawer.get(slot)
        });
        let far = far.flatten();
        let aside = self.aside(private)?;
        let near = aside.get(slot);
        if let Some(near) = near.filter(|near| far.is_none_or(|far| near.at > far.at)) {
            return Ok(Some(Found {
                value: near.value.clone(),
                synced: false,
                by: None,
            }));
        }
        if let Some(far) = far {
            return Ok(Some(Found {
                value: far.value.clone(),
                synced: true,
                by: Some(far.by.clone()),
            }));
        }
        let named = match slot.of {
            None => self.names(private)?.remove(&slot.key),
            Some(_) => None,
        };
        Ok(named.map(|value| Found {
            value,
            synced: false,
            by: None,
        }))
    }

    /// All of it but what hangs from something that is not there now.
    fn kept(
        &self,
        state: &State,
        private: &std::path::Path,
    ) -> Result<BTreeMap<Slot, Found>, Refused> {
        let mut all = BTreeMap::new();
        for (key, value) in self.names(private)? {
            let (synced, by) = (false, None);
            all.insert(Slot { of: None, key }, Found { value, synced, by });
        }
        let whose = whose(self.record);
        let far: BTreeMap<_, _> = match self.synced {
            true => state.held_for(&whose, OWN).collect(),
            false => BTreeMap::new(),
        };
        for (slot, one) in &far {
            let value = one.value.clone();
            all.insert(
                (*slot).clone(),
                Found {
                    value,
                    synced: true,
                    by: Some(one.by.clone()),
                },
            );
        }
        for (slot, one) in self.aside(private)?.all() {
            let stands = slot.of.as_ref().is_none_or(|of| state.thing_stands(of));
            if stands && far.get(slot).is_none_or(|far| one.at > far.at) {
                let value = one.value.clone();
                all.insert(
                    slot.clone(),
                    Found {
                        value,
                        synced: false,
                        by: None,
                    },
                );
            }
        }
        Ok(all)
    }

    fn set(
        &self,
        session: &Mutex<Session>,
        asked: StoreSet,
        stopped: &dyn Fn() -> bool,
    ) -> Result<(), Fault> {
        let StoreSet {
            key,
            value,
            of,
            sync,
        } = asked;
        let (state, private) = self.seen(session)?;
        let slot = slot(&state, self.record, key, of.0)?;
        let goes = match sync.0 {
            Some(goes) => goes,
            None if !self.here => true,
            None => {
                let there = self.found(&state, &private, &slot)?;
                there.is_some_and(|one| one.synced)
            }
        };
        let needs = if goes { SYNCED } else { PERMISSION };
        if !holds(self.record, needs) {
            return Err(lacks::of(self.record, needs).into());
        }
        if stopped() {
            return Err(Refused::Cancelled.into());
        }
        if goes {
            self.written(session, vec![(slot.clone(), Some(value))], stopped)?;
            if self.here {
                self.let_go_here(&private, &slot)?;
            }
            return Ok(());
        }
        let id = &self.record.id;
        let beside = self.aside(&private)?.get(&slot).is_some();
        let back = sync.0 == Some(false) && self.synced && self.far(&state, &slot);
        if slot.of.is_some() || (beside && !back) {
            aside::set(&private, self.record, &state, slot.clone(), value)?;
        } else {
            own::answered(&private, id, own::Asked::set(&slot.key, value)?)?;
            if !self.synced {
                aside::dated(&private, self.record, &state, &slot.key)?;
            }
        }
        if back {
            self.written(session, vec![(slot.clone(), None)], stopped)?;
        }
        if back && beside && slot.of.is_none() {
            aside::delete(&private, id, &slot)?;
        }
        Ok(())
    }

    fn delete(
        &self,
        session: &Mutex<Session>,
        key: Key,
        of: Option<Thing>,
        stopped: &dyn Fn() -> bool,
    ) -> Result<bool, Fault> {
        let (state, private) = self.seen(session)?;
        let slot = slot(&state, self.record, key, of)?;
        if stopped() {
            return Err(Refused::Cancelled.into());
        }
        let far = self.synced && self.far(&state, &slot);
        if far {
            self.written(session, vec![(slot.clone(), None)], stopped)?;
        }
        let near = self.here && self.let_go_here(&private, &slot)?;
        Ok(far || near)
    }

    fn far(&self, state: &State, slot: &Slot) -> bool {
        let drawer = state.plugin_data.drawer(&whose(self.record), OWN);
        drawer.is_some_and(|all| all.contains_key(slot))
    }

    fn let_go_here(&self, private: &std::path::Path, slot: &Slot) -> Result<bool, Refused> {
        let id = &self.record.id;
        let beside = aside::delete(private, id, slot)?;
        let named = match slot.of {
            None => {
                let asked = own::Asked::Delete(slot.key.clone());
                own::answered(private, id, asked)?["deleted"] == Value::Bool(true)
            }
            Some(_) => false,
        };
        Ok(beside || named)
    }

    /// Judged and written with the session held, so nothing lands between what the limits counted and what is written.
    fn written(
        &self,
        session: &Mutex<Session>,
        asked: Vec<(Slot, Option<Value>)>,
        stopped: &dyn Fn() -> bool,
    ) -> Result<(), Fault> {
        let mut session = held(session);
        // Asked again once it is its turn: the person may have removed the plugin, and all of it, meanwhile.
        if stopped() {
            return Err(Refused::Cancelled.into());
        }
        let by = session.store.device().clone();
        let now = Timestamp::now();
        let ops = session
            .state
            .keeping(&by, now, &whose(self.record), OWN, asked)
            .map_err(|why| refused(why, now))?;
        keep(&mut session, self.record, OWN, now, ops)
    }
}

/// Writes in the log what a plugin has every computer keep, while the day has room for it. Each drawer has its own day.
pub fn keep(
    session: &mut Session,
    record: &Installed,
    drawer: &'static str,
    now: Timestamp,
    ops: Vec<Op>,
) -> Result<(), Fault> {
    if ops.is_empty() {
        return Ok(());
    }
    let mark = marking(session, record, now).map_err(|why| refused(why, now))?;
    let ops: Vec<_> = mark.into_iter().chain(ops).collect();
    let whose = whose(record);
    let (today, spends) = (plugin_data::day_of(now), plugin_data::spends(&ops));
    let spent = session.spent.on(&whose, drawer, today);
    if spends > 0 && spent + spends > plugin_data::MOST_A_DAY {
        return Err(refused(plugin_data::Refused::Spent, now));
    }
    let began = session.writes();
    // Dated after all the store holds: the last word stands, and another computer's clock may be ahead.
    session
        .as_plugin(&record.id, |session| session.commit_last(ops))
        .map_err(own::held_or_failed)?;
    // No window shows any of it, so none has to read its tasks again.
    session.answered_fully(began);
    session.spent.more(whose, drawer, today, spends);
    Ok(())
}

pub(super) fn refused(why: plugin_data::Refused, now: Timestamp) -> Fault {
    match why {
        plugin_data::Refused::Invalid => Refused::Invalid.into(),
        plugin_data::Refused::Missing => Refused::Missing.into(),
        plugin_data::Refused::TooBig => Refused::TooBig.into(),
        plugin_data::Refused::Full => Fault::with(Refused::Full, said!({ "kind": "full" })),
        plugin_data::Refused::Spent => {
            let mut data = said!({ "kind": "quota" });
            if let Some(at) = plugin_data::next_day(now) {
                data["untilAt"] = said!(at);
            }
            Fault::with(Refused::Full, data)
        }
    }
}

#[cfg(test)]
#[path = "store_test.rs"]
mod tests;

#[cfg(test)]
#[path = "store_attempt_test.rs"]
mod attempts;
