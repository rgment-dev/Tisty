use serde_json::{Value, json};
use tisty_core::Pen;
use tisty_core::event::{LogAdd, Op, Resolve};
use tisty_core::{Paths, State};
use ulid::Ulid;

use super::git_label::{self, AS_OF, Looked, Read, Unread};
use super::unpublished::{
    branch_named, discarded, left_open, named_git, named_record, named_records, named_unpublished,
    not_yet, titled, unrecorded,
};
use crate::mcp::kept::asked::text;
use crate::mcp::kept::doc_names;
use crate::mcp::kept::ended::history;
use crate::mcp::kept::hitching::hitch;
use crate::mcp::kept::layer_refs::Refs;
use crate::mcp::kept::refused::{Refused, moved};
use crate::mcp::kept::shown::when;
use crate::mcp::kept::store_opened::opened;
use crate::mcp::kept::telling::told;
use crate::mcp::kept::within_reach::still_in_sight;
use crate::mcp::tasks::chores::seen_task;
use crate::mcp::tasks::left_undone::unticked;
use crate::mcp::tasks::{chores, owning};
use tisty_core::api::mcp::agent;
use tisty_core::api::tasks::mother::{self, Unpublished};
use tisty_core::api::tasks::record_link;
use tisty_core::model::{Record, RecordKind, Task};

const WHY_AT_MOST: usize = 500;

pub(in crate::mcp) fn say_done(paths: &Paths, args: &Value) -> Result<Value, Refused> {
    spoken_for(paths, args, false)
}

pub(in crate::mcp) fn say_not_doing(paths: &Paths, args: &Value) -> Result<Value, Refused> {
    spoken_for(paths, args, true)
}

