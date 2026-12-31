use serde_json::{Value, json};
use tisty_core::Paths;

use super::super::joined::exporting::export;
use super::super::joined::linked_writing::{edit_doc, spoken};
use super::arguments::{map_without, require_enum};
use crate::mcp::documents::attaching::attach;
use crate::mcp::documents::gists::sum_up;
use crate::mcp::documents::papers::filing::{archive_doc, check_archive, file_doc, folder};
use crate::mcp::documents::papers::flagging::flag_doc;
use crate::mcp::documents::papers::importing::import_doc;
use crate::mcp::documents::papers::paging::page_doc;
use crate::mcp::documents::papers::tabling::edit_table;
use crate::mcp::documents::papers::tongues::tongue_doc;
use crate::mcp::documents::papers::writing::{append_doc, restore_doc, write_doc};
use crate::mcp::documents::{refoldering, unflagging};
use crate::mcp::kept::asked::{body, strings, text};
use crate::mcp::kept::merging::merge_answers;
use crate::mcp::kept::refused::Refused;
use crate::mcp::kept::store_opened::opened;

pub(super) fn doc_edit(paths: &Paths, args: &Value) -> Result<Value, Refused> {
    let mode = require_enum(
        args,
        "mode",
        &[
            "patch",
            "append",
            "rewrite",
            "compact",
            "digest_task_notes",
            "restore",
        ],
    )?;
    let mut mapped = map_without(args, &["mode", "content"]);
    match mode {
        "patch" => {
            let Some(content) = args.get("content") else {
                return Err(Refused::Tool(
                    "`doc_edit` (`mode: \"patch\"`) requires `content` (empty string deletes)."
                        .into(),
                ));
            };
            mapped.insert("new".into(), content.clone());
            edit_doc(paths, &Value::Object(mapped))
        }
        "append" => {
            if body(args, "content").is_none() {
                return Err(Refused::Tool(
                    "`doc_edit` (`mode: \"append\"`) requires non-empty `content`.".into(),
                ));
            }
            mapped.insert("body".into(), args["content"].clone());
            let mapped = Value::Object(mapped);
            spoken(paths, "doc_edit", &mapped, "body", |a| append_doc(paths, a))
        }
        "rewrite" => {
            if body(args, "content").is_none() {
                return Err(Refused::Tool(
                    "`doc_edit` (`mode: \"rewrite\"`) requires `content`.".into(),
                ));
            }
            mapped.insert("body".into(), args["content"].clone());
            let mapped = Value::Object(mapped);
            spoken(paths, "doc_edit", &mapped, "body", |a| write_doc(paths, a))
        }
        "compact" => {
            if body(args, "content").is_none() {
                return Err(Refused::Tool(
                    "`doc_edit` (`mode: \"compact\"`) requires `content`.".into(),
                ));
            }
            mapped.insert("body".into(), args["content"].clone());
            mapped.insert("compact".into(), json!(true));
            let mapped = Value::Object(mapped);
            spoken(paths, "doc_edit", &mapped, "body", |a| write_doc(paths, a))
        }
        "digest_task_notes" => {
            if body(args, "content").is_none() {
                return Err(Refused::Tool(
                    "`doc_edit` (`mode: \"digest_task_notes\"`) requires `content`.".into(),
                ));
            }
            mapped.insert("body".into(), args["content"].clone());
            mapped.insert("replace".into(), json!(true));
            let mapped = Value::Object(mapped);
            spoken(paths, "doc_edit", &mapped, "body", |a| append_doc(paths, a))
        }
        "restore" => restore_doc(paths, &Value::Object(mapped)),
        _ => unreachable!(),
    }
}

pub(super) fn doc_edit_table(paths: &Paths, args: &Value) -> Result<Value, Refused> {
    let action = require_enum(
        args,
        "action",
        &[
            "set",
            "add_row",
            "remove_row",
            "sort",
            "set_type",
            "rename_column",
            "add_column",
            "remove_column",
        ],
    )?;
    let internal = match action {
        "add_row" => "add",
        "remove_row" => "remove",
        "set_type" => "type",
        "rename_column" => "rename",
        other => other,
    };
    let mut mapped = map_without(args, &["action"]);
    mapped.insert("do".into(), json!(internal));
    edit_table(paths, &Value::Object(mapped))
}

