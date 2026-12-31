use serde_json::{Value, json};
use tisty_core::Paths;

use crate::mcp::kept::asked::text;
use crate::mcp::kept::doc_names::doc_named;
use crate::mcp::kept::laying_out::{destination, laid_out};
use crate::mcp::kept::mistaken::no_document_called;
use crate::mcp::kept::refused::Refused;
use crate::mcp::kept::sights::in_sight;
use crate::mcp::kept::store_opened::opened;
use crate::mcp::kept::telling::told;

pub(in crate::mcp) fn export_doc(paths: &Paths, args: &Value) -> Result<Value, Refused> {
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
