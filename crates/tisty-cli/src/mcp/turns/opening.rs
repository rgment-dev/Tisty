#[cfg(tisty_flag = "relay")]
use tisty_core::api::tasks::relay::agents_events_newest_first;
use tisty_core::api::tasks::relay::{Computer, Here, Left, open_tasks_left};
use tisty_core::{DeviceId, Paths, State, TaskId};

use crate::mcp::kept::admitting::seen_by;
use crate::mcp::kept::naming_tasks::named_task;
use crate::mcp::kept::own_task::ONE_OWNER;
use crate::mcp::kept::shown::when;
use crate::mcp::kept::telling::speaking_as;
use crate::mcp::workspace::brain::project::progress;
use crate::mcp::workspace::pressing::{pressed, pressing, tallied};
use crate::mcp::workspace::resuming::{
    Asked, Since, left_off, moved_since, own_events_newest_first,
};
use tisty_core::api::mcp::agent;
use tisty_core::api::tasks::references::RefKind;
use tisty_core::api::tasks::task_state::last_moved;

#[cfg(tisty_flag = "relay")]
pub(in crate::mcp) mod relayed;

pub(crate) const SAID_AT_MOST: usize = 2_000;
const OPEN_TASKS_SHOWN: usize = 3;
#[cfg(tisty_flag = "relay")]
const NOT_SEEN_HERE: &str = "Not visible here: commits another computer has not pushed, and \
                             what it wrote in Tisty since its last sync.";

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct Ours {
    pub session: String,
    pub here: Vec<String>,
    pub project: Vec<String>,
    pub edited_here: Option<jiff::Timestamp>,
    #[cfg(tisty_flag = "relay")]
    pub git: Option<String>,
    #[cfg(tisty_flag = "relay")]
    pub relayed: Option<crate::hook::relay::Relayed>,
}

struct Lines<'a> {
    paths: &'a Paths,
    state: &'a State,
    here: Here<'a>,
    found: &'a [Left],
}

// A door the person has not opened says nothing, as the MCP lets nothing through it.
pub(crate) fn opening(paths: &Paths, client: &str, ours: &Ours) -> Option<String> {
    speaking_as(client);
    let agent = registered(paths)?;
    let (state, agent) = seen_by(paths, agent).ok().flatten()?;
    let machine = configured(paths, "device_id");
    let here_now = Here {
        agent: Some(&agent),
        machine: machine.as_ref(),
    };
    let today = jiff::ZonedDateTime::now().date();
    let mut lines = vec![
        "Tisty holds the person's tasks and documents; you reach them through its MCP tools."
            .to_string(),
    ];
    #[cfg(tisty_flag = "relay")]
    {
        lines.extend(ours.git.clone());
        if let Some(relayed) = &ours.relayed {
            lines.extend(relayed::said(&state, relayed));
        }
    }

    let here = still_open(&state, &ours.here, &[]);
    let project = still_open(&state, &ours.project, &here);
    let shown = [here.as_slice(), project.as_slice()].concat();
    let wanted = OPEN_TASKS_SHOWN + shown.len();
    #[cfg(tisty_flag = "relay")]
    let found = open_tasks_left(
        &state,
        agents_events_newest_first(paths, &state.assistants).iter(),
        wanted,
    );
    #[cfg(not(tisty_flag = "relay"))]
    let found = open_tasks_left(&state, own_events_newest_first(paths, &agent), wanted);
    let told = Lines {
        paths,
        state: &state,
        here: here_now,
        found: &found,
    };
    if !here.is_empty() {
        lines.push("The task last written from this session or this folder:".to_string());
        lines.extend(here.iter().filter_map(|id| {
            Some(told.task(id, ours.edited_here)? + &told.last_session(id, &ours.session))
        }));
    }
    if !project.is_empty() {
        lines.push("Also open in this project, from another folder:".to_string());
        lines.extend(
            project.iter().filter_map(|id| {
                Some(told.task(id, None)? + &told.last_session(id, &ours.session))
            }),
        );
    }
    let left: Vec<&Left> = found
        .iter()
        .filter(|one| !shown.contains(&one.task))
        .take(OPEN_TASKS_SHOWN)
        .collect();
    if !left.is_empty() {
        #[cfg(tisty_flag = "relay")]
        let heading = match shown.is_empty() {
            true => "Open tasks last written by any agent on any computer, newest first:",
            false => "Other open tasks, last written by any agent on any computer, newest first:",
        };
        #[cfg(not(tisty_flag = "relay"))]
        let heading = match shown.is_empty() {
            true => "Your last open tasks here, newest first:",
            false => "Your other open tasks here, newest first:",
        };
        lines.push(heading.to_string());
        lines.extend(left.iter().filter_map(|one| told.task(&one.task, None)));
    }
    #[cfg(tisty_flag = "relay")]
    if here_now.another_computer(&state) {
        lines.push(NOT_SEEN_HERE.to_string());
    }
    let tally = tallied(&pressing(&state, today));
    let pressed = pressed(&tally);
    let pressed = (!pressed.is_empty()).then(|| {
        format!(
            "pressing for the person:{}",
            pressed.trim_end_matches(')').replacen(" (", " ", 1)
        )
    });
    lines.extend(moved_and_pressing(
        moved(paths, &state, &agent, today),
        pressed,
    ));
    lines.push(format!(
        "Before working on one of these tasks, call `workspace_read`; as you finish steps of one \
         you lead, call `task_edit_steps` (`action: \"tick\"`), and `task_resolve` (`outcome: \"done\"`) with \
         the proof when the whole task is done. {} `workspace_resume` gives the whole picture.",
        ONE_OWNER
    ));
    Some(capped(lines))
}

