use std::path::Path;
use std::sync::Mutex;

use serde_json::Value;
use tisty_core::api::documents::docs;
use tisty_core::api::documents::entries::{self, At, By, Changed, Unchanged};
use tisty_core::api::documents::kinds::{self, Rewrite};
use tisty_core::api::documents::policy;
#[cfg(tisty_flag = "plugin_api_next")]
use tisty_core::event::{Flag, Idea, Op};
use tisty_core::model::Kept;
use tisty_plugin::bridge::Method;
use tisty_plugin::calls::docs::{DocsDeleteEntry, DocsUpdateEntry};
use tisty_plugin::calls::{Fault, Lacks, read};
use tisty_plugin::record::Installed;

use super::{Asked, Change, Hand, Ideas, Keeps, Refused, Written, body, refused, shown_as};
use crate::Session;
use crate::answers::laying::held_alone;
use crate::plugin_bridge::admitted;
use crate::plugins::asking::changed::{Looked, asked_in_part};
use crate::plugins::door::reach::doc_within;
use crate::plugins::kept::found::caught_up;
use crate::plugins::kept::found::doc_named;

/// The lines of an entry the person is asked to take out: nothing goes until `call` is made with their yes.
pub fn leaving(
    session: &Mutex<Session>,
    record: &Installed,
    args: &Value,
    hand: &Hand,
    stopped: &dyn Fn() -> bool,
) -> Result<Looked, Fault> {
    admitted(record, Method::DocsDeleteEntry)?;
    caught_up(session)?;
    let said = Asked::of(session, record, hand, stopped);
    said.shown(&read(args)?)
}

fn keeps_notes(asked: &DocsDeleteEntry) -> bool {
    asked.keep_notes.0 == Some(true)
}

fn whole_when_notes_stay(asked: &DocsDeleteEntry) -> Result<(), Fault> {
    let piece = At::read(asked.entry.as_str()).is_some_and(|at| at.piece.is_some());
    match keeps_notes(asked) && piece {
        true => Err(Fault::invalid("keepNotes")),
        false => Ok(()),
    }
}

/// The entry a call names, with what it must still say.
#[derive(Clone, Copy)]
pub(super) struct Of<'a> {
    pub id: &'a str,
    pub print: &'a str,
    pub entry: &'a str,
}

fn deleting(asked: &DocsDeleteEntry) -> Of<'_> {
    Of {
        id: asked.id.as_str(),
        print: &asked.print,
        entry: asked.entry.as_str(),
    }
}

