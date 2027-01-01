use std::sync::Mutex;

use serde_json::json;
use tisty_core::api::documents::entries::By;
use tisty_core::api::documents::kinds::{self, Mode};
use tisty_core::api::documents::policy;
use tisty_plugin::bridge::{Method, holds};
use tisty_plugin::calls::docs::DocsAddEntry;
use tisty_plugin::calls::{Fault, Refused};
use tisty_plugin::record::Installed;

pub use super::entries::drafted::{Make, Said, Sends, holds_none, said};
use super::{Asked, Hand, Ideas, PERMISSION, Written, class_reached_by, placed, plain};
use crate::Session;
use crate::plugins::door::prints::reads;
use crate::plugins::kept::found::caught_up;
use crate::plugins::kept::found::doc_named;

/// Those that open what is not there yet, the least first.
pub const ADDS: [&str; 2] = ["docs.add", PERMISSION];

const READ: &str = "docs.read";

/// What a plugin holds for the person, on its way to a document: judged as if the plugin wrote it now.
pub struct Drafted<'a> {
    pub session: &'a Mutex<Session>,
    pub record: &'a Installed,
    pub stopped: &'a dyn Fn() -> bool,
}

impl Drafted<'_> {
    fn asked<'a>(&'a self, hand: &'a Hand) -> Asked<'a> {
        Asked::of(self.session, self.record, hand, self.stopped)
    }

    /// What a document says now, when the plugin may write it whole.
    pub fn open(&self, id: &str) -> Result<String, Fault> {
        self.opened(id, Ideas::AsTheyAre)
    }

    /// Whether the plugin may change an entry of it.
    pub fn open_in_part(&self, id: &str) -> Result<(), Fault> {
        self.opened(id, Ideas::InPlace).map(drop)
    }

    fn opened(&self, id: &str, ideas: Ideas) -> Result<String, Fault> {
        may(self.record, &[PERMISSION])?;
        caught_up(self.session)?;
        let hand = Hand::default();
        let now = crate::held(self.session);
        let same = |was: &str| Ok(was.to_owned());
        let asked = self.asked(&hand);
        let was = asked.judged(&now, id, ideas, same)?.was;
        // What is held over words that are there is told against them, so it is only for who reads them.
        match reads(&now, self.record, id) {
            true => Ok(was),
            false if holds(self.record, READ) => Err(Refused::Missing.into()),
            false => Err(crate::plugin_bridge::lacks::of(self.record, READ).into()),
        }
    }

    pub fn written(
        &self,
        id: &str,
        hand: &Hand,
        make: impl FnOnce(&str) -> Result<String, Fault>,
    ) -> Result<Written, Fault> {
        may(self.record, &[PERMISSION])?;
        caught_up(self.session)?;
        let written = self.asked(hand).changed(id, |_, was| make(was))?;
        let _ = caught_up(self.session);
        Ok(written)
    }

    /// The same for one entry of it, found by its id once the document is in hand.
    pub fn entry_written(
        &self,
        of: (&str, &str),
        hand: &Hand,
        make: &Make<'_>,
        about: &Sends<'_>,
    ) -> Result<Written, Fault> {
        may(self.record, &[PERMISSION])?;
        caught_up(self.session)?;
        let written = self.asked(hand).put_drafted(of, make, about)?;
        let _ = caught_up(self.session);
        Ok(written)
    }

    pub fn entry_would_say(&self, of: (&str, &str), make: &Make<'_>) -> Option<String> {
        self.asked(&Hand::default()).would_say(of, make)
    }

    /// The permission a type of document would take a new entry by, or why it takes none from this plugin.
    pub fn takes(&self, kind: &str, title: bool, note: bool) -> Result<&'static str, Fault> {
        may(self.record, &ADDS)?;
        let declared = kinds::declared(kind).ok_or_else(|| Fault::invalid("kind"))?;
        match declared.write.mode {
            Mode::AppendDated => {}
            Mode::AppendEntries if note => return Err(Fault::invalid("note")),
            Mode::AppendEntries if !title => return Err(Fault::invalid("title")),
            Mode::AppendEntries => {}
            Mode::Free | Mode::None => return Err(Refused::Unfit.into()),
        }
        let now = crate::held(self.session);
        let opens = |one: &&'static str| {
            holds(self.record, one)
                && class_reached_by(&now.state, self.record, declared.kind.as_str(), one)
        };
        ADDS.into_iter()
            .find(opens)
            .ok_or_else(|| Refused::Missing.into())
    }

    /// The permission that very document would take a new entry by.
    pub fn takes_into(&self, doc: &str) -> Result<&'static str, Fault> {
        may(self.record, &ADDS)?;
        caught_up(self.session)?;
        let method = Method::DocsAddEntry;
        let opens = placed::opens(self.session, self.record, method, &json!({ "doc": doc }));
        let hand = Hand::default();
        let asked = Asked {
            opens,
            ..self.asked(&hand)
        };
        let now = crate::held(self.session);
        let class = doc_named(&now.state, doc)
            .map_or(policy::DOC, |kept| policy::class_unread(&now.state, kept));
        let same = |was: &str| match By::of(class, was) {
            By::Notes => Ok(was.to_owned()),
            // A day opens by its date alone, and a section by a heading, which a draft does not carry.
            By::Days | By::Headings => Err(Refused::Unfit.into()),
        };
        asked.judged(&now, doc, Ideas::Arriving, same)?;
        Ok(opens)
    }

    pub fn added(
        &self,
        asked: &DocsAddEntry,
        hand: &Hand,
        about: &dyn Fn(&str, &str) -> Result<(), Fault>,
    ) -> Result<Written, Fault> {
        caught_up(self.session)?;
        let opens = match (&asked.kind.0, &asked.doc.0) {
            (Some(kind), None) => self.takes(kind.as_str(), asked.title.0.is_some(), asked.note)?,
            (None, Some(doc)) => self.takes_into(doc.as_str())?,
            _ => return Err(Fault::invalid("kind")),
        };
        let said = Asked {
            opens,
            about: Some(about),
            ..self.asked(hand)
        };
        let written = said.added(asked)?;
        let _ = caught_up(self.session);
        Ok(written)
    }
}

pub fn may(record: &Installed, any: &[&'static str]) -> Result<(), Fault> {
    match any.iter().any(|one| holds(record, one)) {
        true => Ok(()),
        false => Err(crate::plugin_bridge::lacks::of(record, any[0]).into()),
    }
}

/// Why the window's own way of writing a block refused, as a plugin hears it.
pub fn kept_shut(why: crate::Refusal) -> Fault {
    super::refused(why)
}

/// Whether a document takes these words at all, asked before they are held and not once they are to be saved.
pub fn sayable(text: &str) -> bool {
    plain(text)
}
