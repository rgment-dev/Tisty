use tisty_core::api::documents::tongues::TRANSLATION_KEY;
use tisty_core::api::syncing::agents::{self, Card};
use tisty_core::api::tasks::task_docs;
use tisty_core::event::Said;
use tisty_markdown::front::{self, Put};
use tisty_plugin::calls::filing::{FieldsOf, Header};
use tisty_plugin::calls::things::{FieldValue, Fields};
use tisty_plugin::calls::{Fault, Refused};

use super::{shown_first, told_to_agents};
use crate::plugins::asking::agents::header::heads_a_skill;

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

pub(crate) fn changed_in(was: &str, asked: &FieldsOf) -> Result<String, Fault> {
    changed_with(was, asked, None)
}

/// A field an assistant is told of, by its name, and what it is to say.
pub(crate) type Tells<'a> = (&'a str, Option<&'a FieldValue>);

/// Puts in a document for an assistant what is told to it, when the person is shown it first.
pub(crate) type Telling<'a> = &'a dyn Fn(&str, Header, &[Tells<'_>]) -> Result<String, Fault>;

pub(crate) fn changed_with(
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
