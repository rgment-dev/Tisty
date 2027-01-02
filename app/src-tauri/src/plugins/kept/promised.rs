use serde_json::Value;
use tisty_plugin::bridge::Method;
use tisty_plugin::calls::Fault;

/// A plugin made for 1.0 is refused what 1.0 did not take.
pub fn taken(speaks_next: bool, method: Method, args: &Value) -> Result<(), Fault> {
    let newer: &[&str] = match method {
        Method::DocsCreate => &["items", "leaveTaken", "try"],
        Method::TasksCreate => &["priority", "tags", "reminders"],
        Method::TasksList | Method::TasksSearch | Method::LinksGetNetwork => &["every"],
        Method::StoreGet | Method::StoreDelete => &["of"],
        Method::StoreSet => &["of", "sync"],
        Method::StoreList => &["of", "synced"],
        Method::TreeShow if asks_for_docs(args) => &["folder", "rows"],
        Method::TreeShow => &["folder"],
        Method::UiSetItems if names_folders(args) => &["items"],
        _ => &[],
    };
    let named = newer.iter().find(|one| args.get(one).is_some());
    match named.filter(|_| !speaks_next) {
        Some(named) => Err(Fault::invalid(named)),
        None => Ok(()),
    }
}

/// What a plugin made for 1.0 is told, with nothing that came later.
pub fn to(speaks_next: bool, method: Method, mut said: Value) -> Value {
    if speaks_next {
        return said;
    }
    match method {
        Method::DocsGet => {
            without(&mut said, &["by", "fields", "wordsFields"]);
            for idea in each(&mut said, "ideasFlagged") {
                without(&mut idea["mark"]["instead"], &["title", "gone"]);
            }
        }
        Method::DocsListEntries => {
            for entry in each(&mut said, "items") {
                without(entry, &["print"]);
                for piece in each(entry, "pieces") {
                    without(piece, &["print", "title", "hue", "mark"]);
                }
            }
        }
        Method::DocsDraw => without(&mut said, &["print"]),
        Method::DocsListFolders => {
            for folder in each(&mut said, "items") {
                without(folder, &["shown", "computer"]);
            }
        }
        Method::TasksGet => without(&mut said, &["reminders", "references"]),
        Method::TasksListRecords => {
            for one in each(&mut said, "items") {
                without(one, &["type"]);
            }
        }
        Method::LinksGetCard => without(&mut said, &["relations"]),
        Method::NetworkFetch => without(&mut said, &["content", "next", "veiled"]),
        Method::DocsList => {
            for one in each(&mut said, "items") {
                without(one, &["by"]);
            }
        }
        Method::DocsSearch => {
            for one in each(&mut said, "items") {
                without(one, &["above", "by"]);
            }
        }
        Method::DocsListBlocks => {
            for one in each(&mut said, "items") {
                without(&mut one["doc"], &["by"]);
            }
        }
        Method::DocsUpdate
        | Method::DocsAddEntry
        | Method::DocsUnflag
        | Method::DocsUpdateEntry => without(&mut said, &["entry"]),
        Method::DocsAppend | Method::DocsCreate => {
            without(&mut said, &["answer", "entry", "review", "things"])
        }
        Method::DocsMoveEntry => without(&mut said, &["entry", "print"]),
        _ => {}
    }
    said
}

fn asks_for_docs(holder: &Value) -> bool {
    let rows = holder.get("rows").and_then(Value::as_array);
    let mut rows = rows.into_iter().flatten();
    rows.any(|row| row["kind"] == "docs" || asks_for_docs(row))
}

fn names_folders(args: &Value) -> bool {
    let items = args["items"].as_array();
    let mut items = items.into_iter().flatten();
    items.any(|one| one.get("folders").is_some())
}

fn each<'a>(said: &'a mut Value, name: &str) -> impl Iterator<Item = &'a mut Value> {
    let all = said.get_mut(name).and_then(Value::as_array_mut);
    all.into_iter().flatten()
}

fn without(said: &mut Value, names: &[&str]) {
    if let Some(said) = said.as_object_mut() {
        said.retain(|name, _| !names.contains(&name.as_str()));
    }
}
