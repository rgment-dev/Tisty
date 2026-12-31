macro_rules! left_whole {
    () => {
        "in one `task_edit_steps` (`action: \"tick\"` or `\"set_state\"`): the steps you finished, \
         if any, and `state` with what is done, what is left and the decisions in force. If \
         another session leads that task (it gave you the step), leave instead a `task_note` with `step`, and \
         your records on it: ticks, the state and saying it done are the lead's."
    };
}

mod documents;
use documents::cards::{Held, Spot, card_alone, card_moved, carried_off, line_of};
use documents::echoed::{by_how_much, with_echo};
use documents::listed::{A_SUMMARY_IN_A_LIST, LISTED_AT_MOST, shortened};
use documents::loose::{left_loose, loose_words, named_twice, twice_words};
use documents::matched::{nearest, raw};
use documents::named::{
    holder, link_for_the_person, named_all, named_as, up_named, written_name, written_title,
};
use documents::told::{UNSETTLED, reread, retold, wrote};
use documents::wrapped::{room_for_a_notice, wrapped};

use documents::{
    attaching, diary, gists, guards, held_prints, ideas, papers, placed, refoldering, spoken,
    unflagging,
};

mod links;
use links::{both_ways, referencing};

mod programs;
use programs::{agents_kept, drafting, memory_reading, proposing};

mod kept;

mod tasks;
use tasks::left_undone::unticked;

mod chores;
mod companion;
mod days;
mod dropped;
mod filed_said;
mod layered_reading;
mod layered_writes;
mod leading;
mod left_open;
mod mending;
mod moving;
mod new_lists;
mod note_files;
mod owning;
mod records;
mod reference_items;
mod reference_reading;
mod referred;
mod routines;
mod saying;
mod step_named;
mod step_order;
mod task_notes;
mod task_reading;
mod task_state;
mod task_trail;
mod tending;
mod wholes;

use kept::asked::scoped;
use kept::doc_names::{doc_named, doc_titled, linked_task, named_doc, page_task, title_of};
use kept::folders::{as_path, folder_found, folder_named, trail};
use kept::refused::{Refused, moved};
use kept::shown::{grew, said, when};
use kept::{
    asked, each, ended, hitching, layer_refs, lists, mistaken, parting, placing, quoting, read_as,
    sectioned, unpathing, worded,
};

mod handed;
mod handing;
mod jsonrpc;
mod lenient;
mod masking;
mod prompts;
#[cfg(tisty_flag = "relay")]
mod relayed;
mod resources;
mod secrets_out;
mod surface;
mod tool_list;
mod witnessed;

mod noted_session;
mod open_task;
mod opening;
mod outside;
mod published;

mod brain;
mod catalogue;
mod guide;
mod helping;
mod looking;
pub(crate) mod plugin_guides;
mod pressing;
mod recipes;
mod resuming;
mod reviewing;

use ended::{history, named};

use asked::{Takes, only_what_it_takes, short_and_plain, text, what_it_takes, without_nulls};

use catalogue::{instructions, tools};
use gists::{A_GIST_IN_A_LINE, gist_of, gist_told};
use hitching::hitch;
use looking::{NEWEST_SHOWN, gone, how_it_ended};
use parting::{Part, WHOLE_UP_TO, nothing_between, part_asked};
use tisty_core::api::tasks::sourced::{alike, already};

pub(crate) use catalogue::{is_tool, writes};
pub(crate) use noted_session::{Working, plan, task_titled, write_down};
pub(crate) use open_task::{TURN_LEFT_UNWRITTEN, ready_to_say_done};
pub(crate) use opening::{Ours, opening};
pub(crate) use outside::{
    BRING_IT_IN, CARD_LEFT_OUTSIDE, COMMAND_LEAVES_OUTSIDE, COMMAND_LEAVES_OUTSIDE_FOR_AN_AGENT,
    FILE_LEFT_OUTSIDE, FILE_LEFT_OUTSIDE_FOR_AN_AGENT, FILES_LEFT_OUTSIDE, FILES_LEFT_THEN,
    HAND_IT_OVER, LEFT_OUTSIDE_UNASKED, WRITE_IT_IN,
};
pub(crate) use published::{Did, Notice, Seen, noticed, told_together};

use jsonrpc::{
    Tally, discovered, fault, introduced, legacy_greeting, reply, speaking_through, wrong,
};

use std::io::{BufRead, Write};
use std::process::ExitCode;

use serde_json::{Value, json};
use tisty_core::{
    Paths, State, Store,
    model::FOLDER_NAME_AT_MOST,
    order,
    witness::{self, Fact},
};

