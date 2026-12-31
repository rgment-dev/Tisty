use serde_json::{Value, json};
use tisty_core::Paths;
use tisty_core::api::documents::attach;
use tisty_core::api::documents::docs;
use tisty_core::api::tasks::stages;
use tisty_core::api::tasks::task_docs;
use tisty_core::model::{Step, Task, TaskId};

use super::in_brief::brief;
use super::unchanged::answered;
use crate::mcp::kept::asked::{strings, text};
use crate::mcp::kept::dropped_tasks;
use crate::mcp::kept::dropped_tasks::{ONLY_THIS, decided_not_to_do};
use crate::mcp::kept::hands::whose;
use crate::mcp::kept::mistaken::not_a_task_id;
use crate::mcp::kept::naming_tasks::{
    UNPATHED, facts_line, gone, how_it_ended, kept_here, named_task, standing,
};
use crate::mcp::kept::refused::Refused;
use crate::mcp::kept::store_opened::opened;
use crate::mcp::kept::telling::told;
use crate::mcp::tasks::layered_reading::{Reading, Wanted};
use crate::mcp::tasks::reference_reading::every_link;
use crate::mcp::tasks::task_reading::{Label, Page, widened, window};
use crate::mcp::tasks::task_state::Stated;
use crate::mcp::tasks::{layered_reading, reference_reading};

const WAITING: &str = "waiting on the person";
const SAID_WAITING: &str = "said done, waiting on the person";

