use std::path::PathBuf;

use serde_json::Value;
use tisty_core::api::documents::docs;
use tisty_plugin::bridge::Method;
use tisty_plugin::calls::docs::DocAgreed;
use tisty_plugin::calls::filing::{DocsSetFields, FieldsOf};
use tisty_plugin::calls::things::{Outcome, Settled, Thing};
use tisty_plugin::calls::{Fault, Refused, json, read};

use super::{entries, folders, moving};
use crate::plugins::Pass;
use crate::plugins::asking::called::Called;
use crate::plugins::asking::writing::fields::changed_in;
use crate::plugins::asking::writing::many::{self, Rewritten, Wanted};
use crate::plugins::asking::writing::moving::folder_told;
use crate::plugins::asking::writing::stood::Moved;
use crate::plugins::asking::writing::{SHOWN_FIRST, Written};
use crate::plugins::kept::found::doc_named;
use crate::plugins::kept::placed::seen::seen_among;
use crate::plugins::kept::undo::{Did, Done, offer};
use crate::to_window::{wrote_beyond, wrote_in};

pub(super) const OPENS: &str = "docs.organize";

pub fn answer(asked: &Called<'_>) -> Result<Value, Fault> {
    match asked.door.name {
        "docs.setFields" => fields(asked),
        "docs.move" => moving::answer(asked),
        "docs.createFolder" => folders::answer(asked),
        "docs.removeEntries" => entries::answer(asked),
        _ => Err(Refused::Unknown.into()),
    }
}

pub(super) fn thing_of(said: Value) -> Result<Thing, Fault> {
    serde_json::from_value(said).map_err(|_| Refused::Failed.into())
}

pub(super) fn docs_told(files: impl Iterator<Item = String>) -> Result<Vec<Thing>, Fault> {
    files
        .map(|file| thing_of(serde_json::json!({ "doc": file })))
        .collect()
}

fn fields(asked: &Called<'_>) -> Result<Value, Fault> {
    use tauri::Manager;
    let DocsSetFields { items, r#try, .. } = read(asked.args)?;
    let items: Vec<FieldsOf> = items.into_iter().collect();
    let only_try = r#try.0 == Some(true);
    let session = asked.app.state::<std::sync::Mutex<crate::Session>>();
    let (all, moved) = match fielded(&session, asked.pass, &items, only_try, asked.stopped) {
        Err(why) if only_try && asks_first(&why) => return tried(asked, &session),
        all => all?,
    };
    if only_try {
        return Ok(json(&told(&all, None)?)?);
    }
    let changed: Vec<Rewritten> = all.iter().filter(|one| one.changed()).cloned().collect();
    for one in &changed {
        wrote_in(asked.app, one.stirred());
    }
    if !moved.is_empty() {
        wrote_beyond(asked.app);
    }
    let went = {
        let now = crate::held(&session);
        let named = |file: &str| doc_named(&now.state, file).is_some_and(|one| moved.holds(one.id));
        done(&all, &named)
    };
    offer(asked.app, asked.pass.id(), went, move |app| {
        let session = app.state::<std::sync::Mutex<crate::Session>>();
        for stirred in many::undone(&session, &changed, &moved)? {
            wrote_in(app, stirred);
        }
        if !moved.is_empty() {
            wrote_beyond(app);
        }
        Ok(())
    });
    let print = many::print_of(&crate::held(&session), asked.pass, &all);
    Ok(json(&told(&all, print)?)?)
}

/// What the notice says: the words that changed, and then what went to another folder.
fn done(all: &[Rewritten], went: &dyn Fn(&str) -> bool) -> Vec<Done> {
    let told = |did, one: &Rewritten| Done::new(did, &docs::titled(&one.whole));
    let changed = all.iter().filter(|one| one.changed());
    let moved = all.iter().filter(|one| went(&one.file));
    let changed = changed.map(|one| told(Did::DocChanged, one));
    changed
        .chain(moved.map(|one| told(Did::DocMoved, one)))
        .collect()
}

/// What the person would be asked, told to the plugin: the documents, and of the files only those in places it sees.
fn tried(asked: &Called<'_>, session: &std::sync::Mutex<crate::Session>) -> Result<Value, Fault> {
    let method = Method::Next(asked.door);
    let foretold =
        crate::plugins::asking::agents::write::foretold(session, asked.pass, method, asked.args)?;
    let mut things = docs_told(foretold.docs.into_iter())?;
    things.extend(in_sight(
        (asked.app, asked.label, asked.pass),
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

type Place<'a> = (&'a tauri::AppHandle, &'a str, &'a Pass);

fn in_sight((app, label, pass): Place<'_>, at: &[PathBuf]) -> Result<Vec<Thing>, Fault> {
    seen_among(app, label, (pass.id(), &|id| pass.needs(id)), at)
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
    let (app, _, pass) = place;
    let method = Method::DocsCreate;
    let at = match went {
        Err(why) if asks_first(&why) => {
            let session = app.state::<std::sync::Mutex<crate::Session>>();
            crate::plugins::asking::agents::write::foretold(&session, pass, method, args)?.at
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
        pass.speaks_next(),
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
    pass: &Pass,
    items: &[FieldsOf],
    only_try: bool,
    stopped: &dyn Fn() -> bool,
) -> Result<(Vec<Rewritten>, Moved), Fault> {
    if items.is_empty() {
        return Err(Fault::invalid("items"));
    }
    let wanted: Vec<Wanted<'_>> = items
        .iter()
        .map(|one| Wanted {
            id: one.id.as_str(),
            print: one.print.0.as_deref(),
            into: folder_told(one.folder),
            make: Box::new(move |was| changed_in(was, one)),
        })
        .collect();
    many::rewritten(session, pass, OPENS, &wanted, only_try, stopped)
}

#[cfg(test)]
#[path = "answer_test.rs"]
pub(super) mod tests;