fn still_open(state: &State, said: &[String], shown: &[TaskId]) -> Vec<TaskId> {
    let mut found: Vec<TaskId> = Vec::new();
    for id in said
        .iter()
        .filter_map(|one| one.trim().parse::<TaskId>().ok())
    {
        let open = state
            .tasks
            .get(&id)
            .is_some_and(|task| task.is_open() && !task.folded() && task.resolved.is_none());
        if open && !shown.contains(&id) && !found.contains(&id) {
            found.push(id);
        }
    }
    found
}

impl Lines<'_> {
    fn task(&self, id: &TaskId, edited: Option<jiff::Timestamp>) -> Option<String> {
        let task = self.state.tasks.get(id)?;
        let written = self
            .found
            .iter()
            .find(|one| one.task == *id)
            .map(|one| self.written(one))
            .unwrap_or_default();
        let since = task.stated_at.unwrap_or_else(|| last_moved(task));
        let edits = edited.filter(|at| *at > since).map(when);
        Some(format!(
            "- {}{written}: {}",
            named_task(self.state, task),
            progress(self.paths, self.state, task).told_beside(edits.as_deref())
        ))
    }

    /// The session last to begin on the task, unless it is the one that starts now.
    fn last_session(&self, id: &TaskId, starting: &str) -> String {
        let last = self.state.tasks.get(id).and_then(|task| {
            task.referred
                .iter()
                .filter(|one| one.kind() == RefKind::Session)
                .max_by_key(|one| one.at)
        });
        let Some((one, session)) = last.and_then(|one| Some((one, one.session_id()?))) else {
            return String::new();
        };
        if session.as_str() == starting {
            return String::new();
        }
        let agent = one.agent.as_deref().unwrap_or_default();
        let on = match &one.computer {
            Some(machine) => format!(" on {}", self.machine(machine)),
            None => String::new(),
        };
        format!(
            " Its last session: {} `{}`{on}, {}.",
            agent::client_named(agent),
            session.as_str(),
            when(one.at)
        )
    }

    fn machine(&self, id: &DeviceId) -> String {
        if self.here.machine == Some(id) {
            return "this computer".to_string();
        }
        match self.state.named.get(id) {
            Some(named) => named.name.clone(),
            None => "another computer".to_string(),
        }
    }

    fn written(&self, left: &Left) -> String {
        let by = left
            .via
            .as_deref()
            .map(|via| format!(" by {}", agent::client_named(via)))
            .unwrap_or_default();
        format!(
            ", last written {}{by} on {}",
            when(left.at),
            self.computer(&left.by)
        )
    }

    fn computer(&self, by: &DeviceId) -> String {
        match self.here.computer(self.state, by) {
            Computer::Here => "this computer".to_string(),
            Computer::Named(name) => name,
            Computer::Unknown => "another computer".to_string(),
        }
    }
}

