use serde_json::{Value, json};
use tisty_core::api::tasks::standing;
use tisty_core::model::{DateSpec, Task};

use super::super::super::looking::standing_of;
use super::super::project;
use crate::mcp::kept::asked::text;
use crate::mcp::kept::naming_tasks::standing;
use crate::mcp::kept::refused::Refused;
use crate::mcp::kept::within_reach;

// Asked what is due, the day that binds comes first: the deadline, else the planned day; on the same day, what moved last comes first, so a task just made is not left on a later page.
pub(super) fn in_their_order(all: &mut [&Task], open_first: bool, by_due: bool) {
    all.sort_by_cached_key(|one| {
        let after_the_open = open_first && !one.is_open();
        let owed = one
            .deadline
            .as_ref()
            .filter(|_| by_due)
            .or(one.date.as_ref());
        (
            after_the_open,
            owed.map(|d| d.date()),
            std::cmp::Reverse(project::last_moved(one)),
            one.id,
        )
    });
}

pub(super) fn due_asked(
    args: &Value,
) -> Result<Option<(standing::Standing, jiff::civil::Date)>, Refused> {
    use tisty_core::api::tasks::standing::Standing;
    let how = match text(args, "due").as_deref() {
        None => return Ok(None),
        Some("overdue") => Standing::Overdue,
        Some("today") => Standing::Today,
        Some("soon") => Standing::DueSoon,
        Some(other) => {
            return Err(Refused::Tool(format!(
                "`due` is overdue, today or soon, not {other:?}."
            )));
        }
    };
    Ok(Some((how, jiff::ZonedDateTime::now().date())))
}

// A deadline today stands as due soon, and a day today under a far deadline as underway; asked for today, both are, never what is overdue.
pub(super) fn due_as_asked(
    task: &Task,
    want: standing::Standing,
    today: jiff::civil::Date,
) -> bool {
    use tisty_core::api::tasks::standing::Standing;
    let Some(how) = standing_of(task, today) else {
        return false;
    };
    let on_the_day = |day: Option<&DateSpec>| day.is_some_and(|one| one.date() == today);
    how == want
        || (want == Standing::Overdue && how == Standing::Late)
        || (want == Standing::Today
            && how != Standing::Overdue
            && (on_the_day(task.date.as_ref()) || on_the_day(task.deadline.as_ref())))
}

// Nothing due is read as a broken filter unless the answer says how wide the filter is.
pub(super) fn due_window(how: standing::Standing) -> String {
    use tisty_core::api::tasks::standing::{DUE_SOON_DAYS, Standing};
    let what = match how {
        Standing::Today => "`today` is a day or a deadline that falls today".to_string(),
        Standing::DueSoon => format!("`soon` is a deadline within {DUE_SOON_DAYS} days"),
        _ => "`overdue` is a deadline already past, or a day already past on a task with no \
              deadline"
            .to_string(),
    };
    format!("{what}; for a wider window send `date_from` and `date_to`.")
}

// A reader of the text alone still learns what presses and when, not only what `structuredContent` says.
pub(super) fn standing_said(task: &Task, today: jiff::civil::Date) -> String {
    let status = match task.resolved.as_ref().filter(|_| task.is_open()) {
        Some(word) => format!(
            "{}, said {} and waiting for the person",
            standing(task),
            within_reach::marked_as(word)
        ),
        None => standing(task),
    };
    let Some(how) = standing_of(task, today).and_then(|how| match due_today(task, how, today) {
        true => Some("due today".to_string()),
        false => json!(how).as_str().map(|one| one.replace('_', " ")),
    }) else {
        return status;
    };
    let on = |said: &str, day: Option<&DateSpec>| {
        day.map_or_else(String::new, |one| format!(", {said}{}", one.date()))
    };
    format!(
        "{status}, {how}{}{}",
        on("", task.date.as_ref()),
        on("due ", task.deadline.as_ref())
    )
}

/// The core reads a deadline today as due soon; asked what is due, it reads as due today.
pub(in crate::mcp) fn due_today(
    task: &Task,
    how: standing::Standing,
    today: jiff::civil::Date,
) -> bool {
    how == standing::Standing::DueSoon
        && task
            .deadline
            .as_ref()
            .is_some_and(|one| one.date() == today)
}
