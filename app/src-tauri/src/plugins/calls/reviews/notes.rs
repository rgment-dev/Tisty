//! What a plugin is told beside what waits, worked out with nothing held.

use tisty_core::api::documents::awaiting::{Kind, Name, Shelf, Waits};
use tisty_core::api::documents::docs::{self, print_of_text};
use tisty_core::api::syncing::agents::Kind as Written;
use tisty_core::model::Kept as Paper;
use tisty_markdown::front;
use tisty_plugin::record::Installed;

use crate::plugin_bridge::words::kinds as kinds_in;
use crate::plugins::asking::reviews::{assistants_run, files, reads, sent};
use crate::{Session, native};

/// What the notes of one that waits are worked out from, taken out of the session.
pub(super) struct Words {
    said: Said,
    /// The document it would change, only for who may read it: that it changed tells what became of another proposal.
    doc: Option<(std::path::PathBuf, String)>,
    lang: &'static str,
}

enum Said {
    /// Its own files tell it.
    Kept(ulid::Ulid),
    Known {
        runs: bool,
        base: Option<String>,
    },
    /// Whether the text it sends runs and the type that gives, and every document of it with what each said, only for who
    /// may read them all.
    Called {
        runs: bool,
        kind: String,
        docs: Vec<(std::path::PathBuf, String, String)>,
    },
}

impl Words {
    pub(super) fn of(
        now: &Session,
        record: &Installed,
        one: &Waits,
        read: Option<&Paper>,
        lang: &'static str,
    ) -> Self {
        let known = |runs: bool, base| Said::Known { runs, base };
        let said = match &one.name {
            Name::Proposed(id) => Said::Kept(*id),
            Name::AgentChange(id) => match now.state.proposals.get(id) {
                Some(one) => known(assistants_run(&one.body), one.base.clone()),
                None => known(false, None),
            },
            Name::Called(id) => {
                let shelf = Shelf::of(&now.paths);
                let call = shelf.call(*id);
                let sent = (call.as_ref()).and_then(|call| sent(&shelf, call));
                let sent = sent.unwrap_or_default();
                Said::Called {
                    runs: assistants_run(&sent),
                    kind: kind_of(record, &sent),
                    docs: call
                        .filter(|call| reads(now, record, call))
                        .map_or_else(Vec::new, |call| files(now, &call)),
                }
            }
            Name::AgentDraft(id) => {
                let draft = now.state.drafts.get(id);
                known(
                    draft.is_some_and(|one| one.made.kind == Written::Hook.word()),
                    None,
                )
            }
            Name::Other(_) => known(false, None),
        };
        let doc = read.filter(|_| one.kind == Kind::Change);
        Self {
            said,
            doc: doc.map(|kept| (now.paths.docs(), kept.file.clone())),
            lang,
        }
    }

    /// Also of what type they are, by themselves.
    pub(super) fn told(self, shelf: &Shelf, record: &Installed) -> (Vec<String>, String) {
        let mut moved = false;
        let runs_it = |runs: bool| runs.then_some("reviewRuns");
        let (taken, base, kind) = match self.said {
            Said::Kept(id) => match shelf.read(id) {
                Some(one) => (
                    runs_it(assistants_run(&one.text)),
                    one.card.base,
                    kind_of(record, &one.text),
                ),
                None => (None, None, "doc".to_owned()),
            },
            // The header Tisty writes in what an agent drafts gives it no other type.
            Said::Known { runs, base } => (runs_it(runs), base, "doc".to_owned()),
            Said::Called {
                mut runs,
                kind,
                docs,
            } => {
                for (at, file, said) in docs {
                    if let Ok(says) = docs::read(&at, &file) {
                        moved |= print_of_text(&says) != said;
                        runs |= assistants_run(&says);
                    }
                }
                (runs_it(runs).or(Some("reviewObeyed")), None, kind)
            }
        };
        let stale = self.doc.zip(base).is_some_and(|((docs, file), base)| {
            docs::read(&docs, &file).is_ok_and(|says| print_of_text(&says) != base)
        }) || moved;
        let keys = stale.then_some("reviewStale").into_iter().chain(taken);
        let notes = keys.map(|key| native::text(self.lang, key).to_owned());
        (notes.collect(), kind)
    }
}

/// As a list of documents would say it of one that says that.
fn kind_of(record: &Installed, text: &str) -> String {
    let mark = format!("{}/", record.id);
    let own = || {
        kinds_in(text)
            .into_iter()
            .find(|one| one.starts_with(&mark))
    };
    match (front::diary(text), front::brainstorm(text)) {
        (true, _) => "diary".to_owned(),
        (false, true) => "ideas".to_owned(),
        (false, false) => own().unwrap_or_else(|| "doc".to_owned()),
    }
}
