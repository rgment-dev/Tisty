use serde_json::json as said;
use tisty_core::api::documents::entries::{self, By as Cut};
use tisty_core::api::documents::policy;
use tisty_core::api::programs::held_drafts::{self, Base, Draft, Stands, To};
use tisty_plugin::calls::drafts::{DraftCard, DraftState, DraftsGet, WhenClosed};
use tisty_plugin::calls::things::Thing;
use tisty_plugin::calls::{Fault, Listed, Refused};

use super::{Desk, refused};
use crate::held;
use crate::plugins::kept::found::doc_named;

impl Desk<'_> {
    /// The last one written goes last.
    pub(super) fn get(&self, asked: DraftsGet) -> Result<Listed<DraftCard>, Fault> {
        let of = match asked.of.0 {
            None => None,
            Some(Thing::Doc {
                doc,
                entry,
                version: None,
            }) => Some((doc.into_string(), entry.map(|one| one.into_string()))),
            Some(_) => return Err(Fault::invalid("of")),
        };
        let mut all = self.kept.drafts.all(&self.kept.key).map_err(refused)?;
        all.reverse();
        let wanted = |to: &To| match (&of, to) {
            (None, _) => true,
            (Some((doc, Some(entry))), to) => {
                let (doc, entry) = (doc.clone(), entry.clone());
                self.is_one_entry(to, &To::Entry { doc, entry })
            }
            (Some((doc, None)), to) => to.doc() == Some(doc),
        };
        let mut items = Vec::new();
        for draft in all.into_iter().filter(|one| wanted(&one.to)) {
            // One that another page saved since it was listed is in its place, and no longer here to go on with.
            if let Ok(now) = self.now_of(&draft)
                && let Ok(draft) = self
                    .kept
                    .drafts
                    .given(&self.kept.key, self.writer, &draft.id)
            {
                items.push(self.card(draft, now.as_deref())?);
            }
        }
        Ok(Listed::whole(items))
    }

    pub(super) fn card(&self, draft: Draft, now: Option<&str>) -> Result<DraftCard, Fault> {
        let to = match &draft.to {
            To::Doc { doc } => said!({ "of": { "doc": doc } }),
            To::Entry { doc, entry } => said!({ "of": { "doc": doc, "entry": entry } }),
            To::Block { .. } => said!({ "block": "open" }),
            To::Into { doc } => said!({ "doc": doc }),
            To::New {
                kind,
                title: None,
                note,
                ..
            } => said!({ "kind": kind, "note": note }),
            To::New {
                kind, title, note, ..
            } => said!({ "kind": kind, "title": title, "note": note }),
        };
        Ok(DraftCard {
            print: draft.print(),
            state: match held_drafts::stands(&self.as_put(&draft), now) {
                Stands::Same => DraftState::Same,
                Stands::Changed => DraftState::Changed,
                Stands::Lost => DraftState::Lost,
            },
            when_closed: match draft.closed {
                held_drafts::WhenClosed::Save => WhenClosed::Save,
                held_drafts::WhenClosed::Keep => WhenClosed::Keep,
                held_drafts::WhenClosed::Ask => WhenClosed::Ask,
            },
            whole: !draft.weaves(),
            to: serde_json::from_value(to).map_err(|_| Refused::Failed)?,
            draft: draft.id,
            text: draft.text,
            at: draft.at.to_string(),
        })
    }

    /// A draft as its entry would have it: a day puts the headings of its words under its own.
    pub(super) fn as_put(&self, draft: &Draft) -> Draft {
        let To::Entry { doc, .. } = &draft.to else {
            return draft.clone();
        };
        let now = held(self.kept.session);
        let class = doc_named(&now.state, doc).map(|kept| policy::class_unread(&now.state, kept));
        let by = Cut::of(class.unwrap_or(policy::DOC), "");
        Draft {
            text: entries::put(by, &draft.text),
            base: draft.base.clone().map(|base| Base {
                text: entries::put(by, &base.text),
                ..base
            }),
            ..draft.clone()
        }
    }
}
