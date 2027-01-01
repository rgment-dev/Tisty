use jiff::Timestamp;
use tisty_core::api::documents::docs;
use tisty_core::api::programs::held_drafts::{self, Base, By, Draft, Holding, To, Twin};
use tisty_markdown::diagrams::{Seek, as_read, sought_in};
use tisty_plugin::calls::drafts::{DraftCard, DraftFor, DraftsHold, LONGEST_HELD, WhenClosed};
use tisty_plugin::calls::things::Thing;
use tisty_plugin::calls::{Fault, Refused};

use super::{Blocks, Desk, is_over, opening, refused};
use crate::held;
use crate::plugins::asking::writing::drafted::sayable;
use crate::plugins::kept::found::doc_named;

impl Desk<'_> {
    pub(super) fn hold(&self, asked: DraftsHold) -> Result<DraftCard, Fault> {
        let DraftsHold {
            draft,
            to,
            text,
            print,
            was,
            when_closed,
            whole,
        } = asked;
        if text.chars().count() > LONGEST_HELD {
            return Err(Refused::TooBig.into());
        }
        if !sayable(&text) {
            return Err(Fault::invalid("text"));
        }
        if print.0.is_some() && was.0.is_some() {
            return Err(Fault::invalid("was"));
        }
        let draft = draft.0.map(|one| one.into_string());
        let there = draft.as_deref();
        let there = there.and_then(|id| self.kept.drafts.one(&self.kept.key, id).ok());
        let aside = there.as_ref().is_some_and(|one| self.is_aside(one, &to));
        let (to, now) = match (self.place(&to), &there) {
            // What is typed as the document is locked or put away is held with the rest, and waits for it to come back.
            (Err(_), Some(there)) if aside => (there.to.clone(), None),
            // A name takes the words of its place along, so it is judged as those are.
            (placed, Some(there)) => {
                self.now_of(there)?;
                placed?
            }
            (placed, None) => placed?,
        };
        // An entry may be known by another of its ids since: it is the same place.
        let to = match &there {
            Some(there) if self.is_one_entry(&there.to, &to) => there.to.clone(),
            None if matches!(to, To::Entry { .. }) => {
                let known = self.kept.drafts.places(&self.kept.key).map_err(refused)?;
                let same = known.into_iter().find(|one| self.is_one_entry(one, &to));
                same.unwrap_or(to)
            }
            _ => to,
        };
        let over = was.0.as_deref().map(docs::print_of_text);
        let print = print.0.as_deref();
        if let Some(now) = now.as_deref().filter(|_| !matches!(to, To::Block { .. })) {
            let mut stands = vec![docs::print_of_text(now)];
            if let (To::Entry { doc, entry }, None) = (&to, &over) {
                let said = self.entry(doc, entry);
                stands = said.map_or(Vec::new(), |one| vec![one.print, one.whole]);
            }
            let over = over.as_deref().or(print);
            if let Some(over) = over.filter(|over| stands.iter().any(|one| one == over)) {
                self.kept
                    .drafts
                    .undone(&self.kept.key, self.writer, &to, over);
            }
        }
        let after = match (&to, &was.0) {
            (To::Doc { .. } | To::Entry { .. }, None) => {
                self.kept
                    .drafts
                    .after_landing(&self.kept.key, self.writer, &to, print)
            }
            _ => None,
        };
        let base = match (&was.0, print, &now) {
            // Of what is not there yet, nothing was there before.
            _ if to.is_new() => None,
            _ if after.is_some() => after.flatten(),
            (Some(was), _, _) => Some(Base::of(was)),
            (None, Some(print), Some(now)) => self.said_then(&to, print, now),
            (None, None, Some(now)) if matches!(to, To::Block { .. }) => Some(Base::of(now)),
            (None, None, Some(_)) if draft.is_none() => return Err(Fault::invalid("print")),
            _ => None,
        };
        let base = base.map(|base| self.with_twin(base));
        // What the page says was there may be words of its own that never got to the block.
        let there = |base: &&Base| now.as_deref().map(as_read) == Some(as_read(&base.text));
        let says = base.as_ref().filter(there);
        if let (Some(id), To::Block { .. }, None, Some(says)) = (&draft, &to, print, says) {
            let put = self
                .kept
                .drafts
                .put_by(&self.kept.key, self.writer, id, says);
            put.map_err(refused)?;
        }
        let said = Holding {
            draft: draft.as_deref(),
            to: &to,
            text: &text,
            print: print.or(over.as_deref()),
            base: base.as_ref(),
            closed: self.closing(&to, when_closed.0.unwrap_or_default()),
            whole,
            by: By {
                hand: self.hand.map(|at| at.kind.clone()),
                shown: self.hand.and_then(|at| at.doc.clone()),
                talks: self.pass.converses(),
            },
        };
        let held = self
            .kept
            .drafts
            .hold(&self.kept.key, self.writer, said, Timestamp::now())
            .map_err(refused)?;
        let now = match self.now_of(&held.draft) {
            Err(_) if aside => None,
            now => now?,
        };
        self.card(held.draft, now.as_deref())
    }

    /// What the page said, unless Tisty could not save it for this plugin: then the person decides.
    fn closing(&self, to: &To, said: WhenClosed) -> held_drafts::WhenClosed {
        match said {
            WhenClosed::Save if self.may_save(to).is_err() => held_drafts::WhenClosed::Ask,
            WhenClosed::Save => held_drafts::WhenClosed::Save,
            WhenClosed::Keep => held_drafts::WhenClosed::Keep,
            WhenClosed::Ask => held_drafts::WhenClosed::Ask,
        }
    }

    /// Whether the document of a draft is still one the plugin writes, only locked, put away or in the trash.
    fn is_aside(&self, there: &Draft, to: &DraftFor) -> bool {
        let of = match to {
            DraftFor::Of {
                of:
                    Thing::Doc {
                        doc,
                        entry,
                        version: None,
                    },
            } => (doc.as_str(), entry.as_ref().map(|one| one.as_str())),
            DraftFor::Into { doc } => (doc.as_str(), None),
            _ => return false,
        };
        let (file, same) = match (&there.to, to, of.1) {
            (To::Doc { doc }, DraftFor::Of { .. }, None)
            | (To::Into { doc }, DraftFor::Into { .. }, _) => (doc, true),
            (To::Entry { doc, .. }, DraftFor::Of { .. }, Some(entry)) => {
                let entry = entry.to_owned();
                let said = To::Entry {
                    doc: doc.clone(),
                    entry,
                };
                (doc, self.is_one_entry(&there.to, &said))
            }
            _ => return false,
        };
        let now = held(self.kept.session);
        let opens = opening(&there.to);
        let over = is_over(&there.to);
        of.0 == file
            && same
            && self.needs(opens).is_ok()
            && doc_named(&now.state, file).is_none_or(|kept| {
                let within = |one| self.pass.reached_then(&now.state, kept, one);
                (!over || within("docs.read")) && self.opened_by(opens, within)
            })
    }

    /// Which of the blocks that said the same is the one of the window, while it is the one written over.
    pub(super) fn with_twin(&self, base: Base) -> Base {
        let Blocks::Open(open) = &self.blocks else {
            return base;
        };
        if base.text != open.was {
            return base;
        }
        let all = sought_in(&open.knew, Seek::Fence(&open.language));
        let same = || all.iter().filter(|one| one.source == open.was);
        let nth = same().position(|one| one.at.start == open.place.at);
        let twin = nth.map(|nth| Twin {
            nth,
            of: same().count(),
            all: all.len(),
        });
        Base { twin, ..base }
    }
}
