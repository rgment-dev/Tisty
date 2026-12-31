use serde_json::{Value, json};
use tisty_core::Paths;

use super::joined::guarding;
use super::{lenient, masking, secrets_out, surface};
use crate::mcp::documents::papers;
use crate::mcp::kept::asked::{
    Takes, only_what_it_takes, short_and_plain, text, what_it_takes, without_nulls,
};
use crate::mcp::kept::folders::as_path;
use crate::mcp::kept::refused::Refused;
use crate::mcp::kept::store_opened::opened;
use crate::mcp::kept::{hitching, link_base, mistaken};
use crate::mcp::workspace::{brain, catalogue};

pub(super) fn vetted(
    name: &str,
    params: &Value,
) -> Result<(Value, Option<Takes>), (&'static str, Refused)> {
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

pub(super) fn called(
    paths: &Paths,
    name: &str,
    args: Value,
    taken: Option<&Takes>,
) -> Result<Value, Refused> {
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

pub(in crate::mcp) fn written_or_read(
    paths: &Paths,
    name: &str,
    args: Value,
    taken: Option<&Takes>,
) -> Result<Value, Refused> {
    if let Some(said) = guarding::ruled(paths, name, &args)? {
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

pub(in crate::mcp) fn answered(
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

pub(in crate::mcp) fn outline_of(paths: &Paths, which: &str) -> Result<Value, Refused> {
    let (state, _) = opened(paths)?;
    papers::reading::outlined(paths, &state, which, link_base::base(paths).as_ref())
}
