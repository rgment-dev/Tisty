use std::path::PathBuf;

use serde_json::Value;
use tisty_core::api::documents::docs;
use tisty_core::api::documents::tongues::TRANSLATION_KEY;
use tisty_core::api::syncing::agents::{self, Card};
use tisty_core::api::tasks::task_docs;
use tisty_core::event::Said;
use tisty_markdown::front::{self, Put};
use tisty_plugin::bridge::Method;
use tisty_plugin::calls::docs::DocAgreed;
use tisty_plugin::calls::filing::{DocsSetFields, FieldsOf, Header};
use tisty_plugin::calls::things::{FieldValue, Fields, Outcome, Settled, Thing};
use tisty_plugin::calls::{Fault, Refused, json, read};
use tisty_plugin::record::Installed;

use super::Asked;
use crate::plugins::asking::agents::header::heads_a_skill;
use crate::plugins::asking::writing::many::{self, Rewritten, Wanted};
use crate::plugins::asking::writing::{SHOWN_FIRST, Written, shown_first, told_to_agents};
use crate::plugins::door::pass;
use crate::plugins::kept::placed::seen::seen_among;
use crate::plugins::kept::undo::{Did, Done, offer};
use crate::to_window::wrote_in;

mod entries;
mod folders;
pub mod moving;

const OPENS: &str = "docs.organize";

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

fn not_a_plugins(name: &str) -> bool {
    NOT_A_PLUGINS
        .iter()
        .any(|one| name.eq_ignore_ascii_case(one))
}

