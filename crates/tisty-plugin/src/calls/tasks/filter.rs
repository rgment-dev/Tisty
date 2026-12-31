use serde::Deserialize;

use super::{Owner, Priority, TaskStatus};
use crate::calls::things::{LONGEST_TAG, MOST_TAGS};
use crate::calls::{Few, Id, Line, Maybe, WholeDay};

pub const MOST_LISTS: usize = 20;
pub const MOST_PRIORITIES: usize = 4;

/// Some days in a row. With neither end, any day.
#[derive(Debug, Clone, Copy, Default, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct DaySpan {
    /// The first one.
    #[serde(default)]
    pub from: Maybe<WholeDay>,
    /// The last one, that day too.
    #[serde(default)]
    pub to: Maybe<WholeDay>,
}

/// Which tasks: those that meet all of what it says. An empty list asks for nothing.
#[derive(Debug, Default, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TaskFilter {
    /// Whether they are still to do or done.
    #[serde(default)]
    pub status: Maybe<TaskStatus>,
    /// The ids of some lists, for the tasks in any of them.
    #[serde(default)]
    pub lists: Maybe<Few<Id, MOST_LISTS>>,
    /// The tags it wears, all of them, without #.
    #[serde(default)]
    pub tags: Maybe<Few<Line<LONGEST_TAG>, MOST_TAGS>>,
    /// Any of these priorities.
    #[serde(default)]
    pub priorities: Maybe<Few<Priority, MOST_PRIORITIES>>,
    /// The day it is for. One with no day is left out.
    #[serde(default)]
    pub day: Maybe<DaySpan>,
    /// The day it is due by. One with no deadline is left out.
    #[serde(default)]
    pub deadline: Maybe<DaySpan>,
    /// Whose it is.
    #[serde(default)]
    pub owner: Maybe<Owner>,
    /// The id of a task, for its parts.
    #[serde(default)]
    pub part_of: Maybe<Id>,
}
