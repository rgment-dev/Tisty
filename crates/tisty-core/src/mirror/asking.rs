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
    /// As free, and the person is told of what it did.
    Tells,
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
            true => &[Self::Each, Self::First, Self::Tells, Self::Free],
            false => &[Self::Each, Self::Tells, Self::Free],
        }
    }

    /// What is left of it over a union that is not the one it was chosen for: nothing that lets more pass than the union
    /// does by itself.
    pub fn over(self, union: &Union) -> Option<Self> {
        let asks = Self::of(union);
        let left = match self {
            Self::Each => Self::Each,
            Self::First if matches!(asks, Some(Self::First | Self::Free)) => Self::First,
            // It asks about what comes in alone, and nothing between the two asks about both.
            Self::First if union.ways.out && !union.asks.out && !union.first => Self::Each,
            Self::Free | Self::Tells if asks == Some(Self::Free) => self,
            _ => return None,
        };
        Self::offered(union).contains(&left).then_some(left)
    }
}

impl Grant {
    /// The ways in which the person is asked each time, and whether each document waits the first.
    pub fn asks(&self, union: &Union) -> (Ways, bool) {
        match self.asking {
            None => (union.asks, union.first),
            Some(Asking::Each) => (union.ways, union.first),
            Some(Asking::First) => (Ways::default(), true),
            Some(Asking::Free | Asking::Tells) => (Ways::default(), false),
        }
    }
}

#[cfg(test)]
#[path = "asking_test.rs"]
mod tests;
