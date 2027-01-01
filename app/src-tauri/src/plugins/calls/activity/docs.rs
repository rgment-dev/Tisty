use std::collections::{BTreeMap, BTreeSet};

use jiff::Timestamp;
use tisty_core::api::documents::docs::print_of_text;
use tisty_core::api::documents::history::{self, named};
use tisty_core::api::documents::reached_since::as_they_went;
use tisty_core::api::mcp::hook_runs;
use tisty_core::api::syncing::agents::{self, Card, Kind};
use tisty_core::event::DeviceId;
use tisty_core::model::{DocId, Kept};
use tisty_core::{Event, State};
use tisty_plugin::bridge::{PRIVATE, holds};
use tisty_plugin::calls::activity::DeedKind;
use tisty_plugin::calls::{Fault, Refused};
use tisty_plugin::record::Installed;

use super::answer::{Looked, Whole};
use super::facts::{Fact, Facts, Hand, outside, told_from};
use super::window::Window;
use super::{DOCS, HISTORY, READ};
use crate::answers::papers::still_coming;
use crate::held;
use crate::plugin_bridge::lacks;
use crate::plugins::asking::versions as past;
use crate::plugins::door::reach::{doc_judged, doc_reached_by, doc_within};
use crate::plugins::kept::found::doc_named;
use crate::plugins::kept::why::told;

/// A document as it stands and the writes of it that are told.
pub(super) struct Doc<'a> {
    pub(super) kept: &'a Kept,
    /// `None` where it cannot be read now.
    pub(super) says: Option<&'a str>,
    pub(super) prints: &'a BTreeSet<String>,
    pub(super) writes: &'a [history::Logged],
    pub(super) since: Option<Timestamp>,
    /// How its history names its versions, or `None` where the plugin may not read it or what it says now.
    pub(super) past: Option<past::Doc>,
}

impl Doc<'_> {
    /// Its history tells neither who made nor when each of those it covers something of.
    pub(super) fn left(&self, print: &str) -> Option<String> {
        let called = self.past.as_ref()?.called(print, self.says?)?;
        (!called.hides).then_some(called.version)
    }

    /// The version whose name starts so, by the name its history has for it.
    pub(super) fn ran(&self, short: &str) -> Option<String> {
        let (past, now) = (self.past.as_ref()?, self.says?);
        let mut prints = self.writes.iter().map(|one| &one.print);
        let print = prints.find(|one| hook_runs::version_of(one).as_deref() == Some(short))?;
        // What it says now is kept nowhere apart, and is a version all the same.
        let called = match *print == print_of_text(now) {
            true => past.called_now(now),
            false => past.called(print, now)?,
        };
        Some(called.version)
    }
}