pub(super) fn read_task(paths: &Paths, args: &Value, said: String) -> Result<Value, Refused> {
    let today = jiff::ZonedDateTime::now().date();
    let (state, store) = opened(paths)?;
    let Ok(id) = said.parse::<TaskId>() else {
        return Err(Refused::Tool(not_a_task_id(&state, &said)));
    };
    if let Some(task) = state.tasks.get(&id).filter(|one| decided_not_to_do(one)) {
        let card = dropped_tasks::card(&state, task);
        return Ok(told(
            format!("{} {}", dropped_tasks::told(&card), ONLY_THIS),
            card,
        ));
    }
    // Hidden is the person taking something out of sight. An agent reading its journal whole
    // would undo that decision on the one task most likely to deserve it.
    let Some(task) = state.tasks.get(&id).filter(|one| !one.put_away()) else {
        if state.is_erased(id) {
            return Err(gone(&state, &said));
        }
        return Err(Refused::Tool(format!(
            "no task here has the id {said}. Look it up again with `workspace_search`."
        )));
    };

    let asked = strings(args, "fields")?;
    if let Some(odd) = asked
        .iter()
        .find(|one| !READ_FIELDS.contains(&one.as_str()))
    {
        return Err(Refused::Tool(format!(
            "`fields` has no {odd:?}. The notes are `journal`, the page `document`, the records \
             `prs` and `issues`, what it leans on `references`, the foot and its weights `said`; \
             every key: {}.",
            READ_FIELDS.join(", ")
        )));
    }
    let wants = |key: &str| asked.is_empty() || asked.iter().any(|one| one == key);

    let mut whole = match asked.is_empty() {
        true => brief(task, &state, today),
        false => {
            let brief = brief(task, &state, today);
            let mut kept = serde_json::Map::new();
            kept.insert("id".into(), json!(task.id.to_string()));
            for key in &asked {
                if let Some(one) = brief.get(key.as_str()) {
                    kept.insert(key.clone(), one.clone());
                }
            }
            Value::Object(kept)
        }
    };
    let full = args.get("full").and_then(Value::as_bool).unwrap_or(false);
    let reference = text(args, "ref");
    if task.read_in_layers() {
        let asked_for = match (&reference, full) {
            (Some(_), true) => {
                return Err(Refused::Tool(
                    "`ref` reads one step or record and `full` all of the task: send one of them."
                        .into(),
                ));
            }
            (Some(said), false) => Wanted::Ref(said),
            (None, true) => Wanted::Full,
            (None, false) => Wanted::Index,
        };
        let reading = Reading {
            paths,
            state: &state,
            store: &store,
            task,
            brief: whole,
            asked: &asked,
            log: Default::default(),
            story: Default::default(),
            referred: Default::default(),
        };
        let (plainly, whole) = layered_reading::read(&reading, args, asked_for)?;
        return answered(&state, task, args, plainly, whole);
    }
    if let Some(said) = &reference {
        let me = store.device();
        let (plainly, whole) = reference_reading::opened_on(paths, &state, task, said, args, me)?;
        return answered(&state, task, args, plainly, whole);
    }
    if full {
        return Err(Refused::Tool(format!(
            "`full` brings every page of a task kept in layers; {} reads whole without it, \
             and `view: \"trail\"` brings its trail.",
            named_task(&state, task)
        )));
    }
    let owner = task_docs::owner(&state, task.id);
    let (page, page_print) = wants("document")
        .then(|| {
            let kept = task_docs::of(&state, owner)?;
            let body = docs::read(&paths.docs(), &kept.file).ok()?;
            let print = attach::printed(body.as_bytes());
            // The page comes back as it is stored, so it can be written back as it came.
            let (body, boxed) = stages::ticked_boxes(task, &body);
            let yours = task.is_open();
            let digest = docs::read_notes_before(paths.data(), &kept.file)
                .filter(|slot| !slot.undone)
                .map(|slot| slot.after);
            Some((
                Page::new(kept.file.clone(), body, boxed, yours, digest),
                print,
            ))
        })
        .flatten()
        .unzip();
    let named = |key: &str| asked.iter().any(|one| one == key);
    let shown_page = page.as_ref().and_then(Page::whole);
    let description = task.description.as_deref().filter(|one| {
        named("description")
            || (wants("description")
                && !shown_page.is_some_and(|page| task_docs::holds_description(&page.body, one)))
    });
    let steps_apart = task
        .steps
        .iter()
        .any(|one| !shown_page.is_some_and(|page| page.boxed.contains(&one.id)));
    if let Some(body) = description {
        whole["description"] = json!(body);
    }
    let waiting = |one: &Step| task.is_open() && one.said && !one.done;
    if wants("steps") && !task.steps.is_empty() {
        whole["steps"] = json!(
            task.steps
                .iter()
                .map(|one| {
                    let mut step = json!({ "text": one.text, "done": one.done });
                    if one.by_agent {
                        step["by_agent"] = json!(true);
                    }
                    if waiting(one) {
                        step["said_done"] = json!(true);
                    }
                    step
                })
                .collect::<Vec<_>>()
        );
    }
    // The page no longer copies the journal, so the answer says how many notes it holds, as the window does.
    let noted = task.journal().count();
    if let Some(page) = &page {
        whole["document"] = page.structured();
        whole["document"]["print"] = json!(page_print);
        if noted > 0 {
            whole["document"]["journal"] = json!(noted);
        }
    } else if noted > 0 && wants("journal") {
        whole["journal_notes"] = json!(noted);
    }
    let parts: Vec<&Task> = state
        .parts_of(task.id)
        .filter(|one| !one.folded())
        .collect();
    if wants("parts") && !parts.is_empty() {
        whole["parts"] = json!(
            parts
                .iter()
                .map(|one| {
                    let mut part = json!({ "id": one.id.to_string(), "title": one.title, "status": one.status });
                    if waiting_word(one).is_some() {
                        part["stage"] = json!("waiting");
                    }
                    part
                })
                .collect::<Vec<_>>()
        );
    }
    let stated = (wants("state") || wants("journal"))
        .then(|| Stated::of(paths, &state, task, page.as_ref()));
    let journal: Vec<&tisty_core::model::LogEntry> = task.journal().collect();
    let after = stated.as_ref().and_then(Stated::after);
    let notes = window(&journal, widened(args)?, after, kept_here, |one| Label {
        by: one
            .by
            .as_ref()
            .and_then(|by| whose(&state, by, one.via.as_deref(), one.at, store.device())),
        step: None,
        key: task.important(one.id).is_some(),
    });
    if wants("journal") {
        notes.structured(&mut whole);
        notes.counted(&mut whole, UNPATHED);
    }
    if let Some(stated) = stated.as_ref().filter(|_| wants("state")) {
        stated.structured(&mut whole, &notes);
    }
    let links = every_link(&state, task);
    if wants("kept") && !links.is_empty() {
        whole["kept"] = json!(links);
    }

    let referred = wants("references")
        .then(|| reference_reading::beside_its_words(paths, &state, task, named("references")))
        .flatten();
    if let (Some(referred), Some(fields)) = (&referred, whole.as_object_mut()) {
        fields.extend(referred.whole.clone());
    }

    let mut plainly = named_task(&state, task);
    if !task.is_open() {
        let notice = format!(
            "{} — {}: it reads as it ended, and nothing on it changes",
            standing(task),
            how_it_ended(task)
        );
        plainly.push_str(&format!(" ({notice})"));
        whole["notice"] = json!(notice);
    }
    plainly.push_str(&facts_line(&whole));
    if let Some(stated) = stated.as_ref().filter(|_| wants("state")) {
        plainly.push_str(&stated.told(&notes));
    }
    if let Some(body) = description {
        plainly.push_str("\n\n");
        plainly.push_str(body);
    }
    if wants("steps") && steps_apart {
        for one in &task.steps {
            plainly.push_str(&match (one.done, waiting(one)) {
                (true, _) => format!("\n[x] {}", one.text),
                (false, true) => format!("\n[~] {} ({SAID_WAITING})", one.text),
                (false, false) => format!("\n[ ] {}", one.text),
            });
        }
    }
    if let Some(page) = &page {
        plainly.push_str(&page.told());
    }
    // The page comes back as stored, so a box an agent said done is told after it.
    if wants("steps") && !steps_apart && task.steps.iter().any(waiting) {
        plainly.push_str("\n\nOn its page, steps an agent said done:");
        for one in task.steps.iter().filter(|one| waiting(one)) {
            plainly.push_str(&format!("\n[~] {} ({SAID_WAITING})", one.text));
        }
    }
    if wants("parts") {
        for one in &parts {
            let (mark, waiting) = match (one.is_open(), waiting_word(one)) {
                (false, _) => ('x', String::new()),
                (true, Some(word)) => ('~', format!(" ({word}, {WAITING})")),
                (true, None) => (' ', String::new()),
            };
            plainly.push_str(&format!(
                "\npart [{mark}] {} — {}{waiting}",
                one.id, one.title
            ));
        }
    }
    if let Some(referred) = &referred {
        plainly.push_str(&referred.text);
    }
    if wants("journal") {
        plainly.push_str(&notes.told(UNPATHED));
    }
    answered(&state, task, args, plainly, whole)
}

const READ_FIELDS: [&str; 34] = [
    "id",
    "title",
    "status",
    "closed",
    "notice",
    "date",
    "deadline",
    "standing",
    "reminders",
    "tags",
    "source",
    "list",
    "priority",
    "by_agent",
    "for",
    "via",
    "said_done",
    "said_not_doing",
    "part_of",
    "parts",
    "description",
    "steps",
    "state",
    "document",
    "journal",
    "kept",
    "print",
    "up_next",
    "important",
    "prs",
    "issues",
    "references",
    "said",
    "corrections",
];

// An agent's word leaves a part open until the person decides, as `brain`'s project view says.
fn waiting_word(part: &Task) -> Option<&'static str> {
    let word = part.resolved.as_ref().filter(|_| part.is_open())?;
    Some(if word.drop {
        "said not doing"
    } else {
        "said done"
    })
}
