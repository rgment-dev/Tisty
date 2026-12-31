use serde_json::{Value, json};
use tisty_core::State;
use tisty_core::api::tasks::view::Scope;
use tisty_core::model::Task;

use super::super::tally::what_to_try;
use super::due::due_window;
use super::sifting::Sifted;

const NOT_EVERY_WORD: &str =
    "No task or document holds every word, so these hold the most of them.";

// Short of every word, the answer says how many each hit still holds, or that the few it held were not enough.
pub(super) fn short_of_every_word(
    lines: &mut Vec<String>,
    whole: &mut Value,
    every_word: bool,
    at_least: Option<(usize, usize)>,
    under_half: Option<usize>,
) {
    if !every_word {
        whole["every_word"] = json!(false);
        lines.insert(
            0,
            match at_least {
                Some((least, of)) if of >= 3 => format!(
                    "{NOT_EVERY_WORD} Each holds at least {} of the {of}.",
                    least.min(of - 1)
                ),
                _ => NOT_EVERY_WORD.to_string(),
            },
        );
    }
    if let Some(of) = under_half {
        whole["under_half"] = json!(true);
        lines.push(format!(
            "Some hold a word or two, but fewer than half of the {of}: drop the words that are \
             not needed, or search them apart."
        ));
    }
}

pub(super) struct Page {
    pub(super) past: usize,
    pub(super) most: usize,
    pub(super) shown: (usize, usize),
    pub(super) of: (usize, usize),
}

// `after` skips tasks and documents alike, so each side says what is left and where an emptied one went.
pub(super) fn paged(lines: &mut Vec<String>, whole: &mut Value, page: Page) {
    let Page {
        past,
        most,
        shown: (tasks, docs),
        of: (all, papers_all),
    } = page;
    let next = past + most;
    let on = match (past + tasks < all, past + docs < papers_all) {
        (true, true) => Some(format!(
            "`after` {next} brings the next of the {all} tasks and {papers_all} documents."
        )),
        (true, false) => Some(format!(
            "`after` {next} brings the next of the {all} tasks."
        )),
        (false, true) => Some(format!(
            "`after` {next} brings the next of the {papers_all} documents."
        )),
        (false, false) => None,
    };
    if let Some(on) = on {
        lines.push(on.clone());
        whole["next"] = json!(on);
    }
    let behind = |shown: usize, of: usize, what: &str| {
        (past > 0 && shown == 0 && of > 0)
            .then(|| format!("The {of} {what} matching came on the pages before `after` {past}."))
    };
    if tasks > 0 || docs > 0 {
        lines.extend(behind(tasks, all, "task(s)"));
        lines.extend(behind(docs, papers_all, "document(s)"));
    } else if past > 0 && (all > 0 || papers_all > 0) {
        whole["past_end"] = json!(true);
        lines.push(format!(
            "Nothing past {past}: {all} task(s) and {papers_all} document(s) match, so `after` \
             goes below that."
        ));
    }
}

// What to try when nothing matched, and, asked what is due, how wide that window is.
pub(super) fn found_nothing(
    state: &State,
    sifted: &Sifted,
    scope: Scope,
    no_query: bool,
) -> Vec<(&'static str, String)> {
    let anywhere = |one: &&Task| !one.folded() && sifted.keeps(one, state);
    let beyond = no_query.then(|| state.tasks.values().filter(anywhere).count());
    let tried = what_to_try(state, scope, beyond, sifted.tag.as_deref());
    let window = sifted.due.map(|(how, _)| due_window(how));
    [("try", tried), ("window", window)]
        .into_iter()
        .filter_map(|(key, hint)| Some((key, hint?)))
        .collect()
}
