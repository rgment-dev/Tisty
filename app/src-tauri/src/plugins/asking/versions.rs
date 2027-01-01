//! A document as something with versions: which of them the plugin is told of, and how it names them.

use std::path::Path;

use tisty_core::Paths;
use tisty_core::api::documents::docs::print_of_text;
use tisty_core::api::documents::history::named;
use tisty_core::api::documents::policy;
use tisty_core::api::links::brainstorm;
use tisty_core::api::sharing::veiled::{Hides, VeilKey, unnumbered, veiled};
use tisty_core::model::Kept;
use tisty_markdown::front;
use tisty_plugin::calls::{Fault, Refused};
use tisty_plugin::record::Installed;

use crate::Session;
use crate::plugin_bridge::words::kinds as kinds_in;
use crate::plugins::door::reach::{doc_reached, doc_reached_by};

const READ: &str = "history.read";

/// Whether it hung from something kept apart, or out of the plugin's reach: a version may be from then and not say so.
fn strayed(now: &Session, record: &Installed, kept: &Kept, permission: &str) -> bool {
    let state = &now.state;
    kept.hung_from.iter().any(|id| {
        let Some(up) = state.docs.get(id) else {
            return true;
        };
        let was_a_diary =
            state.policies.books.contains(id) && policy::class_unread(state, up) != policy::DIARY;
        was_a_diary
            || kept.page_of != Some(*id) && !doc_reached_by(&now.state, record, up, permission)
    })
}

pub(crate) struct Doc {
    pub file: String,
    pub title: Option<String>,
    pub paths: Paths,
    strayed: bool,
    /// Whether it may read what it says now.
    pub reads: bool,
    /// Whether it may read it now or as it was. Without it, it is told nothing that depends on what it says.
    pub knows: bool,
    pub names: Names,
}

/// How a plugin names what a document said: by its print, or by what is left in sight of it when something is covered.
/// Named by its print then, a plugin that knows the rest would try one secret after another.
pub(crate) struct Names {
    pub key: VeilKey,
    pub of: String,
}

/// Words as a plugin is told of them.
pub(crate) struct Called {
    pub version: String,
    /// What it weighs, with what is covered as short as its mark.
    pub weighs: u64,
    pub hides: bool,
}

impl Doc {
    pub(crate) fn of(
        now: &Session,
        record: &Installed,
        kept: &Kept,
        permission: &str,
    ) -> Result<Self, Fault> {
        let reads = doc_reached(&now.state, record, kept);
        Ok(Self {
            file: kept.file.clone(),
            title: kept.title.clone(),
            paths: now.paths.clone(),
            strayed: strayed(now, record, kept, permission),
            reads,
            knows: reads || doc_reached_by(&now.state, record, kept, READ),
            names: Names {
                key: VeilKey::here(&now.paths.private()).map_err(|_| Refused::Failed)?,
                of: format!("{}\0{}", record.id, kept.file),
            },
        })
    }

    /// What a version is called, or `None` when it is not kept or was of something the plugin may not read.
    pub(crate) fn called(&self, print: &str, now: &str) -> Option<Called> {
        seen(self, print, now).map(|then| self.names.call(&then))
    }

    /// What it says now is called so, kept or not.
    pub(crate) fn called_now(&self, now: &str) -> Called {
        self.names.call(now)
    }
}

impl Names {
    pub fn call(&self, text: &str) -> Called {
        let shown = veiled(text, Hides::Known, &self.key.seal(&self.of));
        let hides = !shown.found.is_empty();
        Called {
            version: match hides {
                true => self.key.print(&self.of, unnumbered(&shown.text).as_bytes()),
                false => print_of_text(text),
            },
            weighs: match hides {
                true => shown.text.len() as u64,
                false => text.len() as u64,
            },
            hides,
        }
    }
}

/// Whether a version says it is of a type its document no longer says: it was kept apart then.
fn apart(version: &str, now: &str) -> bool {
    let had = kinds_in(version);
    let has = kinds_in(now);
    front::diary(version) && !front::diary(now)
        || front::brainstorm(version) && !front::brainstorm(now)
        || brainstorm::ideas(version) > 0 && brainstorm::ideas(now) == 0
        || had.iter().any(|kind| !has.contains(kind))
}

pub(crate) fn seen(doc: &Doc, print: &str, now: &str) -> Option<String> {
    said_then(doc.paths.data(), &doc.file, print).filter(|then| !doc.strayed && !apart(then, now))
}

pub(crate) fn said_then(data: &Path, file: &str, print: &str) -> Option<String> {
    String::from_utf8(named::read(data, file, print)?).ok()
}