const VERSIONS: [&str; 3] = ["2026-07-28", "2025-11-25", "2025-06-18"];
const TOOLS_STAY_FRESH: i64 = 3_600_000;
const INBOX_TAG: &str = tisty_core::model::AGENT_TAG;
pub(crate) const ONE_OWNER: &str = "A task is yours or the person's, never both: what only they \
    can do goes in their own task.";

pub fn serve(paths: Paths) -> anyhow::Result<ExitCode> {
    let mut tally = Tally::default();
    let ended = served(&paths, &mut tally);
    tally.closed();
    ended
}

fn served(paths: &Paths, tally: &mut Tally) -> anyhow::Result<ExitCode> {
    let mut stdin = std::io::stdin().lock();
    let mut born = handing::Born::now();
    let mut handed = handed::Handed::now();
    let mut greeting: Option<String> = None;
    let mut open = open_task::OpenTask::default();
    leading::seated(paths);

    // Bytes, not lines: one stray non-UTF-8 byte would end the session and every request behind.
    let mut raw = Vec::new();
    while stdin.read_until(b'\n', &mut raw)? > 0 {
        let line = String::from_utf8_lossy(&raw).into_owned();
        raw.clear();
        if line.trim().is_empty() {
            continue;
        }
        if let Some(ended) = born.hand_over(greeting.as_deref(), &line, &mut stdin) {
            return ended;
        }
        if handing::greets(&line) {
            greeting = Some(line.clone());
        }
        let notice = handed.heard(&line, handed::started_by_tisty);
        let said = answer(paths, &line, tally, &mut open)
            .map(|said| handed_answer(&mut handed, &line, said));
        if notice.is_none() && said.is_none() {
            continue;
        }
        let mut out = std::io::stdout().lock();
        for said in notice.into_iter().map(str::to_string).chain(said) {
            writeln!(out, "{said}")?;
        }
        out.flush()?;
    }
    Ok(ExitCode::SUCCESS)
}

fn handed_answer(handed: &mut handed::Handed, line: &str, said: String) -> String {
    if !handed.owes_word() {
        return said;
    }
    let method = serde_json::from_str::<Value>(line).ok().and_then(|asked| {
        asked
            .get("method")
            .and_then(Value::as_str)
            .map(str::to_string)
    });
    let Some(method) = method else {
        return said;
    };
    let Ok(mut answer) = serde_json::from_str::<Value>(&said) else {
        return said;
    };
    handed.answered(&method, &mut answer);
    answer.to_string()
}

