use tisty_core::Paths;
use tisty_core::api::tasks::seats;
use tisty_core::model::TaskId;

use super::super::kept::who_leads::{held_by, leading, ours, writer};
use crate::mcp::kept::refused::Refused;
use crate::mcp::kept::who_leads::{may_state, stated};
use crate::mcp::kept::{asked, naming_tasks, store_opened, within_reach};

pub(in crate::mcp) fn lead_said(paths: &Paths, task: TaskId) -> Option<String> {
    let lead = seats::lead_of(paths.cache(), &task.to_string())?;
    if writer().is_some_and(|me| ours(&lead, me)) {
        return Some("this session".into());
    }
    leading(paths, &lead).then(|| held_by(&lead, true))
}

pub(in crate::mcp) const LED_ELSEWHERE: &str = "Leave notes with `step`; if the person moved the work to \
                                         you, `task_update` (`lead: true`) takes it.";

/// Saying a task done or not done is the lead's, as its state is; a task not found is told later.
pub(in crate::mcp) fn may_resolve(paths: &Paths, args: &serde_json::Value) -> Result<(), Refused> {
    let Some(said) = asked::text(args, "task") else {
        return Ok(());
    };
    let (state, _) = store_opened::opened(paths)?;
    match within_reach::reaching(&state, &said) {
        Ok((id, task)) => may_state(paths, id, &task.title),
        Err(_) => Ok(()),
    }
}

pub(in crate::mcp) fn handed(paths: &Paths, task: TaskId, lead: bool) -> Result<String, Refused> {
    let Some(me) = writer() else {
        return Err(Refused::Tool(
            "this connection has no session of its own on this computer, so there is no lead to \
             take or let go; nothing changed."
                .into(),
        ));
    };
    let before = seats::lead_of(paths.cache(), &task.to_string());
    let held = before.as_ref().is_some_and(|one| one.seat == me);
    let from = before
        .filter(|one| !ours(one, me) && leading(paths, one))
        .map(|one| held_by(&one, true));
    let changed = match lead {
        true if held => false,
        true => {
            stated(paths, task);
            true
        }
        false => seats::let_go(paths.cache(), &task.to_string(), me),
    };
    if changed {
        let (_, mut store) = store_opened::opened(paths)?;
        let noted = super::tending::lead_noted(task, lead, from.is_some() && lead);
        naming_tasks::landing(&mut store, task, vec![noted])?;
    }
    Ok(match (lead, changed) {
        (true, true) => match from {
            Some(from) => format!("this session leads it now, taken from {from}"),
            None => "this session leads it now".into(),
        },
        (true, false) => "this session already led it".into(),
        (false, true) => "this session let go of it".into(),
        (false, false) => match from {
            Some(from) => format!("this session was not leading it; {from} does"),
            None => "this session was not leading it, and no session leads it now".into(),
        },
    })
}
