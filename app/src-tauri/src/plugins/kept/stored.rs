//! What a plugin keeps for itself, on this computer and on the others.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use jiff::Timestamp;
use serde_json::{Value, json as said};
use tisty_core::api::programs::plugin_data::{self, Slot};
use tisty_core::api::syncing::mirror::{Owned, Why};
use tisty_core::event::{DeviceId, OWN, Op};
use tisty_core::state::State;
use tisty_plugin::bridge::{holds, missing};
use tisty_plugin::calls::store::SYNCED;
use tisty_plugin::calls::{Fault, Refused};
use tisty_plugin::own::PERMISSION;
use tisty_plugin::record::Installed;

use crate::plugins::kept::aside::{self, Aside};
use crate::plugins::kept::own;
use crate::plugins::kept::synced::{heard, marking, whose};
use crate::{Session, held};

pub struct Found {
    pub value: Value,
    pub synced: bool,
    /// Which computer wrote it, when it travels.
    pub by: Option<DeviceId>,
}

/// What one plugin keeps, wherever it is: in its names, beside them, or in the log. Each part answers only to its own
/// permission.
pub struct Store<'a> {
    record: &'a Installed,
    here: bool,
    synced: bool,
}

impl<'a> Store<'a> {
    pub fn of(record: &'a Installed) -> Self {
        Self {
            record,
            here: holds(record, PERMISSION),
            synced: holds(record, SYNCED),
        }
    }

    /// Whether the plugin keeps something under that name for itself, wherever it is. It needs the permission of its part.
    pub fn keeps(&self, state: &State, private: &Path, key: &str) -> Result<bool, Fault> {
        if !(self.here || self.synced) {
            return Err(Refused::Lacks(missing(self.record, PERMISSION)).into());
        }
        let key = key.to_owned();
        let slot = Slot { of: None, key };
        Ok(self.found(state, private, &slot)?.is_some())
    }

    /// What it keeps under that name, for a mirror of its own to take.
    pub fn owned(&self, state: &State, private: &Path, key: &str) -> Result<Option<Owned>, Why> {
        if !(self.here || self.synced) {
            return Err(Why::Unagreed);
        }
        let key = key.to_owned();
        let slot = Slot { of: None, key };
        let found = self.found(state, private, &slot);
        Ok(found.map_err(|_| Why::Failed)?.map(|one| Owned {
            value: one.value,
            by: one.by,
        }))
    }

    /// When what travels under that name was last written. What stays on this computer may have no date.
    pub fn wrote(&self, state: &State, key: &str) -> Option<Timestamp> {
        let key = key.to_owned();
        let drawer = state.plugin_data.drawer(&whose(self.record), OWN)?;
        Some(drawer.get(&Slot { of: None, key })?.at)
    }

    /// Before the plugin is told anything of it here, where it may have never talked.
    pub fn heard(&self, private: &Path, state: &State) -> Result<(), Refused> {
        heard(private, self.record, state)
    }

    /// Writes in the log what a mirror of it has every computer keep.
    pub fn keep(
        &self,
        session: &mut Session,
        drawer: &'static str,
        now: Timestamp,
        ops: Vec<Op>,
    ) -> Result<(), Fault> {
        keep(session, self.record, drawer, now, ops)
    }

    pub fn seen(&self, session: &Mutex<Session>) -> Result<(Arc<State>, PathBuf), Refused> {
        let session = held(session);
        let (state, private) = (Arc::clone(&session.state), session.paths.private());
        drop(session);
        if self.synced {
            heard(&private, self.record, &state)?;
        }
        Ok((state, private))
    }

    fn aside(&self, private: &Path) -> Result<Aside, Refused> {
        match self.here {
            true => aside::read(private, &self.record.id),
            false => Ok(Aside::default()),
        }
    }

    fn names(&self, private: &Path) -> Result<BTreeMap<String, Value>, Refused> {
        match self.here {
            true => own::every(private, &self.record.id),
            false => Ok(BTreeMap::new()),
        }
    }

    /// Of the same name in two places the last one written stands, as between two computers; a name with no date is
    /// older than any.
    pub fn found(
        &self,
        state: &State,
        private: &Path,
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
    pub fn kept(&self, state: &State, private: &Path) -> Result<BTreeMap<Slot, Found>, Refused> {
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

    /// Where it says, or where that name is kept already.
    pub fn set(
        &self,
        session: &Mutex<Session>,
        (state, private): (&State, &Path),
        (slot, value): (Slot, Value),
        sync: Option<bool>,
        stopped: &dyn Fn() -> bool,
    ) -> Result<(), Fault> {
        let goes = match sync {
            Some(goes) => goes,
            None if !self.here => true,
            None => {
                let there = self.found(state, private, &slot)?;
                there.is_some_and(|one| one.synced)
            }
        };
        let needs = if goes { SYNCED } else { PERMISSION };
        if !holds(self.record, needs) {
            return Err(Refused::Lacks(missing(self.record, needs)).into());
        }
        if stopped() {
            return Err(Refused::Cancelled.into());
        }
        if goes {
            self.written(session, vec![(slot.clone(), Some(value))], stopped)?;
            if self.here {
                self.let_go_here(private, &slot)?;
            }
            return Ok(());
        }
        let id = &self.record.id;
        let beside = self.aside(private)?.get(&slot).is_some();
        let back = sync == Some(false) && self.synced && self.far(state, &slot);
        if slot.of.is_some() || (beside && !back) {
            aside::set(private, self.record, state, slot.clone(), value)?;
        } else {
            own::answered(private, id, own::Asked::set(&slot.key, value)?)?;
            if !self.synced {
                aside::dated(private, self.record, state, &slot.key)?;
            }
        }
        if back {
            self.written(session, vec![(slot.clone(), None)], stopped)?;
        }
        if back && beside && slot.of.is_none() {
            aside::delete(private, id, &slot)?;
        }
        Ok(())
    }

    /// Wherever it is, and whether there was any.
    pub fn delete(
        &self,
        session: &Mutex<Session>,
        (state, private): (&State, &Path),
        slot: Slot,
        stopped: &dyn Fn() -> bool,
    ) -> Result<bool, Fault> {
        if stopped() {
            return Err(Refused::Cancelled.into());
        }
        let far = self.synced && self.far(state, &slot);
        if far {
            self.written(session, vec![(slot.clone(), None)], stopped)?;
        }
        let near = self.here && self.let_go_here(private, &slot)?;
        Ok(far || near)
    }

    fn far(&self, state: &State, slot: &Slot) -> bool {
        let drawer = state.plugin_data.drawer(&whose(self.record), OWN);
        drawer.is_some_and(|all| all.contains_key(slot))
    }

    fn let_go_here(&self, private: &Path, slot: &Slot) -> Result<bool, Refused> {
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

pub fn refused(why: plugin_data::Refused, now: Timestamp) -> Fault {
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
