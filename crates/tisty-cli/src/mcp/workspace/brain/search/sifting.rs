use serde_json::Value;
use tisty_core::State;
use tisty_core::api::mcp::agent;
use tisty_core::api::tasks::standing;
use tisty_core::api::tasks::view::Scope;
use tisty_core::model::{ListId, Task, TaskId};

use super::by_source::searched;
use super::due::{due_as_asked, due_asked};
use crate::mcp::kept::asked::text;
use crate::mcp::kept::lists;
use crate::mcp::kept::refused::Refused;

enum Held {
    Inbox,
    In(Vec<ListId>, String),
}

impl Held {
    fn called(state: &State, said: &str) -> Result<Self, Refused> {
        if lists::is_the_inbox(state, said) {
            return Ok(Self::Inbox);
        }
        let all = lists::called(state, said).map_err(|why| {
            Refused::Tool(format!(
                "{why} `list` «{}» brings the tasks in no list.",
                lists::inbox_named(state)
            ))
        })?;
        Ok(Self::In(
            all.iter().map(|one| one.id).collect(),
            all[0].name.clone(),
        ))
    }

    fn named(&self) -> &str {
        match self {
            Self::Inbox => "the inbox",
            Self::In(_, name) => name,
        }
    }

    fn holds(&self, task: &Task) -> bool {
        match self {
            Self::Inbox => task.list.is_none(),
            Self::In(all, _) => task.list.is_some_and(|at| all.contains(&at)),
        }
    }
}

pub(super) struct Sifted {
    pub(super) due: Option<(standing::Standing, jiff::civil::Date)>,
    for_person: Option<bool>,
    pub(super) tag: Option<String>,
    list: Option<Held>,
    by_agent: Option<bool>,
    pub(super) said_done: Option<bool>,
    part_of: Option<TaskId>,
    from_source: Option<String>,
    from: Option<jiff::civil::Date>,
    to: Option<jiff::civil::Date>,
}

impl Sifted {
    pub(super) fn asked(args: &Value, state: &State) -> Result<Self, Refused> {
        let on = |key: &str, label: &str| -> Result<Option<jiff::civil::Date>, Refused> {
            let Some(said) = text(args, key) else {
                return Ok(None);
            };
            said.parse::<jiff::civil::Date>().map(Some).map_err(|_| {
                Refused::Tool(format!(
                    "`{label}` has to be a plain date like 2026-08-31, not {said:?}."
                ))
            })
        };
        Ok(Self {
            due: due_asked(args)?,
            for_person: match text(args, "for").as_deref() {
                None => None,
                Some("person") => Some(true),
                Some("agent") => Some(false),
                Some(other) => {
                    return Err(Refused::Tool(format!(
                        "`for` is \"agent\" or \"person\", not {other:?}."
                    )));
                }
            },
            tag: text(args, "tag").map(|one| one.trim_start_matches('#').to_lowercase()),
            list: match text(args, "list") {
                None => None,
                Some(said) => Some(Held::called(state, &said)?),
            },
            by_agent: args.get("by_agent").and_then(Value::as_bool),
            said_done: args.get("said_done").and_then(Value::as_bool),
            part_of: match text(args, "part_of") {
                None => None,
                Some(said) => Some(said.parse::<TaskId>().map_err(|_| {
                    Refused::Tool(format!(
                        "`part_of` takes a task id, and {said:?} is not one."
                    ))
                })?),
            },
            from_source: text(args, "from_source").map(|one| searched(&one)),
            from: on("from", "date_from")?,
            to: on("to", "date_to")?,
        })
    }

    pub(super) fn none(&self) -> bool {
        self.due.is_none()
            && self.for_person.is_none()
            && self.tag.is_none()
            && self.list.is_none()
            && self.by_agent.is_none()
            && self.said_done.is_none()
            && self.part_of.is_none()
            && self.from_source.is_none()
            && self.from.is_none()
            && self.to.is_none()
    }

