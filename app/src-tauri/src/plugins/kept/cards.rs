//! What a task and a document are told as to a plugin, wherever it finds them.

use jiff::civil::DateTime;
use tisty_core::State;
#[cfg(tisty_flag = "plugin_api_next")]
use tisty_core::Task;
use tisty_core::model::{DateSpec, Kept, Priority};
use tisty_plugin::calls::tasks;

pub fn priority(one: Priority) -> Option<tasks::Priority> {
    match one {
        Priority::Do => Some(tasks::Priority::Do),
        Priority::Decide => Some(tasks::Priority::Decide),
        Priority::Delegate => Some(tasks::Priority::Delegate),
        Priority::Minor => Some(tasks::Priority::Minor),
        Priority::Unset => None,
    }
}

#[cfg(tisty_flag = "plugin_api_next")]
pub const fn priority_of(one: tisty_plugin::calls::tasks::Priority) -> Priority {
    use tisty_plugin::calls::tasks::Priority as Asked;
    match one {
        Asked::Do => Priority::Do,
        Asked::Decide => Priority::Decide,
        Asked::Delegate => Priority::Delegate,
        Asked::Minor => Priority::Minor,
    }
}

pub fn when(spec: &DateSpec) -> String {
    if !spec.has_time {
        return spec.date().to_string();
    }
    here(spec).strftime("%Y-%m-%dT%H:%M").to_string()
}

/// When it is by the clock of this computer.
pub fn here(spec: &DateSpec) -> DateTime {
    let here = jiff::tz::TimeZone::system();
    match spec.floating || !spec.has_time {
        true => spec.at,
        false => spec
            .instant(&here)
            .map_or(spec.at, |at| at.to_zoned_datetime(here).datetime()),
    }
}

#[cfg(tisty_flag = "plugin_api_next")]
pub fn rings(task: &Task) -> Vec<String> {
    let mut all: Vec<DateTime> = task.reminders.iter().map(here).collect();
    all.sort_unstable();
    let said = |at: DateTime| at.strftime("%Y-%m-%dT%H:%M").to_string();
    all.into_iter().map(said).collect()
}

fn in_diary(state: &State, kept: &Kept) -> bool {
    let book = match kept.page_of {
        Some(up) => state.docs.get(&up),
        None => Some(kept),
    };
    book.is_some_and(|one| one.diary && one.page_of.is_none())
}

pub fn kind(state: &State, plugin: &str, kept: &Kept) -> String {
    let own = || {
        let mark = format!("{plugin}/");
        let kinds = kept.kinds.iter().flatten();
        kinds
            .into_iter()
            .find(|one| one.starts_with(&mark))
            .cloned()
    };
    match (in_diary(state, kept), kept.brainstorm) {
        (true, _) => "diary".to_owned(),
        (false, true) => "ideas".to_owned(),
        (false, false) => own().unwrap_or_else(|| "doc".to_owned()),
    }
}