/// What the client called itself, kept for the session — one process serves one client — so
/// every event written from here says which hand spoke. Nothing decides on it.
fn answer(
    paths: &Paths,
    line: &str,
    tally: &mut Tally,
    open: &mut open_task::OpenTask,
) -> Option<String> {
    let asked: Value = match serde_json::from_str(line) {
        Ok(asked) => asked,
        Err(why) => {
            witness::standing(
                witness::channel::DOOR,
                "the door was sent a line it could not read",
                &[
                    ("code", Fact::Count(32700)),
                    ("kind", Fact::Code(witnessed::unreadable(&why))),
                ],
            );
            return Some(fault(Value::Null, -32700, &format!("parse error: {why}")));
        }
    };
    if asked.is_array() {
        witness::standing(
            witness::channel::DOOR,
            "the door was sent a batch",
            &[("code", Fact::Count(32600))],
        );
        return Some(fault(
            Value::Null,
            -32600,
            "one message per line, not a batch",
        ));
    }
    let id = asked.get("id").cloned();
    let method = asked.get("method").and_then(Value::as_str).unwrap_or("");

    // A notification has no id and takes no answer, whatever it says.
    let id = id?;
    let params = asked.get("params").cloned().unwrap_or(json!({}));

    if matches!(method, "server/discover" | "initialize") {
        introduced(&params);
    }

    guards::asking::afresh();
    let clock = witnessed::Clock::starts();
    Some(match method {
        "server/discover" => reply(id, discovered()),
        "initialize" => reply(id, legacy_greeting(&params)),
        "ping" => reply(id, json!({})),
        "prompts/list" => reply(id, prompts::listed()),
        "prompts/get" => aside(&clock, "prompts/get", id, prompts::got(paths, &params)),
        "resources/list" => aside(
            &clock,
            "resources/list",
            id,
            resources::listed(paths, &params),
        ),
        "resources/templates/list" => reply(id, resources::templates()),
        "resources/read" => aside(
            &clock,
            "resources/read",
            id,
            resources::read(paths, &params).map(|said| masking::answer_masked(paths, said)),
        ),
        "tools/list" => reply(
            id,
            json!({
                "resultType": "complete",
                "tools": tools(),
                "ttlMs": TOOLS_STAY_FRESH,
                "cacheScope": "public",
            }),
        ),
        "tools/call" => {
            CAUSE.take();
            read_as::afresh();
            tally.calls += 1;
            let name = params.get("name").and_then(Value::as_str).unwrap_or("");
            let (stage, check, done, aimed) = match vetted(name, &params) {
                Ok((args, taken)) => {
                    guards::asking::noted(paths, name, &args);
                    let args = lenient::as_meant(paths, name, args);
                    let args = held_prints::filled(paths, name, args);
                    let aimed = open_task::aimed(&args);
                    let asked = args.clone();
                    held_prints::before(paths, name, &asked);
                    let done = called(paths, name, args, taken.as_ref());
                    if let Ok(said) = &done {
                        held_prints::seen(paths, name, &asked, said);
                    }
                    ("tool", None, done, aimed)
                }
                Err((check, refused)) => ("arguments", Some(check), Err(refused), None),
            };
            let writes = !catalogue::only_reads(name, &params);
            if done.is_ok() && writes {
                tisty_core::api::syncing::stirring::stir(paths);
            }
            if done.is_err() {
                tally.refused += 1;
            }
            let cause = CAUSE.take();
            let done = done.map_err(|refused| quoting::refused(refused, &params));
            let (said, ended) = match done {
                Ok(said) => {
                    let said = jsonrpc::with_tail(said, name);
                    let said = read_as::onto(said);
                    let touch = open_task::touch(name, aimed, writes, &said);
                    if let open_task::Touch::Read(task) = touch {
                        leading::read(task);
                    }
                    let said = open.answered(paths, touch, said, jiff::Timestamp::now());
                    (reply(id, said), witnessed::Ended::Ok)
                }
                Err(Refused::Protocol(code, why)) => {
                    (fault(id, code, &why), witnessed::Ended::Protocol(code))
                }
                Err(Refused::Missing(why)) => (
                    reply(id, wrong(&why)),
                    witnessed::Ended::Refused("notFound"),
                ),
                Err(Refused::Tool(why)) => (
                    reply(id, wrong(&why)),
                    witnessed::Ended::Refused(check.unwrap_or("rule")),
                ),
                Err(Refused::Unable(why)) => (
                    reply(id, wrong(&why)),
                    cause.unwrap_or(witnessed::Ended::Failed("unable")),
                ),
            };
            witnessed::tool(&clock, name, stage, check, &ended, &said);
            said
        }
        _ => {
            witness::standing(
                witness::channel::DOOR,
                "the door was asked for a method it does not know",
                &[(
                    "method",
                    Fact::Word(tisty_core::bug_report::method_named(method)),
                )],
            );
            fault(id, -32601, &format!("unknown method: {method}"))
        }
    })
}

fn aside(
    clock: &witnessed::Clock,
    method: &'static str,
    id: Value,
    said: Result<Value, (i32, String)>,
) -> String {
    CAUSE.take();
    let (said, code) = match said {
        Ok(said) => (reply(id, said), None),
        Err((code, why)) => (fault(id, code, &why), Some(code)),
    };
    witnessed::request(clock, method, code, &said);
    said
}

thread_local! {
    // Why the store turned the call away, as a code: the refusal's own text carries the person's words.
    static CAUSE: std::cell::Cell<Option<witnessed::Ended>> = const { std::cell::Cell::new(None) };
}

fn vetted(name: &str, params: &Value) -> Result<(Value, Option<Takes>), (&'static str, Refused)> {
    let taken = what_it_takes(name);
    let args = without_nulls(
        taken.as_ref(),
        params.get("arguments").cloned().unwrap_or(json!({})),
    );
    let args = lenient::keyed(name, args);
    let args =
        mistaken::as_the_tools_read(parent_as_folder(name, args).map_err(|e| ("folderTwice", e))?);
    only_what_it_takes(name, taken.as_ref(), &args).map_err(|e| ("shape", e))?;
    short_and_plain(&args).map_err(|e| ("plain", e))?;
    papers::not_a_task_s_words(name, &args).map_err(|e| ("taskWords", e))?;
    Ok((args, taken))
}

