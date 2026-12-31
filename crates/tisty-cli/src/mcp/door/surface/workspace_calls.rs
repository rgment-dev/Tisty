use serde_json::{Value, json};
use tisty_core::Paths;

use super::arguments::{map_without, require_enum};
use crate::mcp::documents::papers::tabling::shown as show_table;
use crate::mcp::kept::asked::text;
use crate::mcp::kept::refused::Refused;
use crate::mcp::programs::{drafting, memory_reading};
use crate::mcp::tasks::task_trail;
use crate::mcp::workspace::guide::language;
use crate::mcp::workspace::helping::help;
use crate::mcp::workspace::looking::read;
use crate::mcp::workspace::{brain, catalogue, plugin_guides, recipes};

pub(super) fn workspace_search(paths: &Paths, args: &Value) -> Result<Value, Refused> {
    let mode = match text(args, "mode") {
        Some(said) => Some(match said.as_str() {
            "search" | "source" | "project" | "folder" | "taxonomy" | "in_doc" => said,
            other => {
                return Err(Refused::Tool(format!(
                    "`mode` must be search, source, project, folder, taxonomy, or in_doc — not {other:?}."
                )));
            }
        }),
        None => None,
    };
    let mut mapped = map_without(args, &["mode", "date_from", "date_to"]);
    if let Some(from) = args.get("date_from") {
        mapped.insert("from".into(), from.clone());
    }
    if let Some(to) = args.get("date_to") {
        mapped.insert("to".into(), to.clone());
    }
    let mapped = Value::Object(mapped);
    let doc = text(&mapped, "doc");
    let query = text(&mapped, "query");
    let source = text(&mapped, "source");

    match mode.as_deref() {
        Some("taxonomy") => brain::zones::all(paths),
        Some("folder") => {
            if let Some(stray) = [
                "query",
                "doc",
                "source",
                "part_of",
                "list",
                "tag",
                "by_agent",
                "said_done",
                "from_source",
                "date_from",
                "date_to",
            ]
            .into_iter()
            .find(|k| args.get(*k).is_some())
            {
                return Err(Refused::Tool(format!(
                    "`mode: \"folder\"` lists documents in a folder and does not take `{stray}`; \
                     use `mode: \"search\"` to search or filter."
                )));
            }
            brain::zones::documents(paths, &mapped)
        }
        Some("project") => {
            if text(&mapped, "part_of").is_none() {
                return Err(Refused::Tool(
                    "`mode: \"project\"` requires `part_of`, the parent task ID.".into(),
                ));
            }
            brain::project::view(paths, &mapped)
        }
        Some("source") => {
            if source.is_none() {
                return Err(Refused::Tool(
                    "`mode: \"source\"` requires `source`.".into(),
                ));
            }
            brain::search::found(paths, &mapped)
        }
        Some("in_doc") => {
            if doc.is_none() || query.is_none() {
                return Err(Refused::Tool(
                    "`mode: \"in_doc\"` requires both `doc` and `query`.".into(),
                ));
            }
            brain::search::found(paths, &mapped)
        }
        Some("search") => {
            if doc.is_some() || source.is_some() {
                return Err(Refused::Tool(
                    "Use `mode: \"in_doc\"` with `doc` or `mode: \"source\"` with `source`.".into(),
                ));
            }
            brain::search::found(paths, &mapped)
        }
        None => {
            if doc.is_some() && query.is_none() {
                return Err(Refused::Tool(
                    "To inspect a document card or outline, call `workspace_read` with `view: \"card\"`; `workspace_search` with `doc` requires `query`.".into(),
                ));
            }
            brain::brain(paths, &mapped)
        }
        Some(_) => unreachable!(),
    }
}

