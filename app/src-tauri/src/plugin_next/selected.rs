use std::collections::{BTreeMap, BTreeSet};

use tisty_core::api::documents::selecting::{Computer, Pattern, Selection, Wanted, Ways};
use tisty_core::model::{DocId, Tag};
use tisty_plugin::calls::things::{ComputerOf, FieldValue, FieldWanted, Fields, Filter, Named};
use tisty_plugin::calls::{Fault, Refused};

/// The document a plugin names, or none when it is not there or the plugin does not reach it.
pub type Finds<'a> = &'a dyn Fn(&str) -> Option<DocId>;

/// What Tisty looks for when a plugin gives a filter. `at` names the argument in a refusal.
pub fn selection(asked: Filter, finds: Finds<'_>, at: &str) -> Result<Selection, Fault> {
    let wrong = || Fault::invalid(at);
    let parent = match &asked.parent.0 {
        Some(id) => Some(finds(id.as_str()).ok_or(Refused::Missing)?),
        None => None,
    };
    let tags = asked.tags.0.into_iter().flatten();
    let tags: Result<BTreeSet<Tag>, _> = tags.map(|one| Tag::new(one.as_str())).collect();
    let computers = asked.computers.0.into_iter().flatten();
    Ok(Selection {
        docs: BTreeSet::new(),
        folder: asked.folder.0.map(|one| one.0),
        parent,
        kinds: (asked.kinds.0.into_iter().flatten())
            .map(|one| one.into_string())
            .collect(),
        tags: tags.map_err(|_| wrong())?,
        computers: computers
            .map(|one| match one {
                ComputerOf::This => Computer::This,
                ComputerOf::Everyone => Computer::Everyone,
            })
            .collect(),
        fields: wanted(asked.fields.0).ok_or_else(wrong)?,
        head: wanted(asked.head.0).ok_or_else(wrong)?,
    })
}

fn wanted<const MOST: usize>(asked: Option<Named<FieldWanted, MOST>>) -> Option<Wanted> {
    let read = |one: &str| Pattern::read(one).ok();
    let each = asked.into_iter().flat_map(|all| all.0);
    let all: Option<BTreeMap<String, Ways>> = each
        .map(|(name, says)| {
            let ways = match says {
                FieldWanted::One(one) => Ways::One(read(one.as_str())?),
                FieldWanted::Any(all) => Ways::Any(
                    all.into_iter()
                        .map(|one| read(one.as_str()))
                        .collect::<Option<_>>()?,
                ),
            };
            Some((name, ways))
        })
        .collect();
    Wanted::try_from(all?).ok()
}

/// What some fields say, to the letter: a brace in them is a brace.
pub fn said(fields: Fields) -> Option<Wanted> {
    let read = |one: &str| Pattern::read(&one.replace('{', "{{").replace('}', "}}")).ok();
    let all: Option<BTreeMap<String, Ways>> = (fields.0.into_iter())
        .map(|(name, says)| {
            let ways = match says {
                FieldValue::Yes(yes) => Ways::One(read(&yes.to_string())?),
                FieldValue::Number(number) => Ways::One(read(&number.to_string())?),
                FieldValue::Words(words) => Ways::One(read(words.as_str())?),
                FieldValue::Several(all) => Ways::Any(
                    all.into_iter()
                        .map(|one| read(one.as_str()))
                        .collect::<Option<_>>()?,
                ),
            };
            Some((name, ways))
        })
        .collect();
    Wanted::try_from(all?).ok()
}
