//! docs.list and docs.search as the next minor asks for them: only what meets a filter, and with what each header says.

use std::collections::{BTreeSet, HashMap};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use serde_json::Value;
use tisty_core::api::documents::selecting::{Selected, Selection, Sight};
use tisty_core::api::syncing::holes;
use tisty_core::model::{DocId, FolderId, Kept};
use tisty_core::text::{folded, terms};
use tisty_core::{DeviceId, Paths, State};
use tisty_plugin::bridge::Method;
use tisty_plugin::calls::docs::{ApartWhy, DocAbove, DocApart, DocListed, DocsList, DocsListed};
use tisty_plugin::calls::search::{DocFound, DocsSearch, FOUND, SoughtIn};
use tisty_plugin::calls::things::{FieldsRead, Filter};
use tisty_plugin::calls::{Fault, json, read};
use tisty_plugin::record::Installed;

use super::cards::doc_card;
use super::folders::folder_known;
use super::{Refused, fields, search};
use crate::plugin_next::selected::selection;
use crate::plugins::door::reach::doc_reached;
use crate::plugins::kept::found::{MOST_ITEMS, doc_named, folders_up};
use crate::{Session, held};

/// The answer to one that asks for what only the next minor gives, or nothing for any other call.
pub fn answered(
    session: &Mutex<Session>,
    record: &Installed,
    method: Method,
    args: &Value,
    stopped: &dyn Fn() -> bool,
) -> Option<Result<Value, Fault>> {
    if !matches!(method, Method::DocsList | Method::DocsSearch) {
        return None;
    }
    if !record.speaks_next() {
        return before(method, args);
    }
    let (state, paths, computer) = {
        let now = held(session);
        let computer = now.store.device().clone();
        (Arc::clone(&now.state), now.paths.clone(), computer)
    };
    let desk = Desk {
        state: &state,
        paths: &paths,
        computer: &computer,
        record,
        stopped,
    };
    let planned = match method {
        Method::DocsList => desk.listed(args),
        _ => desk.sought(args),
    };
    // What the documents say is read with the snapshot let go, as any other call reads it.
    drop(state);
    let said = planned.and_then(|planned| planned.read(&paths.docs(), stopped));
    Some(match stopped() {
        true => Err(Refused::Cancelled.into()),
        false => said,
    })
}

/// What is known of an answer before any document is opened.
enum Planned {
    Ready(Value),
    List { said: DocsListed, with_fields: bool },
    Search(Box<search::Asked>, search::Turn),
}

impl Planned {
    fn read(self, docs: &Path, stopped: &dyn Fn() -> bool) -> Result<Value, Fault> {
        match self {
            Self::Ready(said) => Ok(said),
            Self::List {
                mut said,
                with_fields,
            } => {
                for one in said.items.iter_mut().filter(|_| with_fields) {
                    if stopped() {
                        return Err(Refused::Cancelled.into());
                    }
                    (one.fields, one.words_fields) = headers(docs, &one.card.id);
                }
                Ok(json(&said)?)
            }
            // Its turn is held until the answer is made, whichever way this ends.
            Self::Search(asked, _turn) => Ok(search::found(&asked, docs, stopped)?),
        }
    }
}

/// A plugin made for 1.0 is refused what 1.0 did not take, and answered as it always was.
fn before(method: Method, args: &Value) -> Option<Result<Value, Fault>> {
    let newer: &[&str] = match method {
        Method::DocsList => &["every", "fields"],
        _ => &["in", "every"],
    };
    let named = newer.iter().find(|one| args.get(one).is_some())?;
    Some(Err(Fault::invalid(named)))
}

struct Desk<'a> {
    state: &'a State,
    paths: &'a Paths,
    computer: &'a DeviceId,
    record: &'a Installed,
    stopped: &'a dyn Fn() -> bool,
}

