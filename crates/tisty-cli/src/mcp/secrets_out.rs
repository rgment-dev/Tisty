use serde_json::Value;
use tisty_core::api::sharing::secrets_out::{Cut, all_cut, links_cut};

const NESTED: [&str; 2] = ["tasks", "parts"];

pub(super) fn args_without_secrets(name: &str, mut args: Value) -> (Value, Vec<String>) {
    let mut dropped = Vec::new();
    match name {
        "task_create" => task_cut(&mut args, &mut dropped),
        "task_update" => fields_cut(&mut args, &["title", "description", "body"], &mut dropped),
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

fn steps_cut(args: &mut Value, dropped: &mut Vec<String>) {
    let steps = args.get_mut("steps").and_then(Value::as_array_mut);
    for step in steps.into_iter().flatten() {
        let Some(said) = step.as_str() else {
            continue;
        };
        let Cut {
            text,
            dropped: these,
        } = all_cut(said);
        *step = Value::String(text);
        noted(dropped, these);
    }
}

fn field_cut(args: &mut Value, key: &str, cut: fn(&str) -> Cut, dropped: &mut Vec<String>) {
    let Some(said) = args.get(key).and_then(Value::as_str) else {
        return;
    };
    let Cut {
        text,
        dropped: these,
    } = cut(said);
    if !these.is_empty() {
        args[key] = Value::String(text);
        noted(dropped, these);
    }
}

fn noted(dropped: &mut Vec<String>, these: Vec<String>) {
    for one in these {
        if !dropped.contains(&one) {
            dropped.push(one);
        }
    }
}

pub(super) fn told_dropped(mut answer: Value, dropped: &[String]) -> Value {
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
