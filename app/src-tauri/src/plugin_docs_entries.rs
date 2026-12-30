use std::path::Path;
use std::sync::Mutex;

use serde_json::Value;
use tisty_core::api::documents::docs;
use tisty_core::api::documents::entries::{self, At, By, Changed, Unchanged};
use tisty_core::api::documents::policy;
#[cfg(tisty_flag = "plugin_api_next")]
use tisty_core::event::{Flag, Idea, Op};
use tisty_core::model::Kept;
use tisty_plugin::bridge::Method;
use tisty_plugin::calls::docs::{DocsDeleteEntry, DocsUpdateEntry};
use tisty_plugin::calls::{Fault, Lacks, read};
use tisty_plugin::record::Installed;

use super::{
    Asked, Change, Hand, Ideas, Keeps, PERMISSION, Refused, Written, body, refused, shown_as,
};
use crate::Session;
use crate::answers::laying::held_alone;
use crate::plugin_bridge::proposed::{Looked, asked_in_part};
use crate::plugin_bridge::{admitted, caught_up, doc_named};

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
    let said = Asked {
        session,
        record,
        opens: PERMISSION,
        hand,
        stopped,
    };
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
struct Of<'a> {
    id: &'a str,
    print: &'a str,
    entry: &'a str,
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
        let whose = self.whose(shown_as(change.class, &change.was));
        self.rewrite(&mut now, &alone, change, whose, keeps)
    }

    fn changing(
        &self,
        now: &Session,
        of: Of<'_>,
        make: impl FnOnce(&str, By, At) -> Result<String, Unchanged>,
    ) -> Result<Change, Fault> {
        if self.hand.sheet.is_none() {
            return Err(Refused::Lacks(Lacks::GESTURE).into());
        }
        let kept = doc_named(&now.state, of.id);
        if kept.is_none() && At::read(of.entry).is_none() {
            return Err(unnamed(of.entry));
        }
        let class = kept.map_or(policy::DOC, |kept| policy::class_unread(&now.state, kept));
        // The page of a year only holds its months.
        if class == policy::DIARY && kept.is_some_and(|kept| kept.page_of.is_none()) {
            return Err(Refused::Unfit.into());
        }
        self.judged(now, of.id, Ideas::InPlace, |was| {
            let by = By::of(class, was);
            let at = placed(now, kept, (was, by), of)?;
            make(was, by, at).map_err(|why| match why {
                Unchanged::Gone => Refused::Missing.into(),
                Unchanged::Breaks => Refused::Unfit.into(),
                Unchanged::Whole => Fault::invalid("keepNotes"),
                Unchanged::NotANote => Fault::invalid("text"),
            })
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

// Only a whole entry has notes to stay, and an id may name a piece.
fn without_words(was: &str, by: By, at: At) -> Result<String, Unchanged> {
    match at.piece {
        Some(_) => Err(Unchanged::Whole),
        None => entries::without_words(was, by, at.entry),
    }
}

/// Where that entry is, while what the plugin read of it still stands.
#[cfg_attr(not(tisty_flag = "plugin_api_next"), expect(unused_variables))]
fn placed(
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

#[cfg(tisty_flag = "plugin_api_next")]
fn unnamed(entry: &str) -> Fault {
    match entries::is_id(entry) {
        true => Refused::Missing.into(),
        false => Fault::invalid("entry"),
    }
}
#[cfg(not(tisty_flag = "plugin_api_next"))]
fn unnamed(_: &str) -> Fault {
    Fault::invalid("entry")
}

#[cfg(tisty_flag = "plugin_api_next")]
#[path = "plugin_docs_entries_next.rs"]
mod next;
