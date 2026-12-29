use std::time::Duration;

use tisty_core::api::mcp::local_git::waited;
use tisty_core::{Op, Paths, TaskId};

use super::at_work::{AtWork, checkout};
use super::marks::Session;
use super::said::{Client, Heard};
use crate::mcp::Working;

const AGAIN_AFTER_NANOS: i128 = 5 * 60 * 1_000_000_000;

// The agent waits for its hook: a store slower than this is tried again later, never waited for.
fn read_within() -> Duration {
    waited() * 2
}

/// Leaves on the task the session that has just written there, and its worktree: once each, and in silence.
pub fn after_writing(
    paths: &Paths,
    client: Client,
    heard: &Heard,
    session: &Session,
    task: &str,
    at: i128,
) {
    let Some(who) = AtWork::of(client, heard, session.parent().as_deref()) else {
        return;
    };
    let Some(task) = task_named(paths, session, task, at) else {
        return;
    };
    // Kept by the session at the root, so its subagents and another client's hook beside this one share it.
    let root = Session::noted(paths.cache(), who.resumable().as_str());
    let wants_session = Try::due(&root, "session", task, at);
    let wants_tree = match !who.subagent && super::at_work::in_a_worktree(heard) {
        true => Try::due(&root, "worktree", task, at),
        false => None,
    };
    if wants_session.is_none() && wants_tree.is_none() {
        return;
    }
    let place = checkout(heard);
    let working = Working {
        client: who.client.to_string(),
        session: wants_session
            .is_some()
            .then(|| who.resumable().as_str().to_string()),
        title: Session::of(paths.cache(), who.resumable().as_str()).title(),
        repo: place.as_ref().and_then(|one| one.repo.clone()),
        // A subagent may stand on a branch of its own, which is not where the session is.
        branch: place.and_then(|one| one.branch).filter(|_| !who.subagent),
        worktree: wants_tree.is_some(),
    };
    // With no branch checked out there is no worktree to name yet: a later write tries again.
    let wants_tree = wants_tree.filter(|_| working.branch.is_some());
    let Some(ops) = planned(paths, task, working) else {
        return;
    };
    if ops.is_empty() || crate::mcp::write_down(paths, who.client, ops) {
        for one in [wants_session, wants_tree].into_iter().flatten() {
            one.done();
        }
    }
}

// Whichever way the call named it, its marks go by one name.
fn task_named(paths: &Paths, session: &Session, said: &str, at: i128) -> Option<TaskId> {
    let said = said.trim().to_string();
    if let Ok(id) = said.parse() {
        return Some(id);
    }
    let missed = format!("no task read as {said}");
    if session
        .stamped(&missed)
        .is_some_and(|then| lately(then, at))
    {
        return None;
    }
    let paths = paths.clone();
    let found = in_time(move || crate::mcp::task_titled(&paths, &said));
    if found.is_none() {
        session.stamp(&missed, at);
    }
    found
}

// A twin that began just after this one read its clock is as recent as one from just before.
fn lately(then: i128, at: i128) -> bool {
    (at - then).abs() < AGAIN_AFTER_NANOS
}

fn planned(paths: &Paths, task: TaskId, working: Working) -> Option<Vec<Op>> {
    let paths = paths.clone();
    in_time(move || crate::mcp::plan(&paths, task, &working))
}

fn in_time<T: Send + 'static>(read: impl FnOnce() -> Option<T> + Send + 'static) -> Option<T> {
    let (tell, told) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tell.send(read());
    });
    told.recv_timeout(read_within()).ok().flatten()
}

/// One attempt at a time: a hook cut halfway leaves it begun, and a later write takes it up.
struct Try<'a> {
    root: &'a Session,
    begun: String,
    done: String,
}

impl<'a> Try<'a> {
    fn due(root: &'a Session, what: &str, task: TaskId, at: i128) -> Option<Self> {
        let key = super::marks::printed(&format!("{what} {task}"));
        let one = Self {
            root,
            begun: format!("noting-{key}"),
            done: format!("noted-{key}"),
        };
        if root.claimed(&one.done) {
            return None;
        }
        if root
            .claimed_when(&one.begun)
            .is_some_and(|then| !lately(then, at))
        {
            root.release(&one.begun);
        }
        root.claim_at(&one.begun, at).then_some(one)
    }

    fn done(self) {
        self.root.claim(&self.done);
    }
}

#[cfg(test)]
#[path = "noting_test.rs"]
mod tests;