// A new folder's `parent` is the folder it goes in, read as `folder` before any check sees it.
fn parent_as_folder(name: &str, mut args: Value) -> Result<Value, Refused> {
    if name != "doc_organize" || text(&args, "action").as_deref() != Some("create_folder") {
        return Ok(args);
    }
    let Some(map) = args.as_object_mut() else {
        return Ok(args);
    };
    let Some(parent) = map.remove("parent") else {
        return Ok(args);
    };
    match map.get("folder") {
        Some(folder)
            if as_path(folder.as_str().unwrap_or_default())
                != as_path(parent.as_str().unwrap_or_default()) =>
        {
            Err(Refused::Tool(format!(
                "`parent` says {parent} and `folder` says {folder}, which are two different \
                 places. For `create_folder` they name the same thing: send one of them."
            )))
        }
        Some(_) => Ok(args),
        None => {
            map.insert("folder".into(), parent);
            Ok(args)
        }
    }
}

fn called(paths: &Paths, name: &str, args: Value, taken: Option<&Takes>) -> Result<Value, Refused> {
    hitching::whole_here(paths)?;
    let args = masking::args_unmasked(paths, name, args);
    let (args, dropped) = secrets_out::args_without_secrets(name, args);
    let said = written_or_read(paths, name, args, taken)
        .map(|said| secrets_out::told_dropped(said, &dropped));
    if !masking::reads_the_persons_words(name) {
        return said;
    }
    match said {
        Ok(said) => Ok(masking::answer_masked(paths, said)),
        Err(Refused::Tool(why)) => Err(Refused::Tool(masking::text_masked(paths, why))),
        Err(Refused::Unable(why)) => Err(Refused::Unable(masking::text_masked(paths, why))),
        Err(Refused::Missing(why)) => Err(Refused::Missing(masking::text_masked(paths, why))),
        Err(other) => Err(other),
    }
}

fn written_or_read(
    paths: &Paths,
    name: &str,
    args: Value,
    taken: Option<&Takes>,
) -> Result<Value, Refused> {
    if let Some(said) = guards::ruled(paths, name, &args)? {
        return Ok(said);
    }
    match papers::task_pages::page_written(name, &args) {
        Some(file) => {
            let bears =
                name == "doc_edit" && args.get("mode").and_then(Value::as_str) == Some("append");
            papers::task_pages::on_its_page(paths, &file, bears, || {
                answered(paths, name, args, taken)
            })
        }
        None => answered(paths, name, args, taken),
    }
}

fn answered(
    paths: &Paths,
    name: &str,
    args: Value,
    taken: Option<&Takes>,
) -> Result<Value, Refused> {
    if let Some(notice) = brain::moved(name) {
        return Err(notice);
    }
    match name {
        "" => Err(Refused::Protocol(-32602, "a call needs a name".into())),
        other if catalogue::is_tool(other) => surface::dispatch(paths, other, args, taken),
        other => Err(Refused::Protocol(
            -32602,
            match pointed(other) {
                Some(way) => format!("unknown tool: {other}. {way}"),
                None => format!("unknown tool: {other}"),
            },
        )),
    }
}

fn pointed(name: &str) -> Option<&'static str> {
    const ERASING_A_DOCUMENT: &str = "There is no deleting a document here, on purpose. Mark it \
         with `doc_annotate` (`action: \"flag\"`), saying what makes it old and how you know: the \
         person sees the mark when they open it and deletes it from the window in one click. \
         Putting it away instead is `doc_annotate` with `action: \"archive\"`.";
    const SHELVING: &str = "Putting a document away and bringing it back are both `doc_annotate` — \
         `action: \"archive\"` or `action: \"unarchive\"`. (Undoing an edit is `doc_edit` with \
         `mode: \"restore\"`.)";
    const FINISHING: &str = "Finishing is the person's, and there is no tool for it. Say what you \
         did with `task_resolve` (`outcome: \"done\"`) and the task stays open, marked, until \
         they close it. What you only learnt goes in `task_note`.";
    const DROPPING_A_TASK: &str = "Closing, dropping and erasing a task are the person's alone, \
         and no tool here does any of them. Say it should not be done with `task_resolve` \
         (`outcome: \"not_doing\"`), and they decide; what you only read goes in `task_note`.";
    const LOOKING_BACK: &str = "What is finished is not somewhere else: `workspace_search` reaches \
         it with `scope` set to `archive`, or `either` for both at once. A task the person \
         finished comes back from `workspace_search` like any other, and `workspace_read` says \
         when and how it ended.";
    const LISTING: &str = "`workspace_search` searches tasks and documents — by text, or by filter \
         fields alone — and with `folder` lists what is written there. `workspace_resume` is \
         the one to ask first when you arrive.";
    const GOING_BACK: &str = "What a document said before is read with `workspace_read`: \
         `view: \"versions\"` lists its past versions and `version` reads one. `doc_edit` with \
         `mode: \"restore\"` undoes the last write, or with `version` goes back to that one.";

    Some(match name {
        "doc_history" | "history_doc" | "versions" | "versions_doc" | "doc_versions"
        | "list_versions" | "version_history" | "read_version" | "diff_doc" | "revert_doc"
        | "rollback_doc" | "undo_doc" => GOING_BACK,
        "delete_doc" | "remove_doc" | "drop_doc" | "erase_doc" | "trash_doc"
        | "delete_document" | "doc_delete" | "rm_doc" => ERASING_A_DOCUMENT,
        "unarchive_doc" | "unarchive" | "archive" | "shelve_doc" | "restore_archive"
        | "put_away" | "bring_back" => SHELVING,
        "complete" | "complete_task" | "close_task" | "finish" | "finish_task" | "mark_done"
        | "task_done" | "resolve" | "resolve_task" | "check_off" => FINISHING,
        "delete_task" | "remove_task" | "drop_task" | "erase_task" | "task_delete" | "close"
        | "done" | "drop" | "rm" => DROPPING_A_TASK,
        "archived" | "archived_tasks" | "archived_docs" | "list_archived" | "archive_list"
        | "completed" | "completed_tasks" | "done_tasks" | "closed_tasks" | "history" => {
            LOOKING_BACK
        }
        "list_tasks" | "tasks" | "list_docs" | "documents" | "search" | "query" | "list" => LISTING,
        _ => return None,
    })
}

