use std::collections::BTreeMap;
use std::sync::Mutex;

use serde_json::Value;
use tisty_core::api::programs::plugin_data::Slot;
use tisty_core::state::State;
use tisty_plugin::bridge::Method;
use tisty_plugin::calls::own::{Deleted, Key, StoreDelete, StoreGet, StoreList, StoreSet, Stored};
use tisty_plugin::calls::store::{MOST_AT_ONCE, StoreCard, StoreGetAll};
use tisty_plugin::calls::things::Thing;
use tisty_plugin::calls::{Fault, Listed, Refused, json, read};
use tisty_plugin::record::Installed;

use crate::plugin_bridge::admitted;
use crate::plugin_next::Asked;
use crate::plugins::asking::hanging::{hung, told};
use crate::plugins::kept::stored::Store;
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
            let StoreSet {
                key,
                value,
                of,
                sync,
            } = read(args)?;
            let (state, private) = store.seen(session)?;
            let slot = slot(&state, record, key, of.0)?;
            store.set(session, (&state, &private), (slot, value), sync.0, stopped)?;
            Ok(Value::Null)
        }
        Method::StoreDelete => {
            let StoreDelete { key, of } = read(args)?;
            let (state, private) = store.seen(session)?;
            let slot = slot(&state, record, key, of.0)?;
            let deleted = store.delete(session, (&state, &private), slot, stopped)?;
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

#[cfg(test)]
#[path = "answer_test.rs"]
mod tests;

#[cfg(test)]
#[path = "attempt_test.rs"]
mod attempts;