    pub(super) fn only_tag(&self) -> bool {
        self.tag.is_some()
            && self.list.is_none()
            && self.by_agent.is_none()
            && self.said_done.is_none()
            && self.part_of.is_none()
            && self.from_source.is_none()
            && self.from.is_none()
            && self.to.is_none()
    }

    pub(super) fn said(&self) -> String {
        let mut all = Vec::new();
        if let Some((how, _)) = self.due {
            all.push(match how {
                standing::Standing::Today => "due today".to_string(),
                standing::Standing::DueSoon => "due soon".to_string(),
                _ => "past their day".to_string(),
            });
        }
        match self.for_person {
            Some(true) => all.push("the person's".into()),
            Some(false) => all.push("an agent's".into()),
            None => {}
        }
        if let Some(one) = &self.tag {
            all.push(format!("#{one}"));
        }
        if let Some(one) = &self.list {
            all.push(format!("in {}", one.named()));
        }
        match self.by_agent {
            Some(true) => all.push("created by an agent".into()),
            Some(false) => all.push("written by the person".into()),
            None => {}
        }
        match self.said_done {
            Some(true) => all.push("already said done".into()),
            Some(false) => all.push("not said done yet".into()),
            None => {}
        }
        if let Some(one) = &self.part_of {
            all.push(format!("parts of {one}"));
        }
        if let Some(one) = &self.from_source {
            all.push(format!("out of {one}"));
        }
        if let (Some(from), Some(to)) = (self.from, self.to) {
            all.push(format!("{from} to {to}"));
        } else if let Some(from) = self.from {
            all.push(format!("from {from}"));
        } else if let Some(to) = self.to {
            all.push(format!("up to {to}"));
        }
        all.join(", ")
    }

    pub(super) fn keeps(&self, task: &Task, state: &State) -> bool {
        // What an agent said done is still past its day for the person until they confirm it, so `due` keeps it, marked.
        let said = task.resolved.is_some() && task.is_open();
        self.said_done.is_none_or(|want| said == want) && self.keeps_but_for_the_word(task, state)
    }

    fn keeps_but_for_the_word(&self, task: &Task, state: &State) -> bool {
        if let Some((want, today)) = self.due
            && !due_as_asked(task, want, today)
        {
            return false;
        }
        if self.for_person.is_some_and(|want| task.for_person != want) {
            return false;
        }
        if let Some(want) = &self.tag
            && !task
                .tags
                .iter()
                .any(|one| one.as_str().to_lowercase() == *want)
        {
            return false;
        }
        if self.list.as_ref().is_some_and(|want| !want.holds(task)) {
            return false;
        }
        if let Some(want) = self.by_agent {
            let by = task
                .created_by
                .as_ref()
                .is_some_and(|who| state.assistants.contains(who));
            let through_a_plugin = task
                .created_via
                .as_deref()
                .is_some_and(agent::from_a_plugin);
            if by != want || (!want && through_a_plugin) {
                return false;
            }
        }
        if let Some(want) = self.part_of
            && task.part_of != Some(want)
        {
            return false;
        }
        if let Some(want) = &self.from_source {
            let came = task.source.as_deref().map(searched);
            if !came.is_some_and(|one| one.starts_with(want.as_str())) {
                return false;
            }
        }
        if self.from.is_some() || self.to.is_some() {
            let days: Vec<jiff::civil::Date> = [task.date.as_ref(), task.deadline.as_ref()]
                .into_iter()
                .flatten()
                .map(|one| one.date())
                .collect();
            if days.is_empty() {
                return false;
            }
            let within = days.iter().any(|one| {
                self.from.is_none_or(|first| *one >= first)
                    && self.to.is_none_or(|last| *one <= last)
            });
            if !within {
                return false;
            }
        }
        true
    }
}

pub(super) fn sifted_but_said(state: &State, sifted: &Sifted, scope: Scope) -> usize {
    state
        .tasks
        .values()
        .filter(|one| one.is_open() && scope.keeps(one) && !one.folded())
        .filter(|one| one.resolved.is_some() && sifted.keeps_but_for_the_word(one, state))
        .count()
}
