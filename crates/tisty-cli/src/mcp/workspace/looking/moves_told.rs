use crate::mcp::kept::shown::when;
use crate::mcp::workspace::resuming::{Heard, MOVED_PAGE, MOVED_SHOWN, Moved, Window};

// A clock ahead stamps the future: a cursor past now would skip what is written meanwhile.
pub(super) fn cursor_head(log: &[tisty_core::Event]) -> Option<jiff::Timestamp> {
    let now = jiff::Timestamp::now();
    log.iter().map(|one| one.timestamp.min(now)).max()
}

pub(super) fn moved_by(moved: &Moved, asked: bool) -> String {
    match (asked, moved.by.is_empty()) {
        (true, _) => ", yours included".to_string(),
        (false, true) => String::new(),
        (false, false) => format!(
            ", by {}",
            moved.by.iter().cloned().collect::<Vec<_>>().join(" and ")
        ),
    }
}

// A page an earlier look cut short left items before that look, still unread.
pub(super) fn moved_from(
    asked: Option<Window>,
    last: Option<jiff::Timestamp>,
    heard: &Heard,
) -> String {
    let from = moved_since_when(asked, last);
    match asked.is_none() && !heard.is_empty() {
        true => format!("{from}, plus what an earlier page left unread"),
        false => from,
    }
}

// When what is listed moved: the day asked, the window a cursor holds, or since the last visit.
fn moved_since_when(asked: Option<Window>, last: Option<jiff::Timestamp>) -> String {
    match (asked, last) {
        (Some(Window { day: Some(day), .. }), _) => format!("on {day}"),
        (
            Some(Window {
                skip: 1..,
                from,
                to,
                ..
            }),
            _,
        ) => format!(
            "between {} and {}",
            when(
                from.checked_add(jiff::SignedDuration::from_nanos(1))
                    .unwrap_or(from)
            ),
            to.map_or_else(|| "now".to_string(), when)
        ),
        (Some(_), _) => "since then".to_string(),
        (None, Some(at)) => format!("since you were last here, {}", when(at)),
        (None, None) => "since you were last here".to_string(),
    }
}

// A page cut hands where the next starts; the last page hands the window's end, so what moved
// after it comes with the next `since`.
pub(super) fn window_cursor(
    window: Window,
    head: jiff::Timestamp,
    cut: Option<usize>,
) -> Option<String> {
    match (cut, window.to) {
        (Some(shown), _) => Some(window.next(head, shown)),
        (None, Some(to)) => Some(to.min(head).to_string()),
        (None, None) => None,
    }
}

pub(super) fn moved_head(moved: &Moved, asked: bool, from: &str, by: &str) -> String {
    let shown = moved.page;
    let cut = moved.cut();
    format!(
        "{} task(s) and {} document(s) moved {from}{by}.{}",
        moved.tasks_all,
        moved.docs_all,
        match (cut, asked) {
            _ if shown == 0 => String::new(),
            (false, false) => " One line each, in the order they first moved:".to_string(),
            (true, false) => format!(
                " The first that moved, at most {MOVED_SHOWN} of each kind; the next \
                 `workspace_resume` without `since` brings the rest:"
            ),
            (_, true) => format!(
                " {} to {} of {}, in the order they first moved{}:",
                moved.skipped + 1,
                moved.skipped + shown,
                moved.tasks_all + moved.docs_all,
                match cut {
                    true => format!(
                        "; {} more, {MOVED_PAGE} at a time, with the `cursor` below",
                        moved.after
                    ),
                    false => String::new(),
                }
            ),
        }
    )
}
