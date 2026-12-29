use serde_json::Value;
use tisty_core::api::documents::docs;
use tisty_core::event::Said;
use tisty_markdown::front::{self, Put};
use tisty_plugin::calls::filing::{DocsSetFields, FieldsOf, Header};
use tisty_plugin::calls::things::{FieldValue, Outcome, Settled, Thing};
use tisty_plugin::calls::{Fault, Refused, read};

use super::Asked;
use crate::plugin_bridge::json;
use crate::plugin_docs::many::{self, Rewritten, Wanted};
use crate::plugin_undo::{Did, Done, offer};
use crate::to_window::wrote_in;

mod folders;
mod moving;

const OPENS: &str = "docs.organize";

// These say what a document is or who may read it, and the tags have a way of their own.
const NOT_A_PLUGINS: [&str; 7] = [
    front::KIND,
    front::AGENT,
    "diary",
    "brainstorm",
    "view",
    "tags",
    "tag",
];

pub fn answer(asked: &Asked<'_>) -> Result<Value, Fault> {
    match asked.door.name {
        "docs.setFields" => fields(asked),
        "docs.move" => moving::answer(asked),
        "docs.createFolder" => folders::answer(asked),
        _ => Err(Refused::Unknown.into()),
    }
}

fn thing_of(said: Value) -> Result<Thing, Fault> {
    serde_json::from_value(said).map_err(|_| Refused::Failed.into())
}

fn docs_told(files: impl Iterator<Item = String>) -> Result<Vec<Thing>, Fault> {
    files
        .map(|file| thing_of(serde_json::json!({ "doc": file })))
        .collect()
}

fn fields(asked: &Asked<'_>) -> Result<Value, Fault> {
    use tauri::Manager;
    let DocsSetFields { items, r#try } = read(asked.args)?;
    let items: Vec<FieldsOf> = items.into_iter().collect();
    let only_try = r#try.0 == Some(true);
    let session = asked.app.state::<std::sync::Mutex<crate::Session>>();
    let all = fielded(&session, asked.record, &items, only_try, asked.stopped)?;
    let changed: Vec<Rewritten> = match only_try {
        true => Vec::new(),
        false => all.iter().filter(|one| one.changed()).cloned().collect(),
    };
    for one in &changed {
        wrote_in(asked.app, one.stirred());
    }
    let done = changed.iter();
    let done = done.map(|one| Done::new(Did::DocChanged, &docs::titled(&one.whole)));
    let done = done.collect();
    offer(asked.app, asked.record, done, move |app| {
        let session = app.state::<std::sync::Mutex<crate::Session>>();
        for stirred in many::undone(&session, &changed)? {
            wrote_in(app, stirred);
        }
        Ok(())
    });
    Ok(json(&told(&all, only_try)?)?)
}

fn told(all: &[Rewritten], only_try: bool) -> Result<Settled, Fault> {
    let print = match all {
        [one] if !only_try => Some(docs::print_of_text(&one.whole)),
        _ => None,
    };
    Ok(Settled {
        answer: Outcome::Done,
        things: docs_told(all.iter().map(|one| one.file.clone()))?,
        print,
        review: None,
    })
}

fn fielded(
    session: &std::sync::Mutex<crate::Session>,
    record: &tisty_plugin::record::Installed,
    items: &[FieldsOf],
    only_try: bool,
    stopped: &dyn Fn() -> bool,
) -> Result<Vec<Rewritten>, Fault> {
    if items.is_empty() {
        return Err(Fault::invalid("items"));
    }
    let wanted: Vec<Wanted<'_>> = items
        .iter()
        .map(|one| Wanted {
            id: one.id.as_str(),
            print: one.print.0.as_deref(),
            make: Box::new(move |was| changed_in(was, one)),
        })
        .collect();
    many::rewritten(session, record, OPENS, &wanted, only_try, stopped)
}

fn changed_in(was: &str, asked: &FieldsOf) -> Result<String, Fault> {
    let at = match asked.header.0.unwrap_or_default() {
        Header::Document => 0,
        Header::Words => front::inner(was).ok_or_else(|| Fault::invalid("header"))?,
    };
    let (before, mut text) = (&was[..at], was[at..].to_owned());
    for (name, said) in asked.fields.0.iter().flat_map(|all| &all.0) {
        if NOT_A_PLUGINS
            .iter()
            .any(|one| name.eq_ignore_ascii_case(one))
        {
            return Err(Fault::invalid(name));
        }
        let put = said.as_ref().map(put_of);
        let named = |one: &str| one.eq_ignore_ascii_case(name);
        text = front::with_put(&text, named, name, put.as_ref());
        // A value the reader takes for something else, or a header it no longer reads whole, is never left written.
        let reads = front::own_fields(&text, name)
            .into_iter()
            .find(|one| named(&one.key));
        if reads.map(|one| one.values) != put.as_ref().map(Put::values) {
            return Err(Fault::invalid(name));
        }
    }
    let text = format!("{before}{text}");
    let had = front::fields(was).len();
    if had > 0 && front::span(&text).is_some() && front::fields(&text).is_empty() {
        return Err(Fault::invalid("fields"));
    }
    tagged(text, asked)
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

fn tagged(text: String, asked: &FieldsOf) -> Result<String, Fault> {
    let read = |field: &str, all: &tisty_plugin::calls::Maybe<_>| -> Result<Vec<_>, Fault> {
        let all: Option<&tisty_plugin::calls::Few<_, 50>> = all.0.as_ref();
        let said = all.cloned().unwrap_or_default().into_iter();
        said.map(|one: tisty_plugin::calls::Line<100>| {
            tisty_core::Tag::new(one.as_str()).map_err(|_| Fault::invalid(field))
        })
        .collect()
    };
    let (add, remove) = (
        read("addTags", &asked.add_tags)?,
        read("removeTags", &asked.remove_tags)?,
    );
    if add.is_empty() && remove.is_empty() {
        return Ok(text);
    }
    if add.iter().any(|one| remove.contains(one)) {
        return Err(Fault::invalid("removeTags"));
    }
    let worn = |text: &str| Said::of(text).tags.unwrap_or_default();
    let now = worn(&text);
    let mut own: Vec<String> = front::tags(&text);
    own.retain(|one| tisty_core::Tag::new(one).map_or(true, |tag| !remove.contains(&tag)));
    own.extend(
        add.iter()
            .filter(|one| !now.contains(one))
            .map(|one| one.as_str().to_owned()),
    );
    let put = (!own.is_empty()).then_some(Put::Several(own));
    let text = front::with_put(&text, front::tagging, "tags", put.as_ref());
    let now = worn(&text);
    // One written among the words is the person's to take out.
    match (
        add.iter().all(|one| now.contains(one)),
        remove.iter().any(|one| now.contains(one)),
    ) {
        (false, _) => Err(Fault::invalid("addTags")),
        (_, true) => Err(Fault::invalid("removeTags")),
        _ => Ok(text),
    }
}

#[cfg(test)]
#[path = "filing_test.rs"]
mod tests;
