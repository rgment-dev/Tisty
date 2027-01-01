use std::sync::{Mutex, PoisonError};

use jiff::Timestamp;
use tauri::{AppHandle, Manager};
use tisty_core::api::documents::{docs, history, policy};
use tisty_core::api::programs::held_drafts::{self, Draft, HeldDrafts, Refused, Sent, To};
use tisty_core::model::Kept;
use tisty_markdown::diagrams::as_read;
use tisty_plugin::record::Installed;

use super::said::{is_of, said_since, times};
use super::{AREA, Drafts, key_of, loose, untold};
use crate::plugins::kept::found::doc_named;
use crate::plugins::kept::synced::whose;
use crate::plugins::kept::watches::moved;
use crate::viewing::Fenced;
use crate::{Answer, Session, held};

/// What one plugin holds, against what the documents of the person say.
#[derive(Clone)]
pub(crate) struct Keeping<'a> {
    pub session: &'a Mutex<Session>,
    pub drafts: &'a HeldDrafts,
    pub saves: &'a Mutex<()>,
    pub key: String,
}

impl Keeping<'_> {
    pub(crate) fn body(&self, doc: &str) -> Option<String> {
        let now = held(self.session);
        doc_named(&now.state, doc)?;
        docs::read(&now.paths.docs(), doc).ok()
    }

    pub(crate) fn class_of(&self, doc: &str) -> Option<&'static str> {
        let now = held(self.session);
        doc_named(&now.state, doc).map(|kept| policy::class_unread(&now.state, kept))
    }

    pub(crate) fn ever_read(&self, doc: &str, print: &str) -> bool {
        let data = held(self.session).paths.data().to_owned();
        !print.is_empty() && history::read(&data, doc, print).is_some()
    }

    pub(crate) fn sending(
        &self,
        draft: &Draft,
        doc: &str,
        print: String,
        had: usize,
    ) -> Result<(), Refused> {
        let sent = Sent {
            text: draft.text.clone(),
            doc: doc.to_owned(),
            print,
            to: draft.to.clone(),
            had,
            at: Some(Timestamp::now()),
            over: draft.base.clone(),
        };
        self.drafts.sending(&self.key, &draft.id, sent)
    }

    /// `told` is the print its place goes by for whoever wrote them, when it is not that of the document.
    pub(crate) fn landed(&self, draft: &Draft, told: Option<&str>) {
        // Written already: refused now, the page would write it twice. The next run finds it landed.
        let landed = self.drafts.landed(&self.key, &draft.id, told);
        untold("a saved draft is held a while longer", landed.err());
    }

    /// What the run before left: a save it did not live to tell of, and what was to be saved once its page closed.
    pub(crate) fn left(&self, id: &str) -> Result<Vec<Draft>, Refused> {
        // An update cut halfway: nobody can say any more that they are this one's.
        let other = match self.key == id {
            true => loose(id),
            false => id.to_owned(),
        };
        self.drafts.left_behind(&other)?;
        self.drafts.settled(&self.key, |sent| self.reads(sent))
    }

    pub(crate) fn reads(&self, sent: &Sent) -> bool {
        if !sent.to.is_new() {
            let now = self.body(&sent.doc);
            let now = now.is_some_and(|body| docs::print_of_text(&body) == sent.print);
            // Somebody may have written over it since: what they took out does not come back.
            return now || (sent.had == 0 && self.ever_read(&sent.doc, &sent.print));
        }
        let kind = match &sent.to {
            To::New { kind, .. } => Some(kind.as_str()),
            To::Into { doc } => self.class_of(doc),
            _ => None,
        };
        let Some(kind) = kind else {
            return false;
        };
        let now = held(self.session);
        let root = now.paths.docs();
        // The document that took it may not have been there when it was said.
        let of = |kept: &&Kept| match sent.doc.is_empty() {
            true => {
                let made = |at| kept.made.is_some_and(|made| made >= at);
                let since = sent.at.is_none_or(made);
                since && policy::class_unread(&now.state, kept) == kind
            }
            false => kept.file == sent.doc,
        };
        let files: Vec<String> = now
            .state
            .papers()
            .filter(of)
            .map(|one| one.file.clone())
            .collect();
        let data = now.paths.data().to_owned();
        drop(now);
        let says = |body: &str| times(body, kind, &sent.text) > sent.had;
        files.iter().any(|file| {
            docs::read(&root, file).is_ok_and(|body| says(&body))
                || said_since(&data, file, sent.at, says)
        })
    }

    /// The person writes these words in the block its window has open. What was held of them is in with them: offered
    /// again once the block says something else, it would undo what came later.
    pub(crate) fn accepting(
        &self,
        open: &Fenced,
        now: &str,
        write: impl FnOnce() -> Answer<Option<String>>,
    ) -> Answer<Option<String>> {
        let held = self.of_open_block(open);
        let says = write()?;
        if says.is_none() {
            let _alone = self.saves.lock().unwrap_or_else(PoisonError::into_inner);
            for id in &held {
                self.accepted(id, now);
            }
        }
        Ok(says)
    }

    /// Those of the block a window has open. Looked up before it changes: after it, a draft may be taken for that of a twin.
    fn of_open_block(&self, open: &Fenced) -> Vec<String> {
        let body = self.body(&open.paper.file);
        let here = |draft: &Draft| {
            let at = body
                .as_ref()
                .and_then(|body| held_drafts::block_at(draft, body));
            at.as_ref().is_some_and(|one| one.sure)
                && is_of(open, &draft.to, body.as_deref(), at.as_ref())
        };
        let all = self.drafts.all(&self.key).unwrap_or_default();
        let all = all.into_iter().filter(here);
        all.map(|one| one.id).collect()
    }

    fn accepted(&self, id: &str, now: &str) {
        let Ok(draft) = self.drafts.one(&self.key, id) else {
            return;
        };
        if as_read(&draft.text) == as_read(now) {
            let doc = draft.to.doc().unwrap_or_default();
            let print = self.body(doc).map(|body| docs::print_of_text(&body));
            if print.is_some_and(|print| self.sending(&draft, doc, print, 0).is_ok()) {
                self.landed(&draft, None);
            }
        }
    }
}

/// The person writes in the block a window has open what its plugin asked for.
pub(crate) fn accepting(
    app: &AppHandle,
    record: &Installed,
    open: &Fenced,
    now: &str,
    write: impl FnOnce() -> Answer<Option<String>>,
) -> Answer<Option<String>> {
    let drafts = app.state::<Drafts>();
    let kept = Keeping {
        session: &app.state::<Mutex<Session>>(),
        drafts: &drafts.held,
        saves: &drafts.saves,
        key: key_of(&whose(record)),
    };
    let says = kept.accepting(open, now, write)?;
    moved(app, AREA, Some(&record.id));
    Ok(says)
}