impl<'a> Desk<'a> {
    fn listed(&self, args: &Value) -> Result<Planned, Fault> {
        let DocsList {
            folder,
            every,
            fields: with_fields,
            after,
        } = read(args)?;
        let after: Option<DocId> = after
            .0
            .map(|one| one.as_str().parse().map_err(|_| Fault::invalid("after")))
            .transpose()?;
        let folder = folder.0.map(|one| one.0);
        if folder.is_some_and(|at| !self.sees(at)) {
            return Ok(Planned::Ready(json(&DocsListed {
                items: Vec::new(),
                next: None,
                apart: Vec::new(),
            })?));
        }
        let folder = folder.map(|at| at.to_string());
        let going = |kept: &Kept| {
            after.is_none_or(|at| kept.id > at)
                && folder
                    .as_ref()
                    .is_none_or(|at| folders_up(self.state, kept.folder).contains(at))
        };
        let selected = self.selected(every.0, &going)?;
        let mut all: Vec<(&Kept, Option<ApartWhy>)> = Vec::new();
        all.extend(selected.picked.iter().map(|one| (one.kept, None)));
        all.extend(
            selected
                .unread
                .iter()
                .map(|one| (*one, Some(ApartWhy::Unread))),
        );
        all.extend(
            selected
                .strange
                .iter()
                .map(|one| (*one, Some(ApartWhy::Strange))),
        );
        all.sort_by_key(|(kept, _)| kept.id);
        let more = all.len() > MOST_ITEMS;
        all.truncate(MOST_ITEMS);
        let next = all
            .last()
            .filter(|_| more)
            .map(|(kept, _)| kept.id.to_string());
        let mut said = DocsListed {
            items: Vec::with_capacity(all.len()),
            next,
            apart: Vec::new(),
        };
        let positions = self.positions();
        for (kept, why) in all {
            if let Some(why) = why {
                let id = kept.file.clone();
                said.apart.push(DocApart { id, why });
                continue;
            }
            said.items.push(DocListed {
                card: doc_card(self.state, self.record, kept),
                above: self.above(kept),
                position: positions.get(&kept.id).copied().unwrap_or_default(),
                fields: None,
                words_fields: None,
            });
        }
        Ok(Planned::List {
            said,
            with_fields: with_fields.0 == Some(true),
        })
    }

    /// Counted among what the plugin reaches alone: a gap, or the key itself, would tell of what it may not read.
    fn positions(&self) -> HashMap<DocId, usize> {
        let reached =
            |kept: &&Kept| !(self.stopped)() && doc_reached(self.state, self.record, kept);
        let mut all: Vec<&Kept> = self.state.papers().filter(reached).collect();
        all.sort_by(|one, other| (&one.order, one.id).cmp(&(&other.order, other.id)));
        let numbered = all.into_iter().enumerate();
        numbered.map(|(nth, kept)| (kept.id, nth)).collect()
    }