impl Looked<'_> {
    pub(super) fn of_a_doc(&self, id: &str, window: &Window) -> Result<Facts<'_>, Fault> {
        if !holds(self.record, DOCS) && !holds(self.record, PRIVATE) {
            return Err(lacks::of(self.record, DOCS).into());
        }
        let Whole { log, state, paths } = self.whole()?;
        let kept = doc_named(state, id)
            .filter(|kept| self.reaches_doc(state, kept))
            .ok_or(Refused::Missing)?;
        let since = doc_since(log, self.record, kept);
        let coming = || still_coming(self.session, &kept.file);
        // One not here yet, or that another program holds, still has what the log tells of it.
        let says = match tisty_session::reading::doc(&paths.docs(), &kept.file, coming) {
            Ok(says) => Some(says),
            Err(refused) => match told(refused) {
                fault if fault.why == Refused::Missing => return Err(fault),
                _ => None,
            },
        };
        let mut writes = history::logged(log, kept.id);
        let named = writes.iter().map(|one| one.print.clone());
        let prints = named.chain(says.as_deref().map(print_of_text)).collect();
        writes.retain(|one| told_from(since, one.wrote));
        // Where the names cannot be made, all the rest is told without them.
        let past = match self.reads_history(kept)? {
            true => {
                let now = held(self.session);
                let reaches =
                    |kept: &Kept, one: &str| doc_reached_by(&now.state, self.record, kept, one);
                past::Doc::of(&now, (&self.record.id, &reaches), kept, HISTORY).ok()
            }
            false => None,
        };
        let doc = Doc {
            kept,
            says: says.as_deref(),
            prints: &prints,
            writes: &writes,
            since,
            past,
        };
        let mut facts = self.written(&doc, window)?;
        let me = held(self.session).config.device_id.clone();
        let card = says.as_deref().and_then(Card::of);
        let card = card.filter(|card| agents::holds(state, kept) && kept_here(card, &me));
        if let Some(card) = card {
            self.going()?;
            match card.trigger {
                Some(_) => self.hooked(&doc, window, &mut facts)?,
                None if card.kind == Kind::Skill => self.called(&doc, &mut facts)?,
                None => {}
            }
        }
        Ok(facts)
    }

    pub(super) fn reaches_doc(&self, state: &State, kept: &Kept) -> bool {
        [DOCS, READ]
            .iter()
            .all(|one| doc_within(state, self.record, kept, one))
    }

    /// What a version said, while its text is kept.
    fn text_of(&self, kept: &Kept, print: &str) -> Option<String> {
        let paths = &self.seen.whole.get()?.paths;
        String::from_utf8(named::read(paths.data(), &kept.file, print)?).ok()
    }

    fn reads_history(&self, kept: &Kept) -> Result<bool, Fault> {
        let held = holds(self.record, HISTORY);
        Ok(held && doc_within(&self.whole()?.state, self.record, kept, HISTORY))
    }

    fn written(&self, doc: &Doc<'_>, window: &Window) -> Result<Facts<'_>, Fault> {
        let Doc {
            kept,
            says,
            writes,
            since,
            ..
        } = *doc;
        let state = &self.whole()?.state;
        let print = says.map(print_of_text);
        let mut counted: BTreeMap<&str, Option<u32>> = BTreeMap::new();
        if let (Some(print), Some(says)) = (&print, says) {
            counted.insert(print, Some(words_in(says)));
        }
        let today = window.day_of(self.now);
        let mut words = BTreeMap::new();
        let mut last: Option<&history::Logged> = None;
        let mut left = writes.iter().peekable();
        for day in window.days().take_while(|day| *day <= today) {
            while let Some(one) = left.next_if(|one| window.day_of(one.wrote) <= day) {
                last = Some(one);
            }
            // What it says now is what it can read, whoever wrote it and whether the log names it yet.
            let standing = match day == today && since.is_some() {
                true => print.as_deref(),
                false => last.map(|one| one.print.as_str()),
            };
            let Some(stood) = standing else {
                continue;
            };
            if !counted.contains_key(stood) {
                self.going()?;
            }
            let many = counted
                .entry(stood)
                .or_insert_with(|| self.text_of(kept, stood).map(|text| words_in(&text)));
            if let Some(many) = many {
                words.insert(day, *many);
            }
        }
        let all = writes
            .iter()
            .filter(|one| window.holds(one.wrote))
            .rev()
            .enumerate()
            .map(|(before, one)| {
                let by = match one.signed {
                    Some(_) => outside(),
                    None => self.made_by(state, Some(&one.device), one.via.as_deref()),
                };
                let version = match before < window.latest {
                    true => {
                        self.going()?;
                        doc.left(&one.print)
                    }
                    false => None,
                };
                Ok(Fact {
                    version,
                    ..Fact::of(one.wrote, DeedKind::Changed, Hand::Of(by))
                })
            })
            .collect::<Result<_, Fault>>()?;
        Ok(Facts {
            all,
            changed: since,
            words,
            ..Facts::default()
        })
    }
}

/// One kept for another computer neither runs nor is read on this one.
pub(super) fn kept_here(card: &Card, me: &DeviceId) -> bool {
    card.computer.as_ref().is_none_or(|one| one == me)
}

fn words_in(text: &str) -> u32 {
    let own = tisty_markdown::front::span(text).map_or(0, |at| at.end);
    u32::try_from(text[own..].split_whitespace().count()).unwrap_or(u32::MAX)
}

pub(super) fn doc_since(log: &[Event], record: &Installed, kept: &Kept) -> Option<Timestamp> {
    let above = kept.hung_from.iter().chain(&kept.page_of);
    let ids: BTreeSet<DocId> = above.copied().chain([kept.id]).collect();
    let mut since = None;
    as_they_went(log, &ids, |event, then| {
        let Some(was) = then.docs.get(&kept.id) else {
            return;
        };
        let within = |one| doc_judged(then, record, was, one, false);
        since = match within(DOCS) && within(READ) {
            true => since.or(Some(event.timestamp)),
            false => None,
        };
    });
    since
}