pub(super) fn workspace_read(paths: &Paths, args: &Value) -> Result<Value, Refused> {
    let view = match text(args, "view") {
        Some(said) => match said.as_str() {
            "content" | "card" | "links" | "marks" | "table" | "versions" | "markdown"
            | "trail" | "memory" => said,
            other => {
                return Err(Refused::Tool(format!(
                    "`view` must be content, card, links, marks, table, versions, trail, memory, or markdown — not {other:?}. A document's outline is `view: \"card\"`."
                )));
            }
        },
        None => "content".to_string(),
    };
    let task = text(args, "task");
    let doc = text(args, "doc");
    if task.is_some() && doc.is_some() {
        return Err(Refused::Tool(
            "`workspace_read` reads one `task` or one `doc`, not both.".into(),
        ));
    }
    if task.is_none() && doc.is_none() {
        return Err(Refused::Tool(
            "`workspace_read` requires a `task` ID or a `doc` ID; `workspace_search` finds either."
                .into(),
        ));
    }
    if let Some(waiting) = doc.as_deref().and_then(|said| drafting::read(paths, said)) {
        return waiting;
    }
    if view != "trail" && args.get("only").is_some() {
        return Err(Refused::Tool(
            "`only` filters a task's trail: send it with `view: \"trail\"` and the task's id."
                .into(),
        ));
    }
    let clean = Value::Object(map_without(args, &["view"]));
    match view.as_str() {
        "trail" => task_trail::read(paths, &clean),
        "memory" => memory_reading::read(paths, &clean),
        "card" => {
            if args.get("links").is_some() {
                return Err(Refused::Tool(
                    "`links` goes with `view: \"links\"`, not `view: \"card\"`.".into(),
                ));
            }
            if args.get("section").is_some() && doc.is_none() {
                return Err(Refused::Tool(
                    "`section` is asked of one thing: send a `doc` with it.".into(),
                ));
            }
            match (doc, task) {
                (Some(which), None) => brain::cards::of_doc(paths, &which, &clean),
                (None, Some(which)) => brain::cards::of_task(paths, &which, &clean),
                _ => unreachable!(),
            }
        }
        "links" => {
            let mut mapped = map_without(args, &["view"]);
            mapped.entry("links").or_insert_with(|| json!("all"));
            let mapped = Value::Object(mapped);
            match (doc, task) {
                (Some(which), None) => brain::cards::of_doc(paths, &which, &mapped),
                (None, Some(which)) => brain::cards::of_task(paths, &which, &mapped),
                _ => unreachable!(),
            }
        }
        "table" => {
            let Some(which) = doc else {
                return Err(Refused::Tool(
                    "`view: \"table\"` requires `doc` (document ID or task-page filename).".into(),
                ));
            };
            show_table(paths, &clean, &which)
        }
        "marks" => {
            if doc.is_none() {
                return Err(Refused::Tool(
                    "`view: \"marks\"` requires `doc` (document ID or task-page filename).".into(),
                ));
            }
            let mut mapped = map_without(args, &["view"]);
            mapped.insert("marks".into(), json!(true));
            read(paths, &Value::Object(mapped))
        }
        "versions" => {
            if args.get("version").is_some() {
                return Err(Refused::Tool(
                    "`view: \"versions\"` lists earlier versions and `version` reads one: send `view: \"content\"` with `version`, or `view: \"versions\"` without `version`."
                        .into(),
                ));
            }
            let mut mapped = map_without(args, &["view"]);
            if let Some(id) = task {
                mapped.remove("task");
                mapped.insert("doc".into(), json!(id));
            }
            mapped.insert("versions".into(), json!(true));
            read(paths, &Value::Object(mapped))
        }
        "markdown" => {
            if doc.is_none() {
                return Err(Refused::Tool(
                    "`view: \"markdown\"` requires `doc` (document ID or task-page filename)."
                        .into(),
                ));
            }
            let mut mapped = map_without(args, &["view"]);
            mapped.insert("as".into(), json!("markdown"));
            read(paths, &Value::Object(mapped))
        }
        "content" => {
            let mut mapped = map_without(args, &["view"]);
            if let Some(id) = task
                && text(args, "version").is_some()
            {
                mapped.remove("task");
                mapped.insert("doc".into(), json!(id));
            }
            read(paths, &Value::Object(mapped))
        }
        _ => unreachable!(),
    }
}

pub(super) fn workspace_help(paths: &Paths, args: &Value) -> Result<Value, Refused> {
    // With no `kind`, the rules' index: the one place that names every other.
    let kind = match args.get("kind") {
        None | Some(Value::Null) => "rules",
        _ => require_enum(args, "kind", &["rules", "markdown", "help", "plugins"])?,
    };
    let clean = Value::Object(map_without(args, &["kind"]));
    match kind {
        "rules" => {
            if let Some(topic) = clean["topic"].as_str() {
                recipes::counted(paths, topic, jiff::Timestamp::now());
            }
            Ok(catalogue::rules(&clean))
        }
        "markdown" => Ok(language(&clean)),
        "help" => Ok(help(&clean)),
        "plugins" => Ok(plugin_guides::plugin_guides(paths, &clean)),
        _ => unreachable!(),
    }
}