fn spoken_for(paths: &Paths, args: &Value, drop: bool) -> Result<Value, Refused> {
    let saying = if drop {
        "saying a task will not be done"
    } else {
        "saying a task is done"
    };
    let Some(said) = text(args, "task") else {
        return Err(Refused::Tool(format!("{saying} needs the `task` id.")));
    };
    let Some(body) = text(args, "body") else {
        return Err(Refused::Tool(format!(
            "{saying} needs a `body`: {} Without it the person has only your word and nothing \
             to check it against.",
            if drop {
                "why it should not be done, and what you found that says so."
            } else {
                "what you did and how you know it holds."
            }
        )));
    };
    let (branch, pr) = match drop {
        true => (None, None),
        false => (landed(args, "branch")?, landed(args, "pr")?),
    };
    let (state, mut store) = opened(paths)?;
    let (id, task) = seen_task(&state, &said)?;
    let me = store.device().clone();
    if !task.is_open() {
        return Err(history(task));
    }
    if let Some(already) = &task.resolved {
        let who = match owning::own_word(already, &me) {
            true => "you".to_string(),
            false => already
                .via
                .as_deref()
                .map(agent::client_named)
                .unwrap_or_else(|| "an assistant".to_string()),
        };
        return Err(Refused::Tool(format!(
            "{who} already said {:?} {} on {}, and the person has not looked yet. Saying \
             it again would only stack another entry on the journal: {}.",
            task.title,
            if already.drop {
                "would not be done"
            } else {
                "was done"
            },
            when(already.at),
            chores::SAID_DONE_WAY_OUT
        )));
    }
    let open_parts = open_parts(&state, id);
    if !drop && open_parts > 0 {
        return Err(Refused::Tool(format!(
            "{:?} still has {open_parts} part(s) open, and a whole is done only when its parts \
             are. Say each of yours done as you finish it. What only the person can do goes to \
             them with `task_edit_steps` (`action: \"remove\"`, `to_person: true`), and their part \
             never holds the whole; then `task_resolve` (`outcome: \"done\"`). Whether to let the \
             rest go is the person's call: say what is left with `task_note`.",
            task.title
        )));
    }
    if drop && (task.repeat.is_some() || task.after.is_some()) {
        return Err(Refused::Tool(format!(
            "{:?} is a turn of something that repeats, and dropping it would end the repeat. \
             Whether it goes on is the person's call: say why with `task_note`.",
            task.title
        )));
    }
    if !drop && let Some(refusal) = unticked(task, state.agents_own(task)) {
        return Err(refusal);
    }
    if !drop && let Some(refusal) = against_done(task) {
        return Err(refusal);
    }
    let why = text(args, "why").filter(|_| !drop);
    if why
        .as_deref()
        .is_some_and(|one| one.chars().count() > WHY_AT_MOST)
    {
        return Err(Refused::Tool(format!(
            "`why` is at most {WHY_AT_MOST} characters: one or two sentences on why what git \
             shows open is not this task's. Nothing was said."
        )));
    }
    let mut reader = git_label::Reader::new(paths);
    let looked: Vec<(&Record, Looked)> = match drop {
        true => Vec::new(),
        false => task
            .records
            .iter()
            .filter_map(|one| Some((one, reader.record(one)?)))
            .collect(),
    };
    let mut git: Vec<(&Record, Read)> = Vec::new();
    let mut unread: Vec<(&Record, Unread)> = Vec::new();
    for (one, looked) in looked {
        match looked {
            Looked::Read(read) => git.push((one, read)),
            Looked::Unread(why) => unread.push((one, why)),
        }
    }
    let left_here: Vec<&(&Record, Read)> = git
        .iter()
        .filter(|(_, read)| git_label::left_here(read))
        .collect();
    let why = why.filter(|_| git_label::warned_before(id));
    if !left_here.is_empty() && why.is_none() {
        git_label::warned(id);
        return Err(not_yet(task, &left_here));
    }
    let body = match (&why, left_here.is_empty()) {
        (Some(why), false) => format!(
            "{body}\n\nLeft as {AS_OF} shows it ({}): {why}",
            named_git(task, &left_here)
        ),
        _ => body,
    };

    let attended = state.agents_own(task);
    let zone = jiff::tz::TimeZone::system();
    let entry = Ulid::generate();
    // Judged again under the lock: the mark must not land beside a step the person just
    // unticked, nor on top of one another agent just left.
    let written = store
        .write_unless(
            vec![
                Op::TaskLog {
                    id,
                    d: LogAdd::new(entry, body).in_zone(zone.iana_name().map(str::to_string)),
                },
                Op::TaskResolve {
                    id,
                    d: Resolve::new(entry)
                        .said_by(jiff::Timestamp::now(), me.clone())
                        .dropping(drop)
                        .as_word(!attended)
                        .landing(branch.clone(), pr.clone()),
                },
            ],
            |events| {
                let held = State::replay(events);
                held.tasks.get(&id).is_none_or(|now| {
                    !still_in_sight(now)
                        || held.agents_own(now) != attended
                        || now.resolved.is_some()
                        || (!drop && now.steps.iter().any(|step| step.open()))
                        || (!drop && now.records.iter().any(mother::against_done))
                })
            },
        )
        .map_err(hitch)?;
    if written.is_none() {
        let failed_since = match drop {
            true => None,
            false => opened(paths)
                .ok()
                .and_then(|(now, _)| now.tasks.get(&id).and_then(against_done)),
        };
        return Err(failed_since.unwrap_or_else(|| moved(task)));
    }

    let mut kept = json!({
        "id": id.to_string(),
        "title": task.title,
        "link_for_the_person": doc_names::linked_task(&task.title, &id.to_string()),
        "open": true,
    });
    if let Some(branch) = &branch {
        kept["branch"] = json!(branch);
    }
    if let Some(pr) = &pr {
        kept["pr"] = json!(pr);
    }
    let on = match (&branch, &pr) {
        (_, Some(pr)) => format!(", on {pr}"),
        (Some(branch), None) => format!(", on the branch {branch}"),
        (None, None) => String::new(),
    };
    let left = Unpublished::of(task);
    let said = match drop {
        true => format!(
            "Said it will not be done: {:?}{on}. It stays open until the person decides.",
            task.title
        ),
        false if left.any() => {
            kept["left_open"] = left_open(left);
            format!(
                "Said done, not published: {}. {:?}{on} stays open until the person decides; \
                 do not wait for merging: record each `merged` or `solved` when it lands.{}",
                named_unpublished(task, &git),
                task.title,
                unrecorded(&state, task, pr.as_deref(), branch.as_deref())
            )
        }
        false => format!(
            "Said done: {:?}{on}. It stays open until the person decides.{}",
            task.title,
            unrecorded(&state, task, pr.as_deref(), branch.as_deref())
        ),
    };
    let mut said = said;
    if !git.is_empty() {
        let refs = Refs::of(task);
        kept["git"] = git
            .iter()
            .map(|(one, read)| {
                let mut line = git_label::kept(read);
                line["ref"] = json!(refs.of_id(one.id));
                line
            })
            .collect();
        said.push_str(&format!(" Git labels read {AS_OF}."));
    }
    if !unread.is_empty() {
        let refs = Refs::of(task);
        kept["git_unread"] = unread
            .iter()
            .map(|(one, why)| {
                let mut line = why.kept();
                line["ref"] = json!(refs.of_id(one.id));
                line
            })
            .collect();
        said.push_str(&git_label::unread_said(
            unread
                .iter()
                .map(|(one, why)| (named_record(one, &refs.of_id(one.id)), why))
                .collect(),
        ));
    }
    if why.is_some() && !left_here.is_empty() {
        said.push_str(" Your `why` is on the proof, where the person reads it.");
    }
    if !drop {
        said.push_str(&discarded(task, &mut kept));
    }
    Ok(told(said, kept))
}