fn moved_and_pressing(moved: Option<String>, pressed: Option<String>) -> Option<String> {
    match (moved, pressed) {
        (Some(moved), Some(pressed)) => Some(format!("{moved}; {pressed}.")),
        (Some(moved), None) => Some(format!("{moved}.")),
        (None, Some(pressed)) => Some(format!("{}{}.", pressed[..1].to_uppercase(), &pressed[1..])),
        (None, None) => None,
    }
}

fn registered(paths: &Paths) -> Option<DeviceId> {
    configured(paths, "agent_id")
}

fn configured(paths: &Paths, key: &str) -> Option<DeviceId> {
    let text = std::fs::read_to_string(paths.config_file()).ok()?;
    let table = toml::from_str::<toml::Table>(&text).ok()?;
    let id = table.get(key)?.as_str()?.trim();
    (!id.is_empty()).then(|| DeviceId(id.to_string()))
}

fn moved(
    paths: &Paths,
    state: &State,
    agent: &DeviceId,
    today: jiff::civil::Date,
) -> Option<String> {
    let left = left_off(paths, state, own_events_newest_first(paths, agent), 1);
    let since = left
        .seen
        .clone()
        .map(Since::Seen)
        .or(left.at.map(Since::At));
    let since = since?;
    let log = tisty_core::store::read_all(paths.store()).ok()?;
    let moved = moved_since(
        state,
        &log,
        Asked {
            since: &since,
            mine_too: false,
            seen: left.seen.clone().unwrap_or_default(),
            heard: left.heard.clone(),
        },
        agent,
        today,
    );
    if moved.tasks_all + moved.docs_all == 0 {
        return None;
    }
    let from = left
        .looked_at
        .or_else(|| since.latest())
        .map(|at| format!(", {}", when(at)))
        .unwrap_or_default();
    let by = match moved.by.is_empty() {
        true => String::new(),
        false => format!(
            ", by {}",
            moved.by.iter().cloned().collect::<Vec<_>>().join(" and ")
        ),
    };
    Some(format!(
        "Since you were last here{from}, {} task(s) and {} document(s) moved{by}",
        moved.tasks_all, moved.docs_all
    ))
}

fn capped(mut lines: Vec<String>) -> String {
    let size = |all: &[String]| all.iter().map(|one| one.chars().count() + 1).sum::<usize>();
    while size(&lines) > SAID_AT_MOST {
        match lines.iter().rposition(|one| one.starts_with("- ")) {
            Some(at) => {
                lines.remove(at);
                let above = at.checked_sub(1);
                let orphan = above
                    .and_then(|above| lines.get(above))
                    .is_some_and(|one| !one.starts_with("- ") && one.ends_with(':'))
                    && !lines.get(at).is_some_and(|one| one.starts_with("- "));
                if let (true, Some(above)) = (orphan, above) {
                    lines.remove(above);
                }
            }
            None => break,
        }
    }
    #[cfg(tisty_flag = "relay")]
    if size(&lines) > SAID_AT_MOST {
        lines.retain(|one| one != NOT_SEEN_HERE);
    }
    let mut said = lines.join("\n");
    if said.chars().count() > SAID_AT_MOST {
        said = said.chars().take(SAID_AT_MOST - 1).collect::<String>() + "…";
    }
    said
}

#[cfg(test)]
#[path = "opening_test.rs"]
mod tests;
