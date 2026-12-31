use serde_json::{Value, json};
use tisty_core::api::documents::docs;
use tisty_core::api::links::brainstorm;
use tisty_core::model::Kept;
use tisty_core::{Paths, State};

use super::sheet;
use crate::mcp::kept::doc_names::doc_named;
use crate::mcp::kept::sights::{NO_SHEET_YET, kept_from_agents};

pub(in crate::mcp) fn glance(paths: &Paths, state: &State) -> Option<(String, Value)> {
    let Some((kept, body)) = sheet(paths, state) else {
        return (!kept_from_agents(state)).then(|| {
            (
                NO_SHEET_YET.to_string(),
                json!({ "doc": null, "ideas": 0, "marked": 0 }),
            )
        });
    };
    let waiting = brainstorm::ideas(&body);
    let marked = brainstorm::marked(kept, &body).len();
    let marks = match marked {
        0 => String::new(),
        n => format!(", {n} of them marked and waiting for the person"),
    };
    let named = doc_named(state, &kept.file);
    Some((
        match waiting {
            0 => format!(
                "The Ideas sheet, {named}, holds no idea now: new ones are jotted on it, as \
                 `workspace_help` (`kind: \"rules\"`, `topic: \"ideas\"`) says."
            ),
            _ => format!(
                "The Ideas sheet, {named}, holds {waiting} idea(s) not yet sorted{marks}: \
                 `workspace_help` (`kind: \"rules\"`, `topic: \"ideas\"`) says how to work them."
            ),
        },
        json!({
            "doc": kept.file,
            "title": docs::titled(&body),
            "ideas": waiting,
            "marked": marked,
        }),
    ))
}

pub(in crate::mcp) fn about_sheet(
    kept: &Kept,
    body: &str,
    into: &mut serde_json::Map<String, Value>,
) -> String {
    let marked = brainstorm::marked(kept, body);
    let mut said = format!(
        "This is the Ideas sheet: {} idea(s), oldest first, each a `> [!IDEA]` note headed by the \
         minute it came and its colour. An idea is named `{}#` and that heading. `workspace_help` \
         (`kind: \"rules\"`, `topic: \"ideas\"`) says how to sort them.",
        brainstorm::ideas(body),
        kept.file
    );
    if !marked.is_empty() {
        said.push_str(&format!(
            " Marked and waiting for the person: {}.",
            marked
                .iter()
                .map(|one| format!("«{}»", one.idea.text))
                .collect::<Vec<_>>()
                .join(", ")
        ));
        into.insert(
            "marked".into(),
            json!(
                marked
                    .iter()
                    .map(|one| json!({
                        "idea": one.idea.heading,
                        "reason": one.mark.reason,
                        "instead": one.mark.instead,
                        "said": one.mark.body,
                    }))
                    .collect::<Vec<_>>()
            ),
        );
    }
    into.insert("brainstorm".into(), json!(true));
    said
}
