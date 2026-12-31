use tisty_core::api::mcp::agent;
use tisty_core::api::sharing::secrets_out::all_cut;
use tisty_core::api::tasks::references::{Asked, Placed, RefKind, Refused, put};
use tisty_core::{DeviceId, Op, Paths, Pen, State, Store, TaskId};

use crate::mcp::kept::admitting::seen_by;
use crate::mcp::kept::hitching;
use crate::mcp::kept::titled_task::open_task_titled;

const TITLE_AT_MOST: usize = 120;

/// The session a hook heard writing on a task, and where it works.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Working {
    pub client: String,
    pub session: Option<String>,
    pub title: Option<String>,
    pub repo: Option<String>,
    pub branch: Option<String>,
    pub worktree: bool,
}

/// The server takes a task's title as its id when one open task carries it; the hook reads it the same.
pub(crate) fn task_titled(paths: &Paths, said: &str) -> Option<TaskId> {
    let config = tisty_core::Config::load(&paths.config_file()).ok()??;
    let (state, _) = seen_by(paths, config.agent_id?).ok().flatten()?;
    open_task_titled(&state, said)
}

/// What to write on `task` so it keeps them, or nothing when it already does or may not. Only reads.
pub(crate) fn plan(paths: &Paths, task: TaskId, working: &Working) -> Option<Vec<Op>> {
    let config = tisty_core::Config::load(&paths.config_file()).ok()??;
    let (state, agent) = seen_by(paths, config.agent_id?).ok().flatten()?;
    let mut ops = Vec::new();
    if let Some(session) = &working.session {
        let bare = Asked {
            kind: Some(RefKind::Session),
            agent: Some(working.client.clone()),
            session: Some(session.clone()),
            computer: Some(config.device_id.clone()),
            ..Asked::default()
        };
        let whole = Asked {
            title: working.title.as_deref().and_then(titled),
            repo: working.repo.clone(),
            branch: working.branch.clone(),
            ..bare.clone()
        };
        let unbranched = Asked {
            branch: None,
            ..whole.clone()
        };
        // What it says besides never costs the session itself.
        ops.extend(
            [whole, unbranched, bare]
                .into_iter()
                .find_map(|asked| placed(&state, task, asked, &agent).ok())
                .unwrap_or_default(),
        );
    }
    if working.worktree && working.branch.is_some() {
        let tree = Asked {
            kind: Some(RefKind::Worktree),
            repo: working.repo.clone(),
            branch: working.branch.clone(),
            computer: Some(config.device_id),
            ..Asked::default()
        };
        ops.extend(placed(&state, task, tree, &agent).unwrap_or_default());
    }
    Some(ops)
}

pub(crate) fn write_down(paths: &Paths, client: &str, ops: Vec<Op>) -> bool {
    let Some(agent) = hitching::whole_here(paths)
        .ok()
        .and_then(|config| config.agent_id)
    else {
        return false;
    };
    let key = tisty_core::signing::mine(paths, &agent);
    Store::open(paths.store(), agent)
        .and_then(|store| {
            store
                .signing_with(key)
                .speaking_through(agent::client_said(client))
                .write_batch(ops)
        })
        .is_ok()
}

fn placed(state: &State, task: TaskId, asked: Asked, by: &DeviceId) -> Result<Vec<Op>, Refused> {
    let kind = asked.kind.map(|one| one.name().to_string());
    let Placed::Put { mut ops, .. } = put(state, task, asked, by)? else {
        return Ok(Vec::new());
    };
    // One only completed says its kind too, or what adds to it would read as the task moving.
    for op in &mut ops {
        if let Op::TaskRef { d, .. } = op {
            d.kind = d.kind.take().or_else(|| kind.clone());
        }
    }
    Ok(ops)
}

fn titled(said: &str) -> Option<String> {
    let said: String = all_cut(said).text.chars().take(TITLE_AT_MOST).collect();
    let said = said.trim();
    (!said.is_empty()).then(|| said.to_string())
}

#[cfg(test)]
#[path = "noted_session_test.rs"]
mod tests;
