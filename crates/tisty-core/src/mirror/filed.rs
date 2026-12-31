//! Which documents went to the files of a folder that a union keeps both ways, said to every computer. One that never
//! wrote them knows by it whose file it is, though its document was deleted for good or filed elsewhere.

use std::path::Path;

use jiff::Timestamp;
use serde_json::Value;

use super::book::one_name_anywhere;
use super::union::{Laid, signed};
use super::{Book, Row};
use crate::State;
use crate::event::{DeviceId, Op, Whose};
use crate::linked::printed;
use crate::model::DocId;
use crate::plugin_data::{MOST_KEYS, Refused, Slot};

/// A drawer of Tisty's. Each document has a key of its own for each file, so no computer writes over what another said.
pub const FILED: &str = "filed";

/// The way to a file from the folder of its place, said the same on every system.
pub(super) fn inside(root: &Path, at: &Path) -> Option<String> {
    let steps = at.strip_prefix(root).ok()?.iter();
    let steps: Option<Vec<&str>> = steps.map(|step| step.to_str()).collect();
    Some(steps?.join("/"))
}

// Only its print: where the person keeps their files is not said to the log.
fn file(from: &str, inside: &str) -> String {
    let name = one_name_anywhere(inside);
    printed(format!("tisty.filed.v1\0{from}\0{name}").as_bytes())
}

// Hung from its document, it would be gone with it.
fn slot(key: String) -> Slot {
    Slot { of: None, key }
}

/// The documents that some computer said went to that file.
pub(super) fn went(state: &State, whose: &Whose, from: &str, inside: &str) -> Vec<DocId> {
    let Some(all) = state.plugin_data.drawer(whose, FILED) else {
        return Vec::new();
    };
    let file = format!("{}.", file(from, inside));
    let all = all.range(slot(file.clone())..);
    all.map_while(|(slot, _)| slot.key.strip_prefix(&file))
        .filter_map(|doc| doc.parse().ok())
        .collect()
}

impl State {
    /// What leaves said where the documents of the book went, by the unions of that plugin that take new files or may
    /// be told to on another computer. What there is no room for is not said.
    pub fn filing(
        &self,
        by: &DeviceId,
        now: Timestamp,
        whose: &Whose,
        (book, laid): (&Book, &Laid),
    ) -> Result<Vec<Op>, Refused> {
        let mut asked = Vec::new();
        let sets = self.mirrors().filter(|one| one.whose == whose);
        let sets = sets.filter_map(|one| Some((one.name(), one.union?)));
        let mut sets: Vec<_> = sets.filter(|(_, one)| one.may_bear()).collect();
        sets.sort_by_key(|(_, one)| !one.bears());
        for (name, union) in sets {
            let Some(target) = union.to.first() else {
                continue;
            };
            let from = signed(&name, &target.place);
            let Some(root) = laid.looked.get(&from) else {
                continue;
            };
            let slot = |row: &Row| {
                let doc: DocId = row.doc.parse().ok()?;
                let inside = inside(root, &row.at)?;
                Some(slot(format!("{}.{doc}", file(&from, &inside))))
            };
            let rows = book.rows().filter(|row| row.from == from);
            asked.extend(rows.filter_map(slot));
        }
        let said = self.plugin_data.drawer(whose, FILED);
        asked.retain(|slot| said.is_none_or(|said| !said.contains_key(slot)));
        asked.truncate(MOST_KEYS.saturating_sub(self.room_taken(whose, FILED).keys));
        let asked = asked
            .into_iter()
            .map(|slot| (slot, Some(Value::Bool(true))));
        self.keeping(by, now, whose, FILED, asked.collect())
    }
}

#[cfg(test)]
#[path = "filed_test.rs"]
mod tests;
