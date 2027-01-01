use tisty_core::api::documents::docs;
use tisty_core::api::programs::held_drafts::{self, Draft, Landing, To};
use tisty_markdown::diagrams::{Place, Seek, sought_in};
use tisty_plugin::calls::{Fault, Refused};

use super::{Blocks, Desk, Did, Now, Saved, done, waiting};
use crate::held;
use crate::plugins::asking::writing::drafted::kept_shut;
use crate::plugins::kept::blocks::{Writing, put};
use crate::plugins::kept::found::doc_named;
use crate::viewing::known_block::is_doubtful;
use crate::viewing::{Fenced, Paper};

impl Desk<'_> {
    pub(super) fn in_block(&self, draft: &Draft, now: Now) -> Result<Saved, Fault> {
        let To::Block { doc, language, .. } = &draft.to else {
            return Err(Refused::Unfit.into());
        };
        let now = now.ok_or(Refused::Missing)?;
        let (fenced, sure) = self.fenced(draft, doc, language).ok_or(Refused::Missing)?;
        let words = match held_drafts::landing(draft, Some(&now)) {
            _ if fenced.was != now || !sure => {
                return Ok(Saved {
                    settled: waiting(),
                    did: None,
                });
            }
            Landing::Takes(words) => words,
            Landing::There => {
                let print = docs::print_of_text(&self.kept.body(doc).ok_or(Refused::Missing)?);
                self.sending(draft, doc, print, 0)?;
                self.kept.landed(draft, None);
                return Ok(Saved {
                    settled: done(doc, None)?,
                    did: None,
                });
            }
            Landing::Waits | Landing::Lost => {
                return Ok(Saved {
                    settled: waiting(),
                    did: None,
                });
            }
        };
        let unsent = std::cell::Cell::new(None);
        let about = |body: &str| {
            self.sending(draft, doc, docs::print_of_text(body), 1)
                .map_err(|fault| {
                    unsent.set(Some(fault));
                    crate::Refusal::of("unwritable")
                })
        };
        let was = fenced.was.clone();
        let drawn = fenced.language.clone();
        let told = self.pass.told(&fenced);
        let writing = Writing {
            fenced,
            now: &words,
            was,
            talks: draft.by.talks || self.pass.converses(),
            told,
            may: &|now| self.pass.writes_block(now, doc, &drawn),
            about: &about,
        };
        let put = put(self.kept.session, writing);
        if let Some(fault) = unsent.take() {
            return Err(fault);
        }
        let put = put.map_err(kept_shut)?;
        let settled = match put.says {
            Some(_) => waiting(),
            None => {
                self.kept.landed(draft, None);
                done(doc, None)?
            }
        };
        Ok(Saved {
            settled,
            did: Some(Did::Put(put)),
        })
    }

    /// The block as a window over it would know it, read anew.
    fn fenced(&self, draft: &Draft, doc: &str, language: &str) -> Option<(Fenced, bool)> {
        let body = self.kept.body(doc)?;
        let held_drafts::Block { nth, says, sure } = held_drafts::block_at(draft, &body)?;
        let seek = Seek::Fence(language);
        let at = sought_in(&body, seek).get(nth)?.at.start;
        let doubted = matches!(&self.blocks, Blocks::Open(open)
            if is_doubtful(&open.knew, open.place, &body, seek, &open.was));
        let paper = match &self.blocks {
            Blocks::Open(open) => open.paper.clone(),
            _ => {
                let now = held(self.kept.session);
                let kept = doc_named(&now.state, doc)?;
                Paper {
                    id: kept.id.to_string(),
                    file: doc.to_owned(),
                    title: kept.title.clone().unwrap_or_default(),
                    place: String::new(),
                }
            }
        };
        let fenced = Fenced {
            paper,
            place: Place { at, nth },
            was: says,
            knew: body.into(),
            language: language.to_owned(),
            plugin: self.pass.id().to_owned(),
        };
        Some((fenced, sure && !doubted))
    }
}
