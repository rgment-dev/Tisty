#[cfg(tisty_flag = "plugin_api_next")]
use tisty_core::model::Priority;
use tisty_core::model::{DateSpec, ListId};
use tisty_core::{State, Task};
use tisty_plugin::bridge::{Target, reaches};
use tisty_plugin::calls::{Day, Fault, Id};
use tisty_plugin::record::Installed;

use super::PERMISSION;
use crate::plugin_bridge::Refused;
#[cfg(tisty_flag = "plugin_api_next")]
use crate::plugin_bridge::lacks;

pub(crate) fn reached(record: &Installed, list: Option<ListId>) -> bool {
    let list = list.map(|one| one.to_string());
    reaches(
        record,
        PERMISSION,
        Target::Task {
            list: list.as_deref(),
        },
    )
}

pub(crate) fn list_named(
    state: &State,
    record: &Installed,
    said: Option<Id>,
) -> Result<Option<ListId>, Fault> {
    let Some(Id(id)) = said else {
        return Ok(None);
    };
    match state.lists.get(&id) {
        Some(list) if !list.archived && reached(record, Some(id)) => Ok(Some(id)),
        _ => Err(Refused::Missing.into()),
    }
}

pub(crate) fn list_for(
    state: &State,
    record: &Installed,
    said: Option<Id>,
) -> Result<Option<ListId>, Fault> {
    match list_named(state, record, said)? {
        Some(list) => Ok(Some(list)),
        None if reached(record, None) => Ok(None),
        None => Err(Fault::invalid("list")),
    }
}

pub(crate) fn task_of<'a>(
    state: &'a State,
    record: &Installed,
    id: Id,
) -> Result<&'a Task, Refused> {
    let task = state
        .tasks
        .get(&id.0)
        .filter(|task| !task.put_away() && reached(record, task.list))
        .ok_or(Refused::Missing)?;
    task.is_open().then_some(task).ok_or(Refused::Locked)
}

pub(crate) fn spec(day: Day) -> DateSpec {
    let zone = jiff::tz::TimeZone::system();
    let zone = zone.iana_name().unwrap_or("UTC");
    match day {
        Day::Whole(date) => DateSpec::all_day(date, zone),
        Day::At(at) => DateSpec::floating(at, zone),
    }
}

/// Each once and in order. One with no hour would ring at midnight, which nobody means.
#[cfg(tisty_flag = "plugin_api_next")]
pub(crate) fn rings(all: impl Iterator<Item = Day>) -> Result<Vec<DateSpec>, Fault> {
    let all = all.map(|at| match at {
        Day::At(_) => Ok(spec(at)),
        Day::Whole(_) => Err(Fault::invalid("reminders")),
    });
    let mut all = all.collect::<Result<Vec<_>, _>>()?;
    all.sort_by_key(|one| one.at);
    all.dedup_by_key(|one| one.at);
    Ok(all)
}

#[cfg(tisty_flag = "plugin_api_next")]
pub(crate) const fn priority_of(one: tisty_plugin::calls::tasks::Priority) -> Priority {
    use tisty_plugin::calls::tasks::Priority as Asked;
    match one {
        Asked::Do => Priority::Do,
        Asked::Decide => Priority::Decide,
        Asked::Delegate => Priority::Delegate,
        Asked::Minor => Priority::Minor,
    }
}

/// What it leaves to ring shows as a notice of the system, so it asks for the same yes as one of its own.
#[cfg(tisty_flag = "plugin_api_next")]
pub(crate) fn may_ring(record: &Installed) -> Result<(), Refused> {
    use tisty_plugin::calls::tending::RINGS;
    match tisty_plugin::bridge::holds(record, RINGS) {
        true => Ok(()),
        false => Err(lacks::of(record, RINGS)),
    }
}