impl Asked<'_> {
    pub(super) fn corrected(&self, asked: &DocsUpdateEntry) -> Result<Written, Fault> {
        let of = Of {
            id: asked.id.as_str(),
            print: &asked.print,
            entry: asked.entry.as_str(),
        };
        #[cfg(not(tisty_flag = "plugin_api_next"))]
        {
            let to = Changed {
                text: Some(body(&asked.text)?),
                ..Changed::default()
            };
            self.in_place(of, Keeps::AsAlways, |was, by, at| {
                entries::changed(was, by, at, &to)
            })
        }
        #[cfg(tisty_flag = "plugin_api_next")]
        self.changed_in_place(of, asked)
    }

    pub(super) fn deleted(&self, asked: &DocsDeleteEntry) -> Result<Written, Fault> {
        whole_when_notes_stay(asked)?;
        self.in_place(
            deleting(asked),
            Keeps::EveryOne,
            |was, by, at| match keeps_notes(asked) {
                true => without_words(was, by, at),
                false => entries::without(was, by, at),
            },
        )
    }

    fn in_place(
        &self,
        of: Of<'_>,
        keeps: Keeps,
        make: impl FnOnce(&str, By, At) -> Result<String, Unchanged>,
    ) -> Result<Written, Fault> {
        let (mut now, alone) = held_alone(self.session).map_err(refused)?;
        let change = self.changing(&now, of, make)?;
        let whose = self.whose(shown_as(change.class, &change.was), &change.file);
        self.rewrite(&mut now, &alone, change, whose, keeps)
    }

    fn changing(
        &self,
        now: &Session,
        of: Of<'_>,
        make: impl FnOnce(&str, By, At) -> Result<String, Unchanged>,
    ) -> Result<Change, Fault> {
        if self.hand.sheet.is_none() && !self.record.speaks_next() {
            return Err(Refused::Lacks(Lacks::GESTURE).into());
        }
        if At::read(of.entry).is_none() && !names_by_id(of.entry) {
            return Err(Fault::invalid("entry"));
        }
        self.changing_each(now, of.id, |was, by, kept| {
            let at = placed(now, kept, (was, by), of)?;
            make(was, by, at).map_err(unchanged)
        })
    }

    /// What it would say with its entries changed, each found by `make`, where they may be at all.
    pub(super) fn changing_each(
        &self,
        now: &Session,
        id: &str,
        make: impl FnOnce(&str, By, Option<&Kept>) -> Result<String, Fault>,
    ) -> Result<Change, Fault> {
        let kept = doc_named(&now.state, id)
            .filter(|kept| doc_within(&now.state, self.record, kept, self.opens));
        let class = kept.map_or(policy::DOC, |kept| policy::class_unread(&now.state, kept));
        // The page of a year only holds its months.
        if class == policy::DIARY && kept.is_some_and(|kept| kept.page_of.is_none()) {
            return Err(Refused::Unfit.into());
        }
        // docs.update changes the others without one.
        let by_hand = kinds::declared(class).is_some_and(|one| one.write.rewrite == Rewrite::No);
        if self.hand.sheet.is_none() && by_hand {
            return Err(Refused::Lacks(Lacks::GESTURE).into());
        }
        self.judged(now, id, Ideas::InPlace, |was| {
            make(was, By::of(class, was), kept)
        })
    }

    fn shown(&self, asked: &DocsDeleteEntry) -> Result<Looked, Fault> {
        whole_when_notes_stay(asked)?;
        let now = crate::held(self.session);
        let of = deleting(asked);
        let mut goes = String::new();
        self.changing(&now, of, |was, by, at| {
            if keeps_notes(asked) {
                let left = without_words(was, by, at)?;
                goes = entries::shown_words(was, by, at.entry)?;
                return Ok(left);
            }
            goes = entries::shown(was, by, at)?;
            entries::without(was, by, at)
        })?;
        let title = doc_named(&now.state, of.id).and_then(|kept| kept.title.clone());
        let sides = (Some(goes.as_bytes()), None);
        Ok(asked_in_part("", "strikes", Path::new(""), title, sides))
    }
}

fn unchanged(why: Unchanged) -> Fault {
    match why {
        Unchanged::Gone => Refused::Missing.into(),
        Unchanged::Breaks => Refused::Unfit.into(),
        Unchanged::Whole => Fault::invalid("keepNotes"),
        Unchanged::NotANote => Fault::invalid("text"),
    }
}

// Only a whole entry has notes to stay, and an id may name a piece.
fn without_words(was: &str, by: By, at: At) -> Result<String, Unchanged> {
    match at.piece {
        Some(_) => Err(Unchanged::Whole),
        None => entries::without_words(was, by, at.entry),
    }
}

/// Where that entry is, while what the plugin read of it still stands.
#[cfg_attr(not(tisty_flag = "plugin_api_next"), expect(unused_variables))]
pub(super) fn placed(
    now: &Session,
    kept: Option<&Kept>,
    (was, by): (&str, By),
    of: Of<'_>,
) -> Result<At, Fault> {
    let print = docs::print_of_text(was);
    if let Some(at) = At::read(of.entry) {
        return match print == of.print {
            true => Ok(at),
            false => Err(Fault::changed(print)),
        };
    }
    #[cfg(tisty_flag = "plugin_api_next")]
    if let Some(kept) = kept.filter(|_| entries::is_id(of.entry)) {
        let read = now.entries_as_they_are(kept, was, by);
        let found = read.found(of.entry).ok_or(Refused::Missing)?;
        return match of.print == found.print || of.print == print {
            true => Ok(found.at),
            false => Err(Fault::changed(found.print.clone())),
        };
    }
    Err(Fault::invalid("entry"))
}

pub(super) fn names_by_id(entry: &str) -> bool {
    cfg!(tisty_flag = "plugin_api_next") && entries::is_id(entry)
}

#[cfg(tisty_flag = "plugin_api_next")]
#[path = "plugin_docs_entries_drafted.rs"]
pub mod drafted;
#[cfg(tisty_flag = "plugin_api_next")]
#[path = "plugin_docs_entries_next.rs"]
mod next;
#[cfg(tisty_flag = "plugin_api_next")]
pub(super) use next::named;
