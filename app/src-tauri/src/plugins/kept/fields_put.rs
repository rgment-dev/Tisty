use tisty_core::api::documents::tongues::TRANSLATION_KEY;
use tisty_core::api::syncing::agents;
use tisty_core::api::tasks::task_docs;
use tisty_markdown::front::{self, Put};
use tisty_plugin::calls::Fault;
use tisty_plugin::calls::things::{FieldValue, Fields};

use super::kinds::told_to_agents;

// These say what a document is, what it goes with or who may read it, and the tags have a way of their own.
const NOT_A_PLUGINS: [&str; 10] = [
    front::KIND,
    front::AGENT,
    "diary",
    "brainstorm",
    "view",
    task_docs::KEY,
    task_docs::WITH_KEY,
    TRANSLATION_KEY,
    "tags",
    "tag",
];

pub(crate) fn not_a_plugins(name: &str) -> bool {
    NOT_A_PLUGINS
        .iter()
        .any(|one| name.eq_ignore_ascii_case(one))
}

pub(crate) fn put_in(
    was: &str,
    name: &str,
    said: Option<&FieldValue>,
    for_agents: bool,
) -> Result<String, Fault> {
    if not_a_plugins(name) || (for_agents && told_to_agents(name)) {
        return Err(Fault::invalid(name));
    }
    let put = said.map(put_of);
    let named = |one: &str| one.trim_matches(['"', '\'']).eq_ignore_ascii_case(name);
    let mut wanted = front::written(was).ok_or_else(|| Fault::invalid("fields"))?;
    let text = front::with_put(was, named, name, put.as_ref());
    wanted.retain(|(one, _)| !named(one));
    wanted.extend(put.map(|put| (name.to_owned(), put)));
    // Whatever the header held, it says that one field anew and nothing else: no other lost, none taken from the words.
    match same_fields(front::written(&text), wanted) {
        true => Ok(text),
        false => Err(Fault::invalid(name)),
    }
}

/// What a document that says this says with them all, as docs.setFields would put them, or nothing when it does not take
/// one of them.
pub(crate) fn with_fields(text: &str, fields: &Fields) -> Option<String> {
    let for_agents = agents::claimed(text);
    let put = (fields.0.iter()).try_fold(text.to_owned(), |text, (name, said)| {
        put_in(&text, name, Some(said), for_agents)
    });
    put.ok().filter(|text| fields.0.is_empty() || !unread(text))
}

fn same_fields(is: Option<Vec<(String, Put)>>, mut wanted: Vec<(String, Put)>) -> bool {
    is.is_some_and(|mut is| {
        is.sort_by(|(one, _), (other, _)| one.cmp(other));
        wanted.sort_by(|(one, _), (other, _)| one.cmp(other));
        is == wanted
    })
}

/// Whether it has a header that Tisty takes nothing from, for being too long.
pub(crate) fn unread(text: &str) -> bool {
    front::fields(text).is_empty() && front::written(text).is_none_or(|all| !all.is_empty())
}

fn put_of(said: &FieldValue) -> Put {
    match said {
        FieldValue::Yes(yes) => Put::Bare(yes.to_string()),
        FieldValue::Number(number) => Put::Bare(number.to_string()),
        FieldValue::Words(words) => Put::Words(words.as_str().to_owned()),
        FieldValue::Several(all) => {
            let all = all.clone().into_iter();
            Put::Several(all.map(|one| one.as_str().to_owned()).collect())
        }
    }
}
