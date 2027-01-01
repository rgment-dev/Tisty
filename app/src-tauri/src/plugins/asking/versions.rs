//! A document as something with versions: which of them the plugin is told of, and how it names them.

use std::path::Path;
use std::sync::Mutex;

use serde_json::json;
use tisty_core::Paths;
use tisty_core::api::documents::docs::print_of_text;
use tisty_core::api::documents::history::named;
use tisty_core::api::documents::policy;
use tisty_core::api::links::brainstorm;
use tisty_core::api::sharing::veiled::{Hides, VeilKey, unnumbered, veiled};
use tisty_core::model::Kept;
use tisty_markdown::front;
use tisty_plugin::calls::things::Thing;
use tisty_plugin::calls::{Fault, Refused};

use crate::answers::papers::still_coming;
use crate::plugins::Pass;
use crate::plugins::kept::found::doc_named;
use crate::plugins::kept::kinds::kinds as kinds_in;
use crate::plugins::kept::why::{failed, told};
use crate::{Session, held};

const READ: &str = "history.read";
const DOCS: &str = "docs.read";
const PRIVATE: &str = "docs.private";

/// Whether that permission reaches a document its plugin may be told of.
type Reaches<'a> = &'a dyn Fn(&Kept, &str) -> bool;

/// Whether it hung from something kept apart, or out of the plugin's reach: a version may be from then and not say so.
fn strayed(now: &Session, reaches: Reaches<'_>, kept: &Kept, permission: &str) -> bool {
    let state = &now.state;
    kept.hung_from.iter().any(|id| {
        let Some(up) = state.docs.get(id) else {
            return true;
        };
        let was_a_diary =
            state.policies.books.contains(id) && policy::class_unread(state, up) != policy::DIARY;
        was_a_diary || kept.page_of != Some(*id) && !reaches(up, permission)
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
        (id, reaches): (&str, Reaches<'_>),
        kept: &Kept,
        permission: &str,
    ) -> Result<Self, Fault> {
        let reads = reaches(kept, DOCS);
        Ok(Self {
            file: kept.file.clone(),
            title: kept.title.clone(),
            paths: now.paths.clone(),
            strayed: strayed(now, reaches, kept, permission),
            reads,
            knows: reads || reaches(kept, READ),
            names: Names {
                key: VeilKey::here(&now.paths.private()).map_err(|_| Refused::Failed)?,
                of: format!("{id}\0{}", kept.file),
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

/// The versions of the documents a pass reaches.
pub(crate) struct Versions<'a> {
    pub session: &'a Mutex<Session>,
    pub pass: &'a Pass,
    pub stopped: &'a dyn Fn() -> bool,
}

impl Versions<'_> {
    pub(crate) fn going(&self) -> Result<(), Fault> {
        match (self.stopped)() {
            true => Err(Refused::Cancelled.into()),
            false => Ok(()),
        }
    }

    pub(crate) fn doc(&self, id: &str, permission: &str) -> Result<Doc, Fault> {
        if permission == DOCS && !self.pass.holds(PRIVATE) {
            self.pass.needs(DOCS)?;
        }
        let now = held(self.session);
        let reaches = |kept: &Kept, one: &str| self.pass.reaches_doc(&now.state, kept, one);
        let kept = doc_named(&now.state, id)
            .filter(|kept| reaches(kept, permission))
            .ok_or(Refused::Missing)?;
        Doc::of(&now, (self.pass.id(), &reaches), kept, permission)
    }

    pub(crate) fn says(&self, doc: &Doc) -> Result<String, Fault> {
        let coming = || still_coming(self.session, &doc.file);
        tisty_session::reading::doc(&doc.paths.docs(), &doc.file, coming).map_err(told)
    }

    /// The print of the version a plugin names so, and what it says.
    pub(crate) fn version(
        &self,
        doc: &Doc,
        version: &str,
        now: &str,
    ) -> Result<(String, String), Fault> {
        let is = |then: &String| doc.names.call(then).version == version;
        if let Some(then) = seen(doc, version, now).filter(is) {
            return Ok((version.to_owned(), then));
        }
        let mut all = named::all(doc.paths.data(), &doc.file).map_err(failed)?;
        all.sort_by_key(|one| std::cmp::Reverse(one.last()));
        for one in all {
            self.going()?;
            if let Some(then) = seen(doc, &one.print, now).filter(is) {
                return Ok((one.print, then));
            }
        }
        Err(Refused::Missing.into())
    }

    /// The same, but for the one that says what the document says now: who may not read that is told of it only if it
    /// kept it and sees the history, as the list tells it.
    pub(crate) fn past(&self, doc: &Doc, version: &str, now: &str) -> Result<String, Fault> {
        let (_, then) = self.version(doc, version, now)?;
        if doc.reads || doc.names.call(now).version != version {
            return Ok(then);
        }
        let own = |one: &named::Listed| {
            one.keeps.iter().any(|keep| keep.by == self.pass.id())
                && seen(doc, &one.print, now)
                    .is_some_and(|then| doc.names.call(&then).version == version)
        };
        let all = named::all(doc.paths.data(), &doc.file).map_err(failed)?;
        match doc.knows && all.iter().any(own) {
            true => Ok(then),
            false => Err(Refused::Missing.into()),
        }
    }

    /// What a document said by that print, as the plugin may ask for it to compare, with what that is: the document while it
    /// still says so, or the version that did.
    pub(crate) fn named_then(&self, file: &str, print: &str) -> Option<(Thing, String)> {
        if let Ok(doc) = self.doc(file, DOCS) {
            let now = self.says(&doc).ok()?;
            if print_of_text(&now) == print {
                return Some((thing(file, None).ok()?, now));
            }
        }
        if !self.pass.holds(READ) {
            return None;
        }
        let doc = self.doc(file, READ).ok()?;
        let now = self.says(&doc).ok()?;
        let version = doc.called(print, &now)?.version;
        let then = self.past(&doc, &version, &now).ok()?;
        Some((thing(file, Some(&version)).ok()?, then))
    }
}

pub(crate) fn thing(file: &str, version: Option<&str>) -> Result<Thing, Fault> {
    let said = match version {
        Some(version) => json!({ "doc": file, "version": version }),
        None => json!({ "doc": file }),
    };
    serde_json::from_value(said).map_err(|_| Refused::Failed.into())
}
