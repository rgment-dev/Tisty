use tisty_core::api::documents::awaiting::{Asked as Proposing, Name, Proposed, Shelf};
use tisty_core::api::documents::docs::{self, print_of_text};
use tisty_core::api::syncing::agents::{self, Card};
use tisty_core::event::Thing as Kept;
use tisty_core::model::FolderId;
use tisty_plugin::bridge::{holds, holds_root};
use tisty_plugin::calls::reviews::ReviewsPropose;
use tisty_plugin::calls::things::{Outcome, Settled, Thing};
use tisty_plugin::calls::{Fault, Refused};
use tisty_plugin::manifest::Root;

use super::answer::Desk;
use crate::answers::agent_changes::veiled_text;
use crate::plugin_docs::body;
use crate::plugins::asking::reviews::{
    DOCS, PROPOSE, Place, fits_a_change, fits_something_new, settled, within,
};
use crate::plugins::kept::found::doc_named;
use crate::plugins::kept::synced::whose;
use crate::plugins::kept::why::{failed, unread};
use crate::{Session, held};

impl Desk<'_> {
    pub(super) fn proposed(&self, asked: &ReviewsPropose) -> Result<Settled, Fault> {
        let text = docs::settled(body(asked.text.as_str())?);
        let read = asked.print.0.as_deref();
        let (shelf, of, was) = {
            let now = held(self.session);
            let (of, was) = match &asked.of.0 {
                None => (self.for_a_folder(&now, None, &text, read)?, None),
                Some(Thing::Folder { folder }) => {
                    (self.for_a_folder(&now, Some(folder.0), &text, read)?, None)
                }
                Some(Thing::Doc {
                    doc,
                    entry: None,
                    version: None,
                }) => {
                    let (of, was) = self.over_a_doc(&now, doc.as_str(), &text, read)?;
                    (Some(of), Some(was))
                }
                Some(_) => return Err(Refused::Unfit.into()),
            };
            (Shelf::of(&now.paths), of, was)
        };
        if (self.stopped)() {
            return Err(Refused::Cancelled.into());
        }
        let why = asked.why.0.as_ref().map(|why| veiled_text(why.as_str()));
        let asking = Proposing {
            by: &whose(self.record),
            of: of.as_ref(),
            text: &text,
            now: was.as_deref(),
            read: read.filter(|_| self.reads()),
            why: why.as_deref(),
            at: jiff::Timestamp::now(),
        };
        let (answer, review) = match shelf.propose(&asking).map_err(failed)? {
            Proposed::As(id) => (Outcome::Waiting, Some(Name::Proposed(id).to_string())),
            Proposed::Same => (Outcome::Done, None),
            Proposed::Changed => return Err(Refused::Changed.into()),
            Proposed::TooLong => return Err(Refused::TooBig.into()),
            Proposed::Full => return Err(Refused::Full.into()),
            Proposed::Unfit => return Err(Refused::Unfit.into()),
        };
        Ok(settled(answer, review))
    }

    fn for_a_folder(
        &self,
        now: &Session,
        folder: Option<FolderId>,
        text: &str,
        read: Option<&str>,
    ) -> Result<Option<Kept>, Fault> {
        if read.is_some() {
            return Err(Fault::invalid("print"));
        }
        if !within(now, self.record, PROPOSE, Place::Into(folder)) {
            return Err(Refused::Missing.into());
        }
        fits_something_new(now, self.record, folder, text)?;
        Ok(folder.map(Kept::Folder))
    }

    /// Whether it may read what it proposes over, which `within` already asks of who holds it. Without it, neither a refusal
    /// nor an answer tells it whether what it guessed is what a document says.
    fn reads(&self) -> bool {
        holds(self.record, DOCS)
    }

    /// By its own words, whatever document they were for.
    fn never_fits(&self, text: &str) -> bool {
        let let_in = holds_root(self.record, PROPOSE, Root::Agents);
        agents::claimed(text) && !let_in
            || Card::of(text).is_some() && agents::proposable(text, text).is_err()
    }

    fn over_a_doc(
        &self,
        now: &Session,
        doc: &str,
        text: &str,
        read: Option<&str>,
    ) -> Result<(Kept, String), Fault> {
        let read = read.ok_or_else(|| Fault::invalid("print"))?;
        let kept = doc_named(&now.state, doc)
            .filter(|kept| within(now, self.record, PROPOSE, Place::In(kept)))
            .ok_or(Refused::Missing)?;
        let was = docs::read(&now.paths.docs(), &kept.file).map_err(unread)?;
        let print = print_of_text(&was);
        match self.reads() {
            true if print != read => return Err(Fault::changed(print)),
            true => fits_a_change(now, self.record, kept, (&was, text))?,
            // Refused for what the document is, it would learn that; the yes judges it again and the window says why.
            false if self.never_fits(text) => return Err(Refused::Unfit.into()),
            false => {}
        }
        Ok((Kept::Doc(kept.id), was))
    }
}
