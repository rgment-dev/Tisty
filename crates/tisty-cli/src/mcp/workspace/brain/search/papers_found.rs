use serde_json::{Value, json};
use tisty_core::State;
use tisty_core::api::documents::docs::Sighting;
use tisty_core::api::tasks::view;

use crate::mcp::documents::papers;
use crate::mcp::kept::doc_names::named_doc;
use crate::mcp::kept::placing;

pub(super) type Here = std::collections::HashMap<String, (bool, Option<String>, Option<String>)>;

pub(super) fn papers_here(
    state: &State,
    scope: view::Scope,
    within: Option<tisty_core::model::FolderId>,
    tag: Option<&str>,
) -> Here {
    let inside = |one: &tisty_core::model::Kept| {
        within.is_none_or(|at| {
            one.folder
                .is_some_and(|it| it == at || placing::beneath(state, it, at))
        })
    };
    let tagged = |one: &tisty_core::model::Kept| {
        tag.is_none_or(|want| one.tags.iter().any(|it| it.as_str().to_lowercase() == want))
    };
    state
        .papers()
        .filter(|one| state.doc_kept_by(scope, one) && inside(one) && tagged(one))
        .map(|one| {
            let marked = one
                .flagged
                .as_ref()
                .filter(|_| !state.held_away(one))
                .map(|how| {
                    papers::flagging::reason_said(
                        state,
                        how.reason.as_deref(),
                        how.instead.as_deref(),
                    )
                });
            (
                one.file.clone(),
                (
                    state.held_away(one),
                    one.page_of.and_then(|up| named_doc(state, up)),
                    marked,
                ),
            )
        })
        .collect()
}

pub(super) fn tagged_papers(state: &State, here: &Here, tagged: bool) -> Vec<Sighting> {
    if !tagged {
        return Vec::new();
    }
    let mut all: Vec<Sighting> = state
        .papers()
        .filter(|one| here.contains_key(&one.file))
        .map(|one| Sighting {
            id: one.file.clone(),
            title: one.title.clone().unwrap_or_default(),
            line: String::new(),
        })
        .collect();
    all.sort_by(|one, other| one.title.cmp(&other.title).then(one.id.cmp(&other.id)));
    all
}

// What was marked old waits for the person, so it comes after whatever still holds.
pub(super) fn papers_matching(
    seen: &[Sighting],
    here: &Here,
    past: usize,
    most: usize,
) -> (Vec<Value>, usize) {
    let mut seen: Vec<&Sighting> = seen
        .iter()
        .filter(|one| here.contains_key(&one.id))
        .collect();
    seen.sort_by_key(|one| here.get(&one.id).is_some_and(|(_, _, how)| how.is_some()));
    let all = seen.len();
    let shown = seen
        .into_iter()
        .skip(past)
        .take(most)
        .map(|one| {
            let (archived, page_of, marked) =
                here.get(&one.id).cloned().unwrap_or((false, None, None));
            let mut hit = json!({
                "doc": one.id,
                "title": one.title,
                "line": one.line,
                "page_of": page_of,
                "archived": archived,
                "flagged": marked.is_some(),
            });
            if let Some(how) = marked {
                hit["marked"] = json!(how);
            }
            hit
        })
        .collect();
    (shown, all)
}