fn against_done(task: &Task) -> Option<Refused> {
    let against: Vec<&Record> = task
        .records
        .iter()
        .filter(|one| mother::against_done(one))
        .collect();
    if against.is_empty() {
        return None;
    }
    let named = named_records(task, against, |one, at| match one.kind {
        RecordKind::Pr => format!("the failed {} ({at})", branch_named(one)),
        _ => format!("the pending item {} ({at})", titled(one)),
    });
    Some(Refused::Tool(format!(
        "{:?} still has {named} open, and each says its work is not done yet. A failed PR: \
         once it passes, `task_note` with `record` (its `ref`, `stage: \"fixed\"`), or \
         `\"discarded\"` if it was given up. A pending item: `stage: \"solved\"` once it is \
         settled, or `\"discarded\"`. Then `task_resolve` again. Nothing was said.",
        task.title
    )))
}

/// The agent's parts still open and unmarked, which keep a whole from being said done.
pub(in crate::mcp) fn open_parts(state: &State, id: tisty_core::model::TaskId) -> usize {
    state
        .parts_of(id)
        .filter(|part| {
            part.is_open() && !part.folded() && part.resolved.is_none() && !part.for_person
        })
        .count()
}

const LANDED_AT_MOST: usize = 200;

fn landed(args: &Value, key: &str) -> Result<Option<String>, Refused> {
    let Some(said) = text(args, key) else {
        return Ok(None);
    };
    // A pull request is never a branch, so one written without its scheme is read as a link.
    let schemeless = key == "pr" && !said.contains("://");
    let linked = match schemeless {
        true => format!("https://{said}"),
        false => said.clone(),
    };
    if record_link::names_someone(&linked) {
        let bare = record_link::without_someone(&linked);
        let bare = match schemeless {
            true => bare.trim_start_matches("https://").to_string(),
            false => bare,
        };
        return Err(Refused::Tool(format!(
            "this `{key}` carries a name, a password or a key: what is said here reaches every \
             computer of the person, so write it without them, as `{bare}`. Nothing was said."
        )));
    }
    if said.chars().count() > LANDED_AT_MOST || said.contains(char::is_control) {
        return Err(Refused::Tool(format!(
            "`{key}` is one line of at most {LANDED_AT_MOST} characters: the branch name, or the \
             pull request's number or link. Nothing was said."
        )));
    }
    Ok(Some(said))
}
