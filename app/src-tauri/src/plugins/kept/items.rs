//! What each plugin changed of its own entries while it is open.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use serde::Serialize;
use tisty_core::model::FolderId;
use tisty_plugin::calls::items::{A_WHILE_MS, ItemChange, ItemKind, MOST_AT_A_TIME};
use tisty_plugin::calls::{Change, Refused};
use tisty_plugin::record::Installed;

use super::approved::Approved;

pub(crate) const A_WHILE: Duration = Duration::from_millis(A_WHILE_MS);

pub(crate) type Named = (ItemKind, String);

/// The window of a block of the plugin the call comes from, or none for its other pages.
pub(crate) type At<'a> = Option<&'a str>;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Standing {
    hidden: bool,
    disabled: bool,
    active: bool,
    count: u32,
    #[serde(rename = "countLabel", skip_serializing_if = "Option::is_none")]
    count_label: Option<String>,
    #[serde(skip)]
    folders: BTreeSet<FolderId>,
}

#[derive(Default)]
struct Said {
    print: String,
    now: BTreeMap<Named, Standing>,
    begun: VecDeque<Instant>,
}

/// What each plugin changed of its own entries, only while it is open as it was when it said so: those of the main
/// window together, and those of a block's window by its label.
#[derive(Default)]
pub struct Items(Mutex<BTreeMap<(String, Option<String>), Said>>);

fn spot(id: &str, at: At) -> (String, Option<String>) {
    (id.to_owned(), at.map(str::to_owned))
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Item {
    plugin: String,
    kind: ItemKind,
    id: String,
    #[serde(flatten)]
    now: Standing,
}

pub(crate) struct Changed {
    pub named: Named,
    pub change: ItemChange,
    pub in_block: bool,
}

impl Standing {
    fn with(self, change: &ItemChange) -> Self {
        Self {
            hidden: change.hidden.0.unwrap_or(self.hidden),
            disabled: change.disabled.0.unwrap_or(self.disabled),
            active: change.active.0.unwrap_or(self.active),
            count: match change.count {
                Change::Keep => self.count,
                Change::Clear => 0,
                Change::Set(count) => count,
            },
            count_label: match &change.count_label {
                Change::Keep => self.count_label,
                Change::Clear => None,
                Change::Set(label) => Some(label.as_str().to_owned()),
            },
            folders: match &change.folders.0 {
                Some(said) => said.iter().map(|one| one.0).collect(),
                None => self.folders,
            },
        }
    }
}

impl Items {
    pub(crate) fn paced(&self, id: &str, at: At, now: Instant) -> Result<(), Refused> {
        let mut all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let said = all.entry(spot(id, at)).or_default();
        said.begun
            .retain(|at| now.saturating_duration_since(*at) < A_WHILE);
        if said.begun.len() >= MOST_AT_A_TIME {
            return Err(Refused::Busy);
        }
        said.begun.push_back(now);
        Ok(())
    }

    // Asked with the lock held, a stop that came before `forget` never lets the old page write after it.
    pub(crate) fn change(
        &self,
        (id, print): (&str, &str),
        changes: &[Changed],
        at: At,
        stopped: &dyn Fn() -> bool,
    ) -> Result<(), Refused> {
        let mut all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if stopped() {
            return Err(Refused::Cancelled);
        }
        for one in changes {
            let spot = spot(id, at.filter(|_| one.in_block));
            let said = all.entry(spot).or_default();
            if said.print != print {
                print.clone_into(&mut said.print);
                said.now.clear();
            }
            let now = said.now.entry(one.named.clone()).or_default();
            *now = std::mem::take(now).with(&one.change);
        }
        Ok(())
    }

    /// Whether the plugin, as it is now, said that option goes in the menu of that folder.
    pub(crate) fn goes_in(&self, record: &Installed, bar: &str, folder: FolderId) -> bool {
        let all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let said = all.get(&spot(&record.id, None));
        said.filter(|said| said.print == record.print)
            .and_then(|said| said.now.get(&(ItemKind::Bar, bar.to_owned())))
            .is_some_and(|now| now.folders.contains(&folder))
    }

    pub(crate) fn forget(&self, id: &str, at: At) {
        let mut all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(said) = all.get_mut(&(id.to_owned(), at.map(str::to_owned))) {
            said.now.clear();
        }
    }

    pub(crate) fn unlabel(&self, at: At) -> BTreeSet<String> {
        let mut all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let mut whose = BTreeSet::new();
        for ((plugin, window), said) in all.iter_mut() {
            if window.as_deref() != at {
                continue;
            }
            for now in said.now.values_mut() {
                if now.count_label.take().is_some() && now.count > 0 {
                    whose.insert(plugin.clone());
                }
            }
        }
        whose
    }

    #[cfg(test)]
    pub(crate) fn is_taken(&self) -> bool {
        self.0.try_lock().is_err()
    }

    pub fn closed(&self, window: &str) {
        let mut all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        all.retain(|(_, at), _| at.as_deref() != Some(window));
    }

    pub(crate) fn standing(&self, approved: &Approved, at: At) -> Vec<Item> {
        let mut all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        all.retain(|(id, _), said| {
            approved
                .record(id)
                .is_some_and(|record| said.print.is_empty() || record.print == said.print)
        });
        all.iter()
            .filter(|((_, window), _)| window.as_deref() == at)
            .flat_map(|((plugin, _), said)| {
                said.now.iter().map(|((kind, id), now)| Item {
                    plugin: plugin.clone(),
                    kind: *kind,
                    id: id.clone(),
                    now: now.clone(),
                })
            })
            .filter(|one| one.now != Standing::default())
            .collect()
    }
}
