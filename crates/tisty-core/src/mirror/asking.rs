//! How much of a mirror waits for the person, as they chose it on this computer over what its union asks for.

use serde::{Deserialize, Serialize};

use super::{Grant, Union, Ways};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Asking {
    /// Before every change.
    Each,
    /// Once for each document, before it first goes out.
    First,
    Free,
}

impl Asking {
    /// What a union asks for by itself, or nothing for one that asks in one of its two ways alone.
    pub fn of(union: &Union) -> Option<Self> {
        let asks = union.asks.both(union.ways);
        match union.first && union.ways.out {
            _ if asks == union.ways => Some(Self::Each),
            _ if !asks.none() => None,
            true => Some(Self::First),
            false => Some(Self::Free),
        }
    }

    /// What the person may choose for one. The first time is of what goes out.
    pub fn offered(union: &Union) -> &'static [Self] {
        match union.ways.out {
            // Its plugin is asked for the words of each side, and it is refused to ask the person each time.
            _ if union.shaped.is_some() => &[],
            true => &[Self::Each, Self::First, Self::Free],
            false => &[Self::Each, Self::Free],
        }
    }

    /// Whether it may be chosen for a union and lets nothing pass that the union would ask about.
    pub fn as_strict_as(self, union: &Union) -> bool {
        let asks = Self::of(union);
        Self::offered(union).contains(&self)
            && match self {
                Self::Each => true,
                Self::First => matches!(asks, Some(Self::First | Self::Free)),
                Self::Free => asks == Some(Self::Free),
            }
    }
}

impl Grant {
    /// The ways in which the person is asked each time, and whether each document waits the first.
    pub(super) fn asks(&self, union: &Union) -> (Ways, bool) {
        match self.asking {
            None => (union.asks, union.first),
            Some(Asking::Each) => (union.ways, false),
            Some(Asking::First) => (Ways::default(), true),
            Some(Asking::Free) => (Ways::default(), false),
        }
    }
}

#[cfg(test)]
#[path = "asking_test.rs"]
mod tests;
