//! What the person is being asked about places now, and what they gave for one time alone. None of it outlives Tisty.

use std::collections::BTreeMap;
use std::sync::Mutex;

use tisty_plugin::calls::Refused;
use tisty_plugin::calls::files::{PlaceKind, PlaceUse};
use tisty_plugin::placed::{Placed, Places};
use tisty_plugin::record::Installed;

use super::{granted, kept, locked, may};
use crate::plugins::kept::approved::Approved;
use crate::{Answer, Refusal};

/// What the person is being asked and what they chose for one time alone, each by plugin and window.
#[derive(Default)]
pub struct Placing {
    sheets: Mutex<BTreeMap<(String, String), Sheet>>,
    once: Mutex<BTreeMap<(String, String), Places>>,
}

impl Placing {
    pub fn closed(&self, window: &str) {
        let mut all = locked(&self.once);
        all.retain(|(_, at), _| at != window);
        locked(&self.sheets).retain(|(_, at), _| at != window);
    }

    // What it asked goes too: a yes on its way would be kept for the next page of the plugin.
    pub fn page_closed(&self, plugin: &str, window: &str) {
        let mut all = locked(&self.once);
        all.remove(&(plugin.to_owned(), window.to_owned()));
        locked(&self.sheets).remove(&(plugin.to_owned(), window.to_owned()));
    }

    pub fn keep_once(
        &self,
        plugin: &str,
        asked: &Sheet,
        chosen: Vec<Placed>,
    ) -> Result<Vec<Placed>, Refused> {
        let mut all = locked(&self.once);
        let stands = locked(&self.sheets)
            .get(&(plugin.to_owned(), asked.window.clone()))
            .is_some_and(|one| one.ticket == asked.ticket);
        if !stands {
            return Err(Refused::Cancelled);
        }
        let mine = all
            .entry((plugin.to_owned(), asked.window.clone()))
            .or_default();
        kept(mine, chosen, asked.name.as_deref())
    }

    pub fn for_once(&self, plugin: &str, window: &str) -> Places {
        locked(&self.once)
            .get(&(plugin.to_owned(), window.to_owned()))
            .cloned()
            .unwrap_or_default()
    }

    /// What is asked last in a window is all the person is asked there for the plugin: a yes to what came before is late.
    pub fn ask(&self, plugin: &str, sheet: Sheet) {
        locked(&self.sheets).insert((plugin.to_owned(), sheet.window.clone()), sheet);
    }

    /// What the person looked for joins what that sheet offers, while it is the one they are asked.
    pub fn offer(
        &self,
        (plugin, window): (&str, &str),
        ticket: &str,
        found: impl IntoIterator<Item = (String, Placed)>,
    ) -> Answer<()> {
        let mut sheets = locked(&self.sheets);
        let now = sheets
            .get_mut(&(plugin.to_owned(), window.to_owned()))
            .filter(|one| one.ticket == ticket)
            .ok_or_else(|| Refusal::of("stopped"))?;
        now.offers.extend(found);
        Ok(())
    }

    pub fn answered(&self, plugin: &str, window: &str) {
        locked(&self.sheets).remove(&(plugin.to_owned(), window.to_owned()));
    }
}

/// One question to the person: what it is for, and each place it offers under a ticket only Tisty's window holds.
#[derive(Debug, Clone)]
pub struct Sheet {
    pub ticket: String,
    pub print: String,
    pub window: String,
    pub kind: PlaceKind,
    pub uses: Vec<PlaceUse>,
    pub once: bool,
    pub endings: Vec<String>,
    /// Of the one place it asks about, which keeps it wherever the person puts it.
    pub name: Option<String>,
    pub offers: BTreeMap<String, Placed>,
}

pub fn asked_now(
    placing: &Placing,
    approved: &Approved,
    (id, ticket, window): (&str, &str, &str),
) -> Answer<(Installed, Sheet)> {
    let record = approved.record(id).ok_or_else(|| Refusal::of("stopped"))?;
    let sheet = locked(&placing.sheets)
        .get(&(id.to_owned(), window.to_owned()))
        .filter(|one| one.ticket == ticket && one.print == record.print)
        .cloned()
        .ok_or_else(|| Refusal::of("stopped"))?;
    let needs = |id| granted(&record, id);
    may(&needs, &sheet.uses, sheet.kind, sheet.once).map_err(|_| Refusal::of("stopped"))?;
    Ok((record, sheet))
}

#[cfg(test)]
#[path = "asked_test.rs"]
mod tests;
