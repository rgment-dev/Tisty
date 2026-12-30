use rusqlite::{Connection, params};

use super::Cache;
use crate::agent_left::{AllLeft, about};
use crate::{Event, Op, State};

/// Every row anew, inside the transaction of whoever writes the cache whole.
pub(super) fn written(db: &Connection, state: &State) -> rusqlite::Result<()> {
    db.execute("DELETE FROM agent_left", [])?;
    let mut row = db.prepare("INSERT INTO agent_left VALUES (?,?)")?;
    for (id, left) in &state.agent_left {
        row.execute(params![
            id.to_string(),
            serde_json::to_string(left).unwrap_or_default()
        ])?;
    }
    Ok(())
}

impl Cache {
    /// Read whole or not at all: a row lost would read as words never left.
    pub(super) fn every_left_row(&self) -> Option<AllLeft> {
        let mut asked = self.db.prepare("SELECT id, said FROM agent_left").ok()?;
        let rows = asked
            .query_map([], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })
            .ok()?;
        rows.map(|one| {
            let (id, said) = one.ok()?;
            Some((id.parse().ok()?, serde_json::from_str(&said).ok()?))
        })
        .collect()
    }

    pub(super) fn left_rows_up(&self, state: &State, events: &[Event]) -> rusqlite::Result<()> {
        // A delete takes along what was left about it, on rows it never names.
        if events.iter().any(|event| event.op.destroys()) {
            return written(&self.db, state);
        }
        for event in events {
            let Op::AgentLeft { d } = &event.op else {
                continue;
            };
            let Some(id) = about(&d.of) else {
                continue;
            };
            match state.agent_left.get(&id) {
                Some(left) => self.db.execute(
                    "INSERT OR REPLACE INTO agent_left VALUES (?,?)",
                    params![
                        id.to_string(),
                        serde_json::to_string(left).unwrap_or_default()
                    ],
                )?,
                None => self
                    .db
                    .execute("DELETE FROM agent_left WHERE id = ?", [id.to_string()])?,
            };
        }
        Ok(())
    }
}