pub fn answer(asked: &Asked<'_>) -> Result<Value, Fault> {
    match asked.door.name {
        "docs.setFields" => fields(asked),
        "docs.move" => moving::answer(asked),
        "docs.createFolder" => folders::answer(asked),
        "docs.removeEntries" => entries::answer(asked),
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
    let DocsSetFields { items, r#try, .. } = read(asked.args)?;
    let items: Vec<FieldsOf> = items.into_iter().collect();
    let only_try = r#try.0 == Some(true);
    let session = asked.app.state::<std::sync::Mutex<crate::Session>>();
    let all = match fielded(&session, asked.record, &items, only_try, asked.stopped) {
        Err(why) if only_try && asks_first(&why) => return tried(asked, &session),
        all => all?,
    };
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
    offer(asked.app, &asked.record.id, done, move |app| {
        let session = app.state::<std::sync::Mutex<crate::Session>>();
        for stirred in many::undone(&session, &changed)? {
            wrote_in(app, stirred);
        }
        Ok(())
    });
    let print = match only_try {
        true => None,
        false => many::print_of(&crate::held(&session), asked.record, &all),
    };
    Ok(json(&told(&all, print)?)?)
}

/// What the person would be asked, told to the plugin: the documents, and of the files only those in places it sees.
fn tried(asked: &Asked<'_>, session: &std::sync::Mutex<crate::Session>) -> Result<Value, Fault> {
    let method = Method::Next(asked.door);
    let pass = pass::let_in(asked.record.clone(), method)?;
    let foretold =
        crate::plugins::asking::agents::write::foretold(session, &pass, method, asked.args)?;
    let mut things = docs_told(foretold.docs.into_iter())?;
    things.extend(in_sight(
        (asked.app, asked.label, asked.record),
        &foretold.at,
    )?);
    Ok(json(&Settled {
        answer: Outcome::Done,
        things,
        print: None,
        review: None,
    })?)
}

fn asks_first(why: &Fault) -> bool {
    let reason = why.reason.as_ref();
    reason.is_some_and(|one| one.code == SHOWN_FIRST)
}

type Place<'a> = (&'a tauri::AppHandle, &'a str, &'a Installed);

fn in_sight((app, label, record): Place<'_>, at: &[PathBuf]) -> Result<Vec<Thing>, Fault> {
    seen_among(app, label, record, at)
        .into_iter()
        .map(|(place, file)| thing_of(serde_json::json!({ "place": place, "file": file })))
        .collect()
}

pub fn tries_new(method: Method, args: &Value) -> bool {
    method == Method::DocsCreate && args["try"] == true
}

/// A new document the person would be asked about, or that would be made right away, told with neither done.
pub fn tried_new(
    place: Place<'_>,
    args: &Value,
    went: Result<Written, Fault>,
) -> Result<Value, Fault> {
    use tauri::Manager;
    let (app, _, record) = place;
    let method = Method::DocsCreate;
    let at = match went {
        Err(why) if asks_first(&why) => {
            let session = app.state::<std::sync::Mutex<crate::Session>>();
            let pass = pass::let_in(record.clone(), method)?;
            crate::plugins::asking::agents::write::foretold(&session, &pass, method, args)?.at
        }
        went => went.map(|_| Vec::new())?,
    };
    let said = json(&DocAgreed {
        answer: Outcome::Done,
        id: String::new(),
        print: String::new(),
        things: in_sight(place, &at)?,
        entry: None,
        review: None,
    })?;
    Ok(crate::plugins::kept::promised::to(
        record.speaks_next(),
        method,
        said,
    ))
}

fn told(all: &[Rewritten], print: Option<String>) -> Result<Settled, Fault> {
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
    changed_with(was, asked, None)
}

/// A field an assistant is told of, by its name, and what it is to say.
pub type Tells<'a> = (&'a str, Option<&'a FieldValue>);

/// Puts in a document for an assistant what is told to it, when the person is shown it first.
pub type Telling<'a> = &'a dyn Fn(&str, Header, &[Tells<'_>]) -> Result<String, Fault>;

pub fn changed_with(
    was: &str,
    asked: &FieldsOf,
    telling: Option<Telling<'_>>,
) -> Result<String, Fault> {
    let for_agents = agents::claimed(was);
    let (before_it, mended) = (was, mended(was, asked));
    let was = mended.as_deref().unwrap_or(was);
    let under = || front::span(was).filter(|_| for_agents).map(|own| own.end);
    let at = match asked.header.0.unwrap_or_default() {
        Header::Document => 0,
        Header::Words => front::inner(was)
            .or_else(under)
            .ok_or_else(|| Fault::invalid("header"))?,
    };
    let (before, mut text) = (&was[..at], was[at..].to_owned());
    let mut tells: Vec<Tells<'_>> = Vec::new();
    for (name, said) in asked.fields.0.iter().flat_map(|all| &all.0) {
        if for_agents && told_to_agents(name) {
            tells.push((name, said.as_ref()));
            continue;
        }
        text = put_in(&text, name, said.as_ref(), for_agents)?;
    }
    let text = tagged(format!("{before}{text}"), asked)?;
    if !unread(was) && unread(&text) {
        return Err(Fault::invalid("fields"));
    }
    if said_of_it(was) != said_of_it(&text) {
        return Err(Refused::Unfit.into());
    }
    // What another program obeys goes out only as the person wrote it or read it, whatever the field.
    let obeyed = for_agents && (!tells.is_empty() || text != before_it);
    match telling {
        None if obeyed => Err(shown_first()),
        Some(put) if !tells.is_empty() => put(&text, asked.header.0.unwrap_or_default(), &tells),
        _ => Ok(text),
    }
}

/// The words of a skill with nothing blank around the line that opens their header, where that would leave it unread
/// or have another put on top.
fn mended(was: &str, asked: &FieldsOf) -> Option<String> {
    let mut named = asked.fields.0.iter().flat_map(|all| all.0.keys());
    let told = named.any(|name| told_to_agents(name));
    if asked.header.0 != Some(Header::Words) || (front::inner(was).is_some() && !told) {
        return None;
    }
    Card::of(was).filter(heads_a_skill)?;
    let (own, words) = was.split_at(front::span(was)?.end);
    let (opens, under) = past_blank(words).split_once('\n')?;
    let words = format!("{opens}\n{}", past_blank(under));
    front::span(&words).map(|_| format!("{own}{words}"))
}

fn past_blank(text: &str) -> &str {
    let blank = text.split_inclusive('\n');
    let blank = blank.take_while(|line| line.trim().is_empty());
    &text[blank.map(str::len).sum::<usize>()..]
}

fn put_in(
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
pub(super) fn with_fields(text: &str, fields: &Fields) -> Option<String> {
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
fn unread(text: &str) -> bool {
    front::fields(text).is_empty() && front::written(text).is_none_or(|all| !all.is_empty())
}

/// What the header says that is not a plugin's to change, as Tisty takes it now, the tags aside.
fn said_of_it(text: &str) -> Vec<front::Field> {
    let mut all = front::fields(text);
    all.retain(|one| not_a_plugins(&one.key) && !front::tagging(&one.key));
    all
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
    // Tags it cannot read are never written over.
    if unread(&text) {
        return Err(Refused::Unfit.into());
    }
    let worn = |text: &str| Said::of(text).tags.unwrap_or_default();
    let now = worn(&text);
    if add.iter().all(|one| now.contains(one)) && !remove.iter().any(|one| now.contains(one)) {
        return Ok(text);
    }
    let mut own = front::written(&text).unwrap_or_default();
    own.retain(|(one, _)| front::tagging(one));
    let own = own.iter().flat_map(|(_, put)| front::words(&put.values()));
    let mut own: Vec<String> = own.collect::<Vec<_>>();
    own.retain(|one| tisty_core::Tag::new(one).map_or(true, |tag| !remove.contains(&tag)));
    own.extend(
        add.iter()
            .filter(|one| !now.contains(one))
            .map(|one| one.as_str().to_owned()),
    );
    let put = (!own.is_empty()).then_some(Put::Several(own));
    let rest = |text: &str| {
        let mut all = front::written(text)?;
        all.retain(|(one, _)| !front::tagging(one));
        Some(all)
    };
    let others = rest(&text);
    let text = front::with_put(&text, front::tagging, "tags", put.as_ref());
    if rest(&text) != others {
        return Err(Refused::Unfit.into());
    }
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
