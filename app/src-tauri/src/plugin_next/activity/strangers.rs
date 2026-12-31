use std::collections::{BTreeMap, BTreeSet};

use jiff::Timestamp;
use tisty_core::api::documents::docs::{self, print_of_text};
use tisty_core::api::documents::history::{self, named};
use tisty_core::api::documents::reached_since::as_it_went;
use tisty_core::api::syncing::agents::Card;
use tisty_core::event::DeviceId;
use tisty_core::model::{DocId, FolderId};
use tisty_core::{Event, Op, Paths, State};
use tisty_plugin::bridge::READ as DOCS;
use tisty_plugin::record::Installed;

use super::{READ, Whole};
use crate::answers::agents_sync::{read_in, tree_of};
use crate::answers::skill_meter;
use crate::plugins::door::reach::doc_within;

/// A document of Agents that was out of reach at some time of the last month. What ran or was read then under its name may have been it.
pub(super) struct Stranger {
    pub id: DocId,
    /// When it stopped being one, or `None` while it still is.
    pub until: Option<Timestamp>,
    /// What it was called all that time, or `None` when that cannot be told.
    pub names: Option<Names>,
}

#[derive(Default)]
pub(super) struct Names {
    pub hooks: BTreeSet<String>,
    pub skills: BTreeSet<String>,
}

pub(super) fn strangers(
    whole: &Whole,
    record: &Installed,
    me: &DeviceId,
    month: Timestamp,
) -> Vec<Stranger> {
    let Whole { log, state, paths } = whole;
    let hidden = hidden(log, record);
    let lately = hidden
        .into_iter()
        .filter(|(_, (_, until))| until.is_none_or(|until| until >= month));
    lately
        .map(|(id, (file, until))| Stranger {
            id,
            until,
            names: names(log, state, paths, (id, &file), month).map(|texts| called(&texts, me)),
        })
        .collect()
}

type Spans = BTreeMap<DocId, (String, Option<Timestamp>)>;

fn hidden(log: &[Event], record: &Installed) -> Spans {
    let docs: BTreeSet<DocId> = log
        .iter()
        .filter_map(|event| match event.op {
            Op::DocAdd { id, .. } => Some(id),
            _ => None,
        })
        .collect();
    let mut all = Spans::new();
    let mut tree: Option<BTreeSet<FolderId>> = None;
    let mut inside: BTreeSet<DocId> = BTreeSet::new();
    // All that ever hung from each, as it goes by it: also what was put away with it and comes back.
    let mut under: BTreeMap<DocId, BTreeSet<DocId>> = BTreeMap::new();
    as_it_went(log, &docs, |event, then| {
        let about = event.op.about_whom().filter(|id| docs.contains(id));
        if about.is_none() {
            let was = std::mem::replace(&mut tree, tree_of(then));
            // Nothing in Agents, nor what is above it, stands otherwise for a place that is not in it.
            let elsewhere = |at: &FolderId| {
                let here = [&was, &tree].into_iter().flatten();
                was.is_some() == tree.is_some() && !here.into_iter().any(|one| one.contains(at))
            };
            if event.op.about_a_place() && event.op.about_whom().as_ref().is_some_and(elsewhere) {
                return;
            }
        }
        let within = |id: &DocId| {
            let was = then.docs.get(id).zip(tree.as_ref());
            was.is_some_and(|(was, tree)| read_in(then, tree, was))
        };
        if let Some((id, was)) = about.and_then(|id| Some((id, then.docs.get(&id)?))) {
            for up in was.page_of.iter().chain(&was.hung_from) {
                under.entry(*up).or_default().insert(id);
            }
        }
        let looked: BTreeSet<DocId> = match about {
            Some(id) => with_all_under(id, &under),
            None => inside.iter().chain(then.docs.keys()).copied().collect(),
        };
        for id in looked {
            let is_in = within(&id);
            match is_in {
                true => inside.insert(id),
                false => inside.remove(&id),
            };
            let was = then.docs.get(&id).filter(|_| is_in);
            let reached = |was| {
                [DOCS, READ]
                    .iter()
                    .all(|one| doc_within(then, record, was, one))
            };
            match was.filter(|was| !reached(was)) {
                Some(was) => {
                    all.insert(id, (was.file.clone(), None));
                }
                None => {
                    if let Some((_, until @ None)) = all.get_mut(&id) {
                        *until = Some(event.timestamp);
                    }
                }
            }
        }
    });
    all
}

fn with_all_under(id: DocId, under: &BTreeMap<DocId, BTreeSet<DocId>>) -> BTreeSet<DocId> {
    let mut all = BTreeSet::new();
    let mut left = vec![id];
    while let Some(one) = left.pop() {
        if all.insert(one) {
            left.extend(under.get(&one).into_iter().flatten());
        }
    }
    all
}

/// All it said since `month`, or nothing when one of those texts is not to be had.
fn names(
    log: &[Event],
    state: &State,
    paths: &Paths,
    (id, file): (DocId, &str),
    month: Timestamp,
) -> Option<Vec<String>> {
    let now = match state.docs.contains_key(&id) {
        true => Some(docs::read(&paths.docs(), file).ok()?),
        false => None,
    };
    let print = now.as_deref().map(print_of_text);
    let writes = history::logged(log, id);
    if writes.is_empty() && now.is_none() {
        return None;
    }
    let lately = writes.iter().filter(|one| {
        one.replaced.is_none_or(|at| at >= month) && Some(&one.print) != print.as_ref()
    });
    let before =
        lately.map(|one| String::from_utf8(named::read(paths.data(), file, &one.print)?).ok());
    let mut all: Vec<String> = before.collect::<Option<_>>()?;
    all.extend(now);
    Some(all)
}

fn called(texts: &[String], me: &DeviceId) -> Names {
    let mut names = Names::default();
    for text in texts {
        let Some(card) = Card::of(text).filter(|card| super::kept_here(card, me)) else {
            continue;
        };
        names.skills.extend(skill_meter::called_in(&card, text));
        if card.trigger.is_some() {
            names.hooks.insert(card.name);
        }
    }
    names
}