pub(super) fn doc_organize(paths: &Paths, args: &Value) -> Result<Value, Refused> {
    let action = require_enum(
        args,
        "action",
        &[
            "create_folder",
            "rename_folder",
            "move_folder",
            "file",
            "add_page",
            "remove_page",
            "reorder_pages",
            "link_translation",
            "unlink_translation",
        ],
    )?;
    match action {
        "rename_folder" => refoldering::rename_folder(paths, args),
        "move_folder" => refoldering::move_folder(paths, args),
        "create_folder" => {
            let mut mapped = map_without(args, &["action", "folder"]);
            if let Some(inside) = args.get("folder") {
                mapped.insert("inside".into(), inside.clone());
            }
            folder(paths, &Value::Object(mapped))
        }
        "file" => {
            let docs = strings(args, "docs")?;
            if docs.is_empty() {
                return Err(Refused::Tool(
                    "`action: \"file\"` requires `docs` with at least one document ID.".into(),
                ));
            }
            let mut mapped = map_without(args, &["action", "docs"]);
            mapped.insert("doc".into(), doc_arg(&docs));
            file_doc(paths, &Value::Object(mapped))
        }
        "add_page" => {
            let docs = strings(args, "docs")?;
            if docs.is_empty() || text(args, "parent").is_none() {
                return Err(Refused::Tool(
                    "`action: \"add_page\"` requires `docs` and `parent`.".into(),
                ));
            }
            if args.get("order").is_some() {
                return Err(Refused::Tool(
                    "`action: \"add_page\"` places page(s) and takes no `order`; use `action: \"reorder_pages\"`."
                        .into(),
                ));
            }
            let mut mapped = map_without(args, &["action", "docs", "parent", "position"]);
            mapped.insert("doc".into(), doc_arg(&docs));
            mapped.insert("page_of".into(), args["parent"].clone());
            if let Some(pos) = args.get("position") {
                mapped.insert("at".into(), pos.clone());
            }
            page_doc(paths, &Value::Object(mapped))
        }
        "remove_page" => {
            let docs = strings(args, "docs")?;
            if docs.is_empty() {
                return Err(Refused::Tool(
                    "`action: \"remove_page\"` requires `docs`.".into(),
                ));
            }
            if args.get("parent").is_some()
                || args.get("position").is_some()
                || args.get("after").is_some()
                || args.get("before").is_some()
                || args.get("order").is_some()
            {
                return Err(Refused::Tool(
                    "`action: \"remove_page\"` takes only `docs`; use `add_page` or `reorder_pages` for placement.".into(),
                ));
            }
            let mapped = json!({ "doc": doc_arg(&docs) });
            page_doc(paths, &mapped)
        }
        "reorder_pages" => {
            if text(args, "parent").is_none() || args.get("order").is_none() {
                return Err(Refused::Tool(
                    "`action: \"reorder_pages\"` requires `parent` and `order`.".into(),
                ));
            }
            if let Some(stray) = ["docs", "position", "after", "before"]
                .into_iter()
                .find(|k| args.get(*k).is_some())
            {
                return Err(Refused::Tool(format!(
                    "`action: \"reorder_pages\"` takes `parent` and `order`, not `{stray}`."
                )));
            }
            let mut mapped = map_without(args, &["action", "parent"]);
            mapped.insert("page_of".into(), args["parent"].clone());
            page_doc(paths, &Value::Object(mapped))
        }
        "link_translation" => {
            let docs = one_doc(args, "link_translation")?;
            let Some(parent) = text(args, "parent") else {
                return Err(Refused::Tool(
                    "`action: \"link_translation\"` requires `parent`.".into(),
                ));
            };
            let mut mapped = map_without(args, &["action", "docs", "parent"]);
            mapped.insert("doc".into(), json!(docs));
            mapped.insert("of".into(), json!(parent));
            tongue_doc(paths, &Value::Object(mapped))
        }
        "unlink_translation" => {
            let docs = one_doc(args, "unlink_translation")?;
            if args.get("parent").is_some() {
                return Err(Refused::Tool(
                    "`action: \"unlink_translation\"` takes no `parent`.".into(),
                ));
            }
            tongue_doc(paths, &json!({ "doc": docs }))
        }
        _ => unreachable!(),
    }
}

