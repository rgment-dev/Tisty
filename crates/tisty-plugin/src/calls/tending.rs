use serde::Deserialize;

use super::tasks::{LONGEST_STEP, LONGEST_TITLE, MOST_STEPS, Priority};
use super::things::{LONGEST_TAG, MOST_TAGS, Settled};
use super::{Call, Change, Day, Few, Id, Line, Maybe, Text};
use crate::family::{Family, narrowed, writes};
use crate::permission::{Class, Narrowing};

pub const LONGEST_STEP_ID: usize = 64;
pub const MOST_REMINDERS: usize = 10;

const CHANGE: &str = "tasks.change";
const CLOSE: &str = "tasks.close";
/// A reminder rings as a notice of the system, with words the plugin may have written.
pub const RINGS: &str = "notices.show";

pub const FAMILY: Family = Family {
    permissions: &[
        narrowed(CHANGE, Class::Medium, Narrowing::OptionalList).ready(),
        narrowed(CLOSE, Class::Medium, Narrowing::OptionalList).ready(),
    ],
    doors: &[
        writes("tasks.update", &[CHANGE]).may(&[RINGS]).ready(),
        writes("tasks.close", &[CLOSE]).ready(),
    ],
};

/// One step to add, change or take out.
#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct StepChange {
    /// The id of the step, as tasks.get gives it. Left out, it is a new one, and text is needed.
    #[serde(default)]
    pub id: Maybe<Text<LONGEST_STEP_ID>>,
    /// What it is to say.
    #[serde(default)]
    pub text: Maybe<Line<LONGEST_STEP>>,
    /// Whether it is ticked.
    #[serde(default)]
    pub done: Maybe<bool>,
    /// Whether to take it out.
    #[serde(default)]
    pub remove: Maybe<bool>,
}

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TasksUpdate {
    /// The id of the task, as tasks.list gives it. What is left out stays as it is.
    pub id: Id,
    /// What it is called. The reminders it has ring with this name, which needs no other permission.
    #[serde(default)]
    pub title: Maybe<Line<LONGEST_TITLE>>,
    /// The id of the list it goes in, or null for none.
    #[serde(default)]
    pub list: Change<Id>,
    /// The day it is for, or null for none.
    #[serde(default)]
    pub day: Change<Day>,
    /// The day it is due by, or null for none.
    #[serde(default)]
    pub deadline: Change<Day>,
    /// How it is put first, or null for no way.
    #[serde(default)]
    pub priority: Change<Priority>,
    /// When it is to ring, each with its hour, in the person's own time. These take the place of those it had. A new one needs notices.show too.
    #[serde(default)]
    pub reminders: Maybe<Few<Day, MOST_REMINDERS>>,
    /// The tags to put on it, without #.
    #[serde(default)]
    pub add_tags: Maybe<Few<Line<LONGEST_TAG>, MOST_TAGS>>,
    /// The tags to take off it, without #.
    #[serde(default)]
    pub remove_tags: Maybe<Few<Line<LONGEST_TAG>, MOST_TAGS>>,
    /// The steps to add, change or take out. The rest stay.
    #[serde(default)]
    pub steps: Maybe<Few<StepChange, MOST_STEPS>>,
}

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct TasksClose {
    /// The id of the task, as tasks.list gives it.
    pub id: Id,
    /// Whether to open it again instead. Left out, it is closed as done.
    #[serde(default)]
    pub reopen: Maybe<bool>,
}

impl Call for TasksUpdate {
    const NAME: &'static str = "tasks.update";
    type Value = Settled;
}

impl Call for TasksClose {
    const NAME: &'static str = "tasks.close";
    type Value = Settled;
}

#[cfg(feature = "contract")]
pub(super) mod told;
