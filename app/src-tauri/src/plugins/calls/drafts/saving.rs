use std::cell::{Cell, RefCell};
use std::sync::PoisonError;

use serde_json::{Value, json as said};
use tisty_core::api::documents::docs;
use tisty_core::api::programs::held_drafts::{self, Base, By, Draft, Landing, To};
use tisty_plugin::calls::things::{Outcome, Settled};
use tisty_plugin::calls::{Fault, Lacks, Refused, read};

use super::{Desk, Did, Now, Saved, done, nothing, refused, waiting};
use crate::plugins::asking::writing::drafted::Said;
use crate::plugins::asking::writing::{Hand, HandAt};
use crate::plugins::kept::drafts::times;

impl Desk<'_> {
    pub(super) fn save(&self, name: &str) -> Result<Saved, Fault> {
        let _alone = self
            .kept
            .saves
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if let Ok((draft, _)) = self.found(name)
            && draft
                .sent
                .as_ref()
                .is_some_and(|sent| self.kept.reads(sent))
        {
            self.kept.landed(&draft, None);
        }
        if let Some(draft) = self.at_rest(name) {
            let now = self.now_of(&draft)?;
            self.may_save(&draft.to)?;
            let told = || self.kept.drafts.told_by(&self.kept.key, self.writer, name);
            let settled = match &draft.to {
                To::Doc { doc } => {
                    now.ok_or(Refused::Missing)?;
                    done(doc, told())?
                }
                To::Block { doc, .. } => done(doc, None)?,
                To::Entry { doc, entry } => {
                    now.ok_or(Refused::Missing)?;
                    self.done_in((doc, entry), told())?
                }
                To::Into { .. } | To::New { .. } => nothing(Outcome::Done),
            };
            return Ok(Saved { settled, did: None });
        }
        let (draft, now) = self.found(name)?;
        self.may_save(&draft.to)?;
        let draft = match (&draft.to, &now) {
            (To::Block { .. }, Some(now)) => {
                let now = self.with_twin(Base::of(now));
                let put = self
                    .kept
                    .drafts
                    .put_by(&self.kept.key, self.writer, name, &now);
                put.map_err(refused)?;
                self.kept
                    .drafts
                    .one(&self.kept.key, name)
                    .map_err(refused)?
            }
            _ => draft,
        };
        let saved = match &draft.to {
            To::Doc { doc } => self.in_doc(&draft, doc, now)?,
            To::Block { .. } => return self.in_block(&draft, now),
            // The rest of one that is there already goes in it, and not in another that says it all again.
            To::Into { .. } | To::New { .. } if draft.is_half_in() => {
                return Ok(Saved {
                    settled: waiting(),
                    did: None,
                });
            }
            To::Into { doc } => {
                let class = self.kept.class_of(doc).ok_or(Refused::Missing)?;
                self.anew(&draft, class, said!({ "doc": doc }))?
            }
            To::New {
                kind, title, note, ..
            } => {
                let mut asked = said!({ "kind": kind, "note": note });
                if let Some(title) = title {
                    asked["title"] = title.as_str().into();
                }
                self.anew(&draft, kind, asked)?
            }
            To::Entry { doc, entry } => {
                now.ok_or(Refused::Missing)?;
                self.in_entry(&draft, (doc, entry))?
            }
        };
        // Nobody goes on from what Tisty saves by itself.
        let print = saved.settled.print.as_deref();
        if let Some(print) = print.filter(|_| !self.writer.is_empty()) {
            self.kept
                .drafts
                .saved_by(&self.kept.key, self.writer, name, print);
        }
        Ok(saved)
    }

    /// With nothing of it to write: the page may not know that its place says those words already.
    pub(super) fn at_rest(&self, name: &str) -> Option<Draft> {
        let gone = matches!(
            self.kept.drafts.one(&self.kept.key, name),
            Err(held_drafts::Refused::Missing)
        );
        gone.then(|| self.kept.drafts.at_rest(&self.kept.key, name))
            .flatten()
    }

    pub(super) fn hand_of(&self, draft: &Draft) -> Hand {
        let By { hand, shown, .. } = &draft.by;
        let at = hand.clone().map(|kind| HandAt {
            kind,
            doc: shown.clone(),
        });
        Hand {
            chosen: at.as_ref().is_some_and(self.chosen),
            sheet: hand.clone(),
            doc: shown.clone(),
            captured: None,
            talked: draft.by.talks,
        }
    }

    pub(super) fn sending(
        &self,
        draft: &Draft,
        doc: &str,
        print: String,
        had: usize,
    ) -> Result<(), Fault> {
        self.kept.sending(draft, doc, print, had).map_err(refused)
    }

    pub(super) fn in_doc(&self, draft: &Draft, doc: &str, now: Now) -> Result<Saved, Fault> {
        let mut stays = None;
        let will = match held_drafts::landing(draft, now.as_deref()) {
            Landing::Takes(whole) => docs::print_of_text(&docs::settled(&whole)),
            _ => String::new(),
        };
        let read_so = self.kept.ever_read(doc, &will);
        // Looked up before the document is in hand; for another text than that one, what it was is not known.
        let had = |print: &str| usize::from(read_so || print != will);
        let written =
            self.docs()
                .written(doc, &self.hand_of(draft), |was| match held_drafts::landing(
                    draft,
                    Some(was),
                ) {
                    Landing::Takes(whole) => {
                        let whole = docs::settled(&whole);
                        if whole.trim().is_empty() {
                            return Err(Fault::invalid("text"));
                        }
                        let print = docs::print_of_text(&whole);
                        let had = had(&print);
                        self.sending(draft, doc, print, had)?;
                        Ok(whole)
                    }
                    Landing::There => {
                        self.sending(draft, doc, docs::print_of_text(was), 0)?;
                        stays = Some(done(doc, Some(docs::print_of_text(was)))?);
                        Err(Refused::Changed.into())
                    }
                    Landing::Waits | Landing::Lost => {
                        stays = Some(waiting());
                        Err(Refused::Changed.into())
                    }
                });
        if let Some(settled) = stays {
            if settled.answer == Outcome::Done {
                self.kept.landed(draft, None);
            }
            return Ok(Saved { settled, did: None });
        }
        let written = written?;
        self.kept.landed(draft, None);
        let print = written.said["print"].as_str().map(str::to_owned);
        Ok(Saved {
            settled: done(doc, print)?,
            did: Some(Did::Written(written)),
        })
    }

    fn in_entry(&self, draft: &Draft, of: (&str, &str)) -> Result<Saved, Fault> {
        // Where the plugin cannot rewrite the document by itself, an entry changes only by the hand of the person.
        if draft.by.hand.is_none() && self.docs().open(of.0).is_err() {
            self.docs().open_in_part(of.0)?;
            return Err(Refused::Lacks(Lacks::GESTURE).into());
        }
        let put = self.as_put(draft);
        let stays = Cell::new(None);
        let told = RefCell::new(None);
        let make = |one: &Said| match held_drafts::landing(&put, Some(&one.words)) {
            Landing::Takes(words) => Ok(words),
            Landing::There => {
                self.sending(draft, of.0, one.whole.clone(), 0)?;
                told.replace(Some(one.print.clone()));
                stays.set(Some(Outcome::Done));
                Err(Refused::Changed.into())
            }
            Landing::Waits | Landing::Lost => {
                stays.set(Some(Outcome::Waiting));
                Err(Refused::Changed.into())
            }
        };
        let tried = |one: &Said| match held_drafts::landing(&put, Some(&one.words)) {
            Landing::Takes(words) => Ok(words),
            _ => Err(Refused::Changed.into()),
        };
        let will = self.docs().entry_would_say(of, &tried);
        let will = will
            .map(|whole| docs::print_of_text(&whole))
            .unwrap_or_default();
        let read_so = self.kept.ever_read(of.0, &will);
        // Looked up before the document is in hand; for another text than that one, what it was is not known.
        let about = |whole: &str, entry: &str| {
            let print = docs::print_of_text(whole);
            let had = usize::from(read_so || print != will);
            self.sending(draft, of.0, print, had)?;
            told.replace(Some(entry.to_owned()));
            Ok(())
        };
        let written = self
            .docs()
            .entry_written(of, &self.hand_of(draft), &make, &about);
        let did = match stays.take() {
            Some(Outcome::Done) => None,
            Some(_) => {
                return Ok(Saved {
                    settled: waiting(),
                    did: None,
                });
            }
            None => Some(Did::Written(written?)),
        };
        // Not the one it goes by now: another may have written in it since, and the page never read that.
        let told = told.into_inner();
        self.kept.landed(draft, told.as_deref());
        Ok(Saved {
            settled: self.done_in(of, told)?,
            did,
        })
    }

    fn done_in(&self, (doc, entry): (&str, &str), print: Option<String>) -> Result<Settled, Fault> {
        let Some(said) = self.entry(doc, entry) else {
            return done(doc, print);
        };
        let thing = said!({ "doc": doc, "entry": said.id });
        let thing = serde_json::from_value(thing).map_err(|_| Refused::Failed)?;
        Ok(Settled {
            things: vec![thing],
            ..done(doc, print)?
        })
    }

    /// `asked` says where it goes, as docs.addEntry takes it.
    pub(super) fn anew(&self, draft: &Draft, kind: &str, mut asked: Value) -> Result<Saved, Fault> {
        asked["text"] = draft.text.as_str().into();
        // The document is not known until it is written, so what tells that it was is one more time that it says them.
        let written = self
            .docs()
            .added(&read(&asked)?, &self.hand_of(draft), &|doc, was| {
                let had = times(was, kind, &draft.text);
                self.sending(draft, doc, docs::print_of_text(was), had)
            })?;
        self.kept.landed(draft, None);
        let print = written.said["print"].as_str().map(str::to_owned);
        Ok(Saved {
            settled: done(&written.docs.concat(), print)?,
            did: Some(Did::Written(written)),
        })
    }
}