fn outline_of(paths: &Paths, which: &str) -> Result<Value, Refused> {
    let (state, _) = opened(paths)?;
    papers::reading::outlined(paths, &state, which, brain::base(paths).as_ref())
}

fn turned_away(paths: &Paths) -> Refused {
    CAUSE.set(Some(witnessed::Ended::Refused("noAgent")));
    let _ = tisty_core::api::mcp::agent::knock(paths, speaking_through().as_deref());
    Refused::Unable(
        "no agent is registered on this machine. The person turns one on in Tisty's settings, \
         under Agents."
            .into(),
    )
}

fn writing(paths: &Paths) -> tisty_core::api::documents::history::Writer<'_> {
    tisty_core::api::documents::history::Writer::now(paths.data(), speaking_through())
}

fn opened(paths: &Paths) -> Result<(State, Store), Refused> {
    let Some((state, agent)) = admitted(paths)? else {
        return Err(turned_away(paths));
    };
    let key = tisty_core::signing::mine(paths, &agent);
    let store = Store::open(paths.store(), agent)
        .map_err(hitch)?
        .signing_with(key)
        .speaking_through(speaking_through());
    Ok((state, store))
}

fn admitted(paths: &Paths) -> Result<Option<(State, tisty_core::DeviceId)>, Refused> {
    let config = hitching::whole_here(paths)?;
    let Some(agent) = config.agent_id else {
        return Ok(None);
    };
    seen_by(paths, agent)
}

fn seen_by(
    paths: &Paths,
    agent: tisty_core::DeviceId,
) -> Result<Option<(State, tisty_core::DeviceId)>, Refused> {
    let mut state = tisty_core::cache::project(&paths.store(), paths.cache()).map_err(hitch)?;
    guards::asking::out_of_sight(paths, &mut state, Some(&agent));
    state.hung_out_of_sight();
    // The log says who may write, not the settings file an agent could edit itself.
    Ok(state.agents.contains(&agent).then_some((state, agent)))
}

/// The task a write names by its title, as a call reads it: the one task so titled, while open.
pub(crate) fn open_task_titled(state: &State, said: &str) -> Option<tisty_core::model::TaskId> {
    lenient::only_one_called(state, said, false)
}

/// The words to tell the person what was written: its title and where it sits, never its id.
fn for_the_person(state: &State, which: &str, title: &str) -> String {
    if let Some(task) = page_task(state, which) {
        return format!(
            "the page of the task {:?}, {}",
            task.title,
            looking::placed(state, task)
        );
    }
    let kept = state.docs.values().find(|one| one.file == which);
    let called = match title.trim() {
        "" => "an untitled document".to_string(),
        title => format!("the document {title:?}"),
    };
    let up = kept
        .and_then(|one| one.page_of)
        .and_then(|up| named_doc(state, up));
    match (up, kept.and_then(|one| one.folder)) {
        (Some(up), _) => format!("{called}, a page of {}", doc_titled(state, &up)),
        (None, Some(at)) => format!("{called}, in the folder {}", trail(state, at)),
        (None, None) => format!("{called}, outside any folder"),
    }
}

#[cfg(test)]
#[path = "mcp_test.rs"]
mod tests;