pub(super) fn doc_annotate(paths: &Paths, args: &Value) -> Result<Value, Refused> {
    let action = require_enum(
        args,
        "action",
        &["archive", "unarchive", "flag", "unflag", "summarize"],
    )?;
    match action {
        "unflag" => unflagging::unflag(paths, args),
        "archive" | "unarchive" => {
            let docs = strings(args, "docs")?;
            if docs.is_empty() {
                return Err(Refused::Tool(format!(
                    "`action: \"{action}\"` requires `docs` with at least one document ID."
                )));
            }
            let away = action == "archive";
            let target_folder = text(args, "folder");
            // Validate every target before committing any op so partial batch archiving cannot occur.
            {
                let (state, _) = opened(paths)?;
                for one in &docs {
                    check_archive(paths, &state, one, away, target_folder.as_deref())?;
                }
            }
            let mut answers = Vec::with_capacity(docs.len());
            for one in docs {
                let mut mapped = map_without(args, &["action", "docs"]);
                mapped.insert("doc".into(), json!(one));
                mapped.insert("archived".into(), json!(away));
                answers.push(archive_doc(paths, &Value::Object(mapped))?);
            }
            Ok(merge_answers(answers))
        }
        "flag" => {
            let docs = strings(args, "docs")?;
            if docs.is_empty() {
                return Err(Refused::Tool(
                    "`action: \"flag\"` requires `docs` with at least one document or idea ID."
                        .into(),
                ));
            }
            let mut mapped = map_without(args, &["action", "docs"]);
            mapped.insert("doc".into(), json!(docs));
            flag_doc(paths, &Value::Object(mapped))
        }
        "summarize" => {
            let doc = one_doc(args, "summarize")?;
            let mut mapped = map_without(args, &["action", "docs"]);
            mapped.insert("doc".into(), json!(doc));
            sum_up(paths, &Value::Object(mapped))
        }
        _ => unreachable!(),
    }
}

pub(super) fn file_transfer(paths: &Paths, args: &Value) -> Result<Value, Refused> {
    let action = require_enum(args, "action", &["attach", "import_doc", "export_doc"])?;
    match action {
        "attach" => attach(paths, &Value::Object(map_without(args, &["action"]))),
        "import_doc" => import_doc(paths, &Value::Object(map_without(args, &["action"]))),
        "export_doc" => {
            let Some(path) = args
                .get("path")
                .filter(|v| v.as_str().is_some_and(|s| !s.trim().is_empty()))
            else {
                return Err(Refused::Tool(
                    "`file_transfer` (`action: \"export_doc\"`) requires `path`, the destination folder."
                        .into(),
                ));
            };
            let mut mapped = map_without(args, &["action", "path"]);
            mapped.insert("into".into(), path.clone());
            export(paths, &Value::Object(mapped))
        }
        _ => unreachable!(),
    }
}

fn doc_arg(docs: &[String]) -> Value {
    match docs {
        [one] => json!(one),
        many => json!(many),
    }
}

fn one_doc(args: &Value, action: &str) -> Result<String, Refused> {
    let docs = strings(args, "docs")?;
    match docs.as_slice() {
        [one] => Ok(one.clone()),
        [] => Err(Refused::Tool(format!(
            "`action: \"{action}\"` requires `docs` with one document ID."
        ))),
        _ => Err(Refused::Tool(format!(
            "`action: \"{action}\"` operates on one document at a time in `docs`."
        ))),
    }
}
