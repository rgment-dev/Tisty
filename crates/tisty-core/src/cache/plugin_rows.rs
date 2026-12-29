use rusqlite::{Connection, params};

use super::Cache;
use crate::event::{OwnKept, Whose};
use crate::plugin_data::{Day, Held, PluginData, Slot, Writer};
use crate::{Event, Op, State};

const SPENT: &str = "plugin_spent";
const GONE: &str = "plugin_gone";

fn said(one: &impl serde::Serialize) -> String {
    serde_json::to_string(one).unwrap_or_default()
}

/// Every row anew, inside the transaction of whoever writes the cache whole.
pub(super) fn written(db: &Connection, state: &State) -> rusqlite::Result<()> {
    db.execute("DELETE FROM plugin_data", [])?;
    let mut row = db.prepare("INSERT INTO plugin_data VALUES (?,?,?,?,?)")?;
    for ((whose, drawer), all) in &state.plugin_data.drawers {
        for (slot, held) in all {
            row.execute(params![
                whose.plugin,
                whose.loose,
                drawer,
                said(slot),
                said(held)
            ])?;
        }
    }
    counted_up(db, state)
}

fn counted_up(db: &Connection, state: &State) -> rusqlite::Result<()> {
    let spent: Vec<(&Writer, &Day)> = state.plugin_data.spent.iter().collect();
    db.execute(
        "INSERT OR REPLACE INTO meta VALUES (?, ?)",
        [SPENT, &said(&spent)],
    )?;
    let gone: Vec<_> = (state.plugin_data.gone.iter())
        .map(|(at, all)| (at, all.iter().collect::<Vec<_>>()))
        .collect();
    db.execute(
        "INSERT OR REPLACE INTO meta VALUES (?, ?)",
        [GONE, &said(&gone)],
    )?;
    Ok(())
}

fn row_up(db: &Connection, state: &State, d: &OwnKept) -> rusqlite::Result<()> {
    let slot = Slot {
        of: d.of.clone(),
        key: d.key.clone(),
    };
    let (plugin, loose) = (&d.whose.plugin, d.whose.loose);
    let held = state.plugin_data.drawer(&d.whose, &d.drawer);
    match held.and_then(|all| all.get(&slot)) {
        Some(held) => db.execute(
            "INSERT OR REPLACE INTO plugin_data VALUES (?,?,?,?,?)",
            params![plugin, loose, d.drawer, said(&slot), said(held)],
        )?,
        None => db.execute(
            "DELETE FROM plugin_data WHERE plugin = ? AND loose = ? AND drawer = ? AND slot = ?",
            params![plugin, loose, d.drawer, said(&slot)],
        )?,
    };
    Ok(())
}

impl Cache {
    /// Read whole or not at all: a value lost here would be written over by the next one kept.
    pub(super) fn every_plugin_row(&self) -> Option<PluginData> {
        let mut data = PluginData::default();
        let mut asked = self
            .db
            .prepare("SELECT plugin, loose, drawer, slot, held FROM plugin_data")
            .ok()?;
        let rows = asked
            .query_map([], |row| {
                let whose = Whose {
                    plugin: row.get(0)?,
                    loose: row.get(1)?,
                };
                let (slot, held): (String, String) = (row.get(3)?, row.get(4)?);
                Ok(((whose, row.get(2)?), slot, held))
            })
            .ok()?;
        for row in rows {
            let (drawer, slot, held) = row.ok()?;
            let slot: Slot = serde_json::from_str(&slot).ok()?;
            let held: Held = serde_json::from_str(&held).ok()?;
            data.drawers.entry(drawer).or_default().insert(slot, held);
        }
        let spent: Vec<(Writer, Day)> = serde_json::from_str(&self.meta(SPENT)?).ok()?;
        data.spent = spent.into_iter().collect();
        let gone: Vec<(_, Vec<_>)> = serde_json::from_str(&self.meta(GONE)?).ok()?;
        let gone = gone
            .into_iter()
            .map(|(at, all)| (at, all.into_iter().collect()));
        data.gone = gone.collect();
        Some(data)
    }

    pub(super) fn plugin_rows_up(&self, state: &State, events: &[Event]) -> rusqlite::Result<()> {
        // A delete takes along what hung from it, on rows it never names.
        if events.iter().any(|event| event.op.destroys()) {
            return written(&self.db, state);
        }
        let mut kept = false;
        for event in events {
            if let Op::OwnKept { d } = &event.op {
                row_up(&self.db, state, d)?;
                kept = true;
            }
        }
        match kept {
            true => counted_up(&self.db, state),
            false => Ok(()),
        }
    }
}
