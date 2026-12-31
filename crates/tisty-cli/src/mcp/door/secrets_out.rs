use serde_json::Value;
use tisty_core::api::sharing::secrets_out::{Cut, all_cut, links_cut};
use tisty_core::api::tasks::references::holds_a_key;

use crate::mcp::tasks::reference_items::{ADD, CHANGE, ON_A_NEW_TASK};

const NESTED: [&str; 2] = ["tasks", "parts"];

pub(in crate::mcp) fn args_without_secrets(name: &str, mut args: Value) -> (Value, Vec<String>) {
    let mut dropped = Vec::new();
    match name {
        "task_create" => task_cut(&mut args, &mut dropped),
        "task_update" => {
            fields_cut(&mut args, &["title", "description", "body"], &mut dropped);
            references_cut(&mut args, ADD, &mut dropped);
            references_cut(&mut args, CHANGE, &mut dropped);
        }
        "task_edit_steps" => {
            fields_cut(&mut args, &["text", "why", "title", "state"], &mut dropped);
            // Any other action names steps already written, found only by their text as it is.
            if args.get("action").and_then(Value::as_str) == Some("add") {
                field_cut(&mut args, "step", all_cut, &mut dropped);
                steps_cut(&mut args, &mut dropped);
            }
        }
        "task_resolve" => fields_cut(&mut args, &["body", "why"], &mut dropped),
        "task_note" => {
            field_cut(&mut args, "body", all_cut, &mut dropped);
            if let Some(record) = args.get_mut("record") {
                fields_cut(record, &["title", "body"], &mut dropped);
            }
        }
        "doc_create" => field_cut(&mut args, "body", links_cut, &mut dropped),
        "doc_edit" => {
            let cut = match args
                .get("doc")
                .and_then(Value::as_str)
                .is_some_and(of_a_task)
            {
                true => all_cut,
                false => links_cut,
            };
            field_cut(&mut args, "content", cut, &mut dropped);
        }
        // Only `doc_edit` leaves a warning on a document, so what goes in any other way is cut whole.
        "doc_edit_table" => {
            fields_cut(&mut args, &["value", "title"], &mut dropped);
            let cells = args.get_mut("values").and_then(Value::as_object_mut);
            for (_, cell) in cells.into_iter().flatten() {
                text_cut(cell, all_cut, &mut dropped);
            }
        }
        "doc_annotate" => fields_cut(&mut args, &["body", "summary", "notes"], &mut dropped),
        "file_transfer" => field_cut(&mut args, "label", all_cut, &mut dropped),
        _ => {}
    }
    (args, dropped)
}

fn of_a_task(doc: &str) -> bool {
    doc.parse::<tisty_core::model::TaskId>().is_ok() || doc.starts_with("t_")
}

fn task_cut(task: &mut Value, dropped: &mut Vec<String>) {
    if let Some(source) = task.get("source").and_then(Value::as_str) {
        let (kept, secrets) = tisty_core::api::tasks::sourced::kept(source);
        task["source"] = Value::String(kept);
        noted(dropped, secrets);
    }
    fields_cut(task, &["title", "description"], dropped);
    steps_cut(task, dropped);
    references_cut(task, ON_A_NEW_TASK, dropped);
    for key in NESTED {
        if let Some(many) = task.get_mut(key).and_then(Value::as_array_mut) {
            many.iter_mut().for_each(|one| task_cut(one, dropped));
        }
    }
}

fn fields_cut(args: &mut Value, keys: &[&str], dropped: &mut Vec<String>) {
    for key in keys {
        field_cut(args, key, all_cut, dropped);
    }
}

fn references_cut(args: &mut Value, key: &str, dropped: &mut Vec<String>) {
    let all = args.get_mut(key).and_then(Value::as_array_mut);
    for one in all.into_iter().flatten() {
        for field in ["target", "title", "repo", "agent"] {
            field_cut(one, field, address_cut, dropped);
        }
        // On a new task it names a step this same call writes, which is cut the same way.
        if key == ON_A_NEW_TASK {
            field_cut(one, "step", all_cut, dropped);
        }
    }
}

// The link first, so it loses its secret parameter whole and stays a link.
fn address_cut(said: &str) -> Cut {
    let link = links_cut(said);
    let mut kept = all_cut(&link.text);
    kept.dropped.splice(0..0, link.dropped);
    // What the core takes out of an address on its own is told as well.
    if kept.dropped.is_empty() && said.contains("://") && holds_a_key(said) {
        kept.dropped.push("a key in a link".into());
    }
    kept
}

fn steps_cut(args: &mut Value, dropped: &mut Vec<String>) {
    let steps = args.get_mut("steps").and_then(Value::as_array_mut);
    for step in steps.into_iter().flatten() {
        text_cut(step, all_cut, dropped);
    }
}

fn field_cut(args: &mut Value, key: &str, cut: fn(&str) -> Cut, dropped: &mut Vec<String>) {
    if let Some(said) = args.get_mut(key) {
        text_cut(said, cut, dropped);
    }
}

fn text_cut(said: &mut Value, cut: fn(&str) -> Cut, dropped: &mut Vec<String>) {
    let Some(text) = said.as_str() else {
        return;
    };
    let cut = cut(text);
    if !cut.dropped.is_empty() {
        *said = Value::String(cut.text);
        noted(dropped, cut.dropped);
    }
}

fn noted(dropped: &mut Vec<String>, these: Vec<String>) {
    for one in these {
        if !dropped.contains(&one) {
            dropped.push(one);
        }
    }
}

pub(in crate::mcp) fn told_dropped(mut answer: Value, dropped: &[String]) -> Value {
    if dropped.is_empty() {
        return answer;
    }
    let note = format!(
        " A secret was taken out before writing, and no copy of it is kept: {}. If it is a live \
         credential, tell the person to revoke it.",
        dropped.join(", ")
    );
    if let Some(text) = answer["content"][0]["text"].as_str() {
        answer["content"][0]["text"] = Value::String(format!("{text}{note}"));
    }
    if answer["structuredContent"].is_object() {
        answer["structuredContent"]["secrets_dropped"] = serde_json::json!(dropped);
    }
    answer
}
