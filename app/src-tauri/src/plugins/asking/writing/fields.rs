use tisty_core::api::syncing::agents::{self, Card};
use tisty_core::event::Said;
use tisty_markdown::front::{self, Put};
use tisty_plugin::calls::filing::{FieldsOf, Header};
use tisty_plugin::calls::things::FieldValue;
use tisty_plugin::calls::{Fault, Refused};

use super::shown_first;
use crate::plugins::asking::agents::header::heads_a_skill;
use crate::plugins::kept::fields_put::{not_a_plugins, put_in, unread};
use crate::plugins::kept::kinds::told_to_agents;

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

/// What the header says that is not a plugin's to change, as Tisty takes it now, the tags aside.
fn said_of_it(text: &str) -> Vec<front::Field> {
    let mut all = front::fields(text);
    all.retain(|one| not_a_plugins(&one.key) && !front::tagging(&one.key));
    all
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