    fn sought(&self, args: &Value) -> Result<Planned, Fault> {
        let DocsSearch {
            query,
            limit,
            r#in,
            every,
        } = read(args)?;
        let most = limit.0.map_or(FOUND, |limit| limit.0);
        let picked = |every: Option<Box<Filter>>| -> Result<Vec<&'a Kept>, Fault> {
            let selected = self.selected(every, &|_| true)?;
            Ok(selected.picked.into_iter().map(|one| one.kept).collect())
        };
        if r#in.0.unwrap_or_default() == SoughtIn::Titles {
            let found = self.titled(picked(every.0)?, query.as_str());
            let said = search::first(most, found.into_iter(), |kept| DocFound {
                card: doc_card(self.state, self.record, kept),
                above: self.above(kept),
                line: None,
            });
            return Ok(Planned::Ready(json(&said)?));
        }
        let turn = search::turn(&self.record.id, Method::DocsSearch, Instant::now())?;
        let among: Option<BTreeSet<DocId>> = match every.0.is_some() {
            true => Some(picked(every.0)?.into_iter().map(|one| one.id).collect()),
            false => None,
        };
        let asked = search::asked_among(
            self.state,
            self.record,
            (query.into_string(), most),
            among.as_ref(),
            &|kept| self.above(kept),
            self.stopped,
        );
        Ok(Planned::Search(Box::new(asked), turn))
    }

    /// Those that meet the filter among what the plugin reaches. One that names what it cannot find lets nothing in.
    fn selected(
        &self,
        every: Option<Box<Filter>>,
        going: &dyn Fn(&Kept) -> bool,
    ) -> Result<Selected<'a>, Fault> {
        let reached = |kept: &Kept| doc_reached(self.state, self.record, kept);
        let finds = |id: &str| {
            let kept = doc_named(self.state, id).filter(|kept| reached(kept))?;
            Some(kept.id)
        };
        let judges = every.is_some();
        let within = every.as_ref().and_then(|one| one.folder.0.as_ref());
        if within.is_some_and(|at| !self.sees(at.0)) {
            return Ok(Selected::default());
        }
        let wanted = match every {
            Some(every) => match selection(*every, &finds, "every") {
                Err(fault) if fault.why == Refused::Missing => return Ok(Selected::default()),
                wanted => wanted?,
            },
            None => Selection::default(),
        };
        // The one whose pages are asked for is looked up too, wherever this page of the list begins.
        let reaches = |kept: &Kept| {
            !(self.stopped)() && (Some(kept.id) == wanted.parent || going(kept)) && reached(kept)
        };
        // Tisty's own index of the headers, asked for only when one is to be judged. Without it each is read from its file.
        let index = judges.then(|| Session::index_of(self.paths)).flatten();
        Ok(wanted.over(&Sight {
            state: self.state,
            root: &self.paths.docs(),
            cache: index.as_ref(),
            computer: self.computer,
            plugin: &self.record.id,
            reaches: &reaches,
        }))
    }

    /// Whether the plugin knows of that folder: one above those it reads is answered as one that is not there.
    fn sees(&self, at: FolderId) -> bool {
        folder_known(self.state, self.record, tisty_plugin::bridge::READ, at)
    }

    fn above(&self, kept: &Kept) -> Option<DocAbove> {
        let up = self.state.docs.get(&kept.page_of?)?;
        doc_reached(self.state, self.record, up).then(|| DocAbove {
            id: up.file.clone(),
            title: up.title.clone(),
            language: up.lang.clone(),
        })
    }

    /// Those whose title, or that of the document above, holds every word: the closest first, and then the last changed.
    fn titled(&self, among: Vec<&'a Kept>, query: &str) -> Vec<&'a Kept> {
        let words = terms(query);
        let whole = folded(query.trim());
        let mut found: Vec<(u8, &Kept)> = among
            .into_iter()
            .filter_map(|kept| {
                let own = folded(kept.title.as_deref().unwrap_or_default());
                let holds = |said: &str| words.iter().all(|word| said.contains(word.as_str()));
                let far = match () {
                    () if words.is_empty() || own == whole => 0,
                    () if own.starts_with(&whole) => 1,
                    () if holds(&own) => 2,
                    () => {
                        let up = self.above(kept)?.title?;
                        holds(&format!("{} {own}", folded(&up))).then_some(3)?
                    }
                };
                Some((far, kept))
            })
            .collect();
        found.sort_by(|(far, one), (other_far, other)| {
            (far, std::cmp::Reverse(one.wrote), one.id).cmp(&(
                other_far,
                std::cmp::Reverse(other.wrote),
                other.id,
            ))
        });
        found.into_iter().map(|(_, kept)| kept).collect()
    }
}

/// What both headers say, as docs.get tells it. One still in the cloud is not brought down for a list.
fn headers(docs: &Path, file: &str) -> (Option<FieldsRead>, Option<FieldsRead>) {
    use tisty_core::api::documents::docs as papers;
    let here = papers::resolve(docs, file).is_ok_and(|at| !holes::a_hole(&at));
    match here.then(|| papers::read(docs, file)) {
        Some(Ok(whole)) => (fields::of(&whole), fields::in_the_words(&whole)),
        _ => (None, None),
    }
}

#[cfg(test)]
#[path = "plugin_bridge_listing_test.rs"]
mod tests;
