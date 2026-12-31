use serde_json::{Value, json};
use tisty_core::Paths;
use tisty_core::api::syncing::agents;

use super::super::reachable_or;
use super::{in_sight, laid_out};
use crate::mcp::asked::text;
use crate::mcp::jsonrpc::told;
use crate::mcp::mistaken::no_document_called;
use crate::mcp::{Refused, doc_named, note_files, opened};

pub(in crate::mcp) fn export_doc(paths: &Paths, args: &Value) -> Result<Value, Refused> {
    if let Some(task) = text(args, "task") {
        if text(args, "doc").is_some() {
            return Err(Refused::Tool(
                "exporting takes a `doc` or a `task`, not both: one folder is written for one of them."
                    .into(),
            ));
        }
        return note_files::export_task(paths, args, &task);
    }
    let Some(which) = text(args, "doc") else {
        return Err(Refused::Tool(
            "exporting needs the `doc` to take out, or a `task` to take out its page and the files on its notes."
                .into(),
        ));
    };
    let Some(said) = text(args, "into") else {
        return Err(Refused::Tool(
            "exporting needs a `path` folder on this machine to leave the files in.".into(),
        ));
    };
    let (state, _) = opened(paths)?;
    let Some(kept) = state.docs.values().find(|one| one.file == which) else {
        return Err(Refused::Missing(no_document_called(&state, &which)));
    };
    in_sight(&state, kept, &which)?;
    let into = destination(paths, &said)?;
    let (taken, pages) = laid_out(paths, &state, &which, kept, &into)?;

    Ok(told(
        format!(
            "Took {} out to {} — its cover, {} page(s) and {} file(s) beside them{}{}. Nothing here changed: an export is a copy.",
            doc_named(&state, &which),
            into.display(),
            pages.len(),
            taken.files,
            match taken.missed {
                0 => String::new(),
                many => format!(", and {many} page(s) could not be read, so they are not there"),
            },
            match taken.left.len() {
                0 => String::new(),
                many => format!(
                    ", and {many} file(s) it points at are not in the store, so they did not come along: {}",
                    taken.left.join(", ")
                ),
            }
        ),
        json!({
            "doc": which,
            "into": into.display().to_string(),
            "pages_out": pages.len(),
            "files": taken.files,
            "missed": taken.missed,
            "left_behind": taken.left,
            "pages": pages,
        }),
    ))
}

pub(in crate::mcp) fn destination(
    paths: &Paths,
    said: &str,
) -> Result<std::path::PathBuf, Refused> {
    let asked = std::path::Path::new(said);
    let into = reachable_or(paths, said, asked, "leave files")?;
    if !into.is_dir() {
        return Err(Refused::Tool(format!(
            "{said:?} is not a folder. Name one that exists, and the files are left inside it."
        )));
    }
    if agents::inside_an_assistant(&into) {
        return Err(Refused::Tool(format!(
            "{said:?} is inside an assistant's own folder, which only the Agents folder writes. \
             Name a folder outside it."
        )));
    }
    Ok(into)
}
