use tisty_core::api::documents::entries::{self, By as Cut};
use tisty_core::api::documents::{docs, history, policy};
use tisty_core::api::programs::held_drafts::{self, Base, Draft, To};
use tisty_plugin::calls::drafts::{DraftFor, TheBlock};
use tisty_plugin::calls::things::Thing;
use tisty_plugin::calls::{Fault, Refused};

use super::{Blocks, Desk, HELD_BLOCKS, Now, is_over, opening};
use crate::held;
use crate::plugins::asking::writing::drafted::{self, Said};
use crate::plugins::kept::drafts::is_of;
use crate::plugins::kept::found::doc_named;

/// How many versions of a document are looked in for the entry a page read: it read it not long ago.
const LOOKED_BACK: usize = 40;

/// Where a draft goes, and what is there.
impl Desk<'_> {
    /// Where words are to go, judged as a write there, and what it says now.
    pub(super) fn place(&self, to: &DraftFor) -> Result<(To, Now), Fault> {
        match to {
            DraftFor::Of {
                of:
                    Thing::Doc {
                        doc,
                        entry: None,
                        version: None,
                    },
            } => {
                let doc = doc.as_str().to_owned();
                let now = self.docs().open(&doc)?;
                Ok((To::Doc { doc }, Some(now)))
            }
            DraftFor::Of {
                of:
                    Thing::Doc {
                        doc,
                        entry: Some(entry),
                        version: None,
                    },
            } => {
                let doc = doc.as_str().to_owned();
                self.docs().open_in_part(&doc)?;
                // By its place, it would take the words of another once one goes in or out.
                if !entries::is_id(entry.as_str()) {
                    return Err(Fault::invalid("to"));
                }
                if self.holds_none(&doc) {
                    return Err(Refused::Unfit.into());
                }
                let said = self.entry(&doc, entry.as_str()).ok_or(Refused::Missing)?;
                let entry = said.id;
                Ok((To::Entry { doc, entry }, Some(said.words)))
            }
            DraftFor::Of { .. } => Err(Fault::invalid("to")),
            DraftFor::Block {
                block: TheBlock::Open,
            } => {
                self.needs(&HELD_BLOCKS)?;
                let Blocks::Open(fenced) = &self.blocks else {
                    return Err(Refused::Missing.into());
                };
                let to = To::Block {
                    doc: fenced.paper.file.clone(),
                    language: fenced.language.clone(),
                    nth: fenced.place.nth,
                };
                // As the window knows it: what it says by now is weighed once it is saved.
                Ok((to, Some(fenced.was.clone())))
            }
            DraftFor::Into { doc } => {
                let doc = doc.as_str().to_owned();
                self.docs().takes_into(&doc)?;
                Ok((To::Into { doc }, None))
            }
            DraftFor::New { kind, title, note } => {
                self.docs().takes(kind.as_str(), title.is_some(), *note)?;
                let to = To::New {
                    kind: kind.as_str().to_owned(),
                    title: title.as_ref().map(|one| one.as_str().to_owned()),
                    note: *note,
                    fields: Default::default(),
                };
                Ok((to, None))
            }
        }
    }

    /// What the place of a draft says now, for a plugin that may still hold words for it. To any other it is not there.
    pub(super) fn now_of(&self, draft: &Draft) -> Result<Now, Fault> {
        let missing = || Fault::from(Refused::Missing);
        match &draft.to {
            To::Doc { doc } | To::Entry { doc, .. } | To::Into { doc } => {
                let opens = opening(&draft.to);
                self.needs(opens).map_err(|_| missing())?;
                let now = held(self.kept.session);
                let Some(kept) = doc_named(&now.state, doc) else {
                    return Ok(None);
                };
                let within = |one| self.pass.doc_within(&now.state, kept, one);
                let unread = is_over(&draft.to) && !self.pass.reads(&now.state, kept);
                if unread || !self.opened_by(opens, within) {
                    return Err(missing());
                }
                let root = now.paths.docs();
                let body = match docs::read(&root, doc) {
                    // One that cannot be read just now is still there, saying who knows what.
                    Err(why) if why.held_open() => return Ok(Some(String::new())),
                    body => body.ok(),
                };
                let To::Entry { entry, .. } = &draft.to else {
                    return Ok(body);
                };
                let said = body.and_then(|body| drafted::said(&now, kept, &body, entry));
                Ok(said.map(|one| one.words))
            }
            To::Block { doc, .. } => {
                self.needs(&HELD_BLOCKS).map_err(|_| missing())?;
                let body = self.kept.body(doc);
                let at = body
                    .as_ref()
                    .and_then(|body| held_drafts::block_at(draft, body));
                match &self.blocks {
                    Blocks::None => return Err(missing()),
                    Blocks::Open(open) if !is_of(open, &draft.to, body.as_deref(), at.as_ref()) => {
                        return Err(missing());
                    }
                    _ => {}
                }
                Ok(at.map(|one| one.says))
            }
            To::New {
                kind, title, note, ..
            } => self
                .docs()
                .takes(kind, title.is_some(), *note)
                .map(|_| None)
                .map_err(|_| missing()),
        }
    }

    pub(super) fn opened_by(
        &self,
        opens: &[&'static str],
        within: impl Fn(&'static str) -> bool,
    ) -> bool {
        let mut opens = opens.iter();
        opens.any(|one| self.pass.holds(one) && within(one))
    }

    /// What an entry says now, or none once it is gone.
    pub(super) fn entry(&self, doc: &str, entry: &str) -> Option<Said> {
        let now = held(self.kept.session);
        let kept = doc_named(&now.state, doc)?;
        let body = docs::read(&now.paths.docs(), doc).ok()?;
        drafted::said(&now, kept, &body, entry)
    }

    /// What the document said under that print, now or before: a page may have read it right before it changed.
    pub(super) fn said_then(&self, to: &To, print: &str, now: &str) -> Option<Base> {
        if let To::Entry { doc, entry } = to {
            let said = self.entry(doc, entry)?;
            let words = match said.print == print || said.whole == print {
                true => said.words,
                false => self.entry_said_then(doc, entry, print)?,
            };
            return Some(Base {
                print: print.to_owned(),
                ..Base::of(&words)
            });
        }
        let text = match docs::print_of_text(now) == print {
            true => now.to_owned(),
            false => {
                let To::Doc { doc } = to else {
                    return None;
                };
                let data = held(self.kept.session).paths.data().to_owned();
                history::read(&data, doc, print)?
            }
        };
        Some(Base {
            print: print.to_owned(),
            ..Base::of(&text)
        })
    }

    /// What an entry said under that print, its own or the one its document had.
    fn entry_said_then(&self, doc: &str, entry: &str, print: &str) -> Option<String> {
        let data = held(self.kept.session).paths.data().to_owned();
        if let Some(body) = history::read(&data, doc, print) {
            let now = held(self.kept.session);
            let kept = doc_named(&now.state, doc)?;
            return Some(drafted::said(&now, kept, &body, entry)?.words);
        }
        let class = {
            let now = held(self.kept.session);
            policy::class_unread(&now.state, doc_named(&now.state, doc)?).to_owned()
        };
        let all = history::versions(&data, doc).into_iter();
        let mut bodies = all
            .take(LOOKED_BACK)
            .filter_map(|one| history::read(&data, doc, &one.print));
        bodies.find_map(|body| {
            let by = Cut::of(&class, &body);
            entries::words(&body, by, entries::place_of(&body, by, print)?).ok()
        })
    }

    fn holds_none(&self, doc: &str) -> bool {
        let now = held(self.kept.session);
        doc_named(&now.state, doc).is_some_and(|kept| drafted::holds_none(&now, kept))
    }

    pub(super) fn is_one_entry(&self, one: &To, other: &To) -> bool {
        let (
            To::Entry { doc, entry },
            To::Entry {
                doc: of,
                entry: known,
            },
        ) = (one, other)
        else {
            return false;
        };
        let id = |entry: &str| self.entry(doc, entry).map(|one| one.id);
        doc == of && (entry == known || id(entry).is_some_and(|one| id(known) == Some(one)))
    }
}
