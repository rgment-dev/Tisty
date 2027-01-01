//! The files kept inside Tisty. One is in sight of a plugin only while something it may read uses it: with no
//! document nor task of its own to read, it sees none but what it brought. One that something hidden from plugins uses
//! too is hidden with it.

use std::collections::BTreeSet;
use std::io::Read;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::Serialize;
use tisty_core::Paths;
use tisty_core::api::documents::attach;
use tisty_core::api::links::{brainsty, links};
use tisty_core::api::sharing::veiled::Hides;
use tisty_core::api::syncing::holes;
use tisty_core::model::{DocId, Kept as Doc, Task};
use tisty_core::state::State;
use tisty_plugin::bridge::{holds, missing};
use tisty_plugin::calls::files::{FileForm, MOST_LISTED};
use tisty_plugin::calls::things::{Inside, Thing};
use tisty_plugin::calls::{Fault, Listed, Refused};
use tisty_plugin::closed::{self, Shut};
use tisty_plugin::media;
use tisty_plugin::record::Installed;

use crate::finding::{changed_at, where_it_lies};
use crate::plugin_bridge::cards::folder_reached;
use crate::plugin_bridge::files::shared_shut;
use crate::plugin_bridge::hidden::hidden;
use crate::plugin_next::Asked;
use crate::plugins::door::sight::Sight;
use crate::plugins::door::sight::sight;
use crate::plugins::kept::found::caught_up;
use crate::plugins::kept::found::folders_up;
use crate::plugins::kept::placed::reading::missed;
use crate::plugins::kept::synced::whose;
use crate::{Session, held};

const ATTACHED: &str = "files.attached";
const CONTENT: &str = "files.attached-content";

/// The window lets go of a list that takes longer than a few seconds, and it would start again from nothing.
pub const LISTS_WITHIN: Duration = Duration::from_secs(4);

/// One file of a list. The window says its size, its date and its type in the person's language.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Card {
    pub of: Thing,
    pub name: String,
    pub media: &'static str,
    pub bytes: u64,
    pub changed_at: Option<String>,
}

pub fn wants(endings: Option<&[String]>, name: &str) -> bool {
    let ending = name.rsplit_once('.').map(|(_, ending)| ending);
    endings.is_none_or(|all| {
        ending.is_some_and(|ending| all.iter().any(|one| one.eq_ignore_ascii_case(ending)))
    })
}

pub struct Wanted {
    pub endings: Option<Vec<String>>,
    pub deep: bool,
    pub after: Option<String>,
}

pub struct Kept<'a> {
    pub session: &'a Mutex<Session>,
    pub record: &'a Installed,
    pub stopped: &'a dyn Fn() -> bool,
    /// How long a list looks before it hands back what it has.
    pub within: Duration,
}

pub fn kept_in<'a>(asked: &Asked<'a>, session: &'a Mutex<crate::Session>) -> Kept<'a> {
    Kept {
        session,
        record: asked.record,
        stopped: asked.stopped,
        within: LISTS_WITHIN,
    }
}

struct Now {
    state: Arc<State>,
    paths: Paths,
    shared: Option<PathBuf>,
    sight: Sight,
    hidden: Vec<DocId>,
}

impl Kept<'_> {
    fn may(&self, permission: &'static str) -> Result<(), Refused> {
        match holds(self.record, permission) {
            true => Ok(()),
            false => Err(Refused::Lacks(missing(self.record, permission))),
        }
    }

    fn now(&self) -> Now {
        let (state, paths, shared) = {
            let session = held(self.session);
            (
                Arc::clone(&session.state),
                session.paths.clone(),
                session.shared_now(),
            )
        };
        let sight = sight(&state, self.record).in_the_brain(&paths.docs(), &state);
        let docs = state.docs.values();
        let hidden = docs
            .filter(|one| hidden(&state, self.record, one))
            .map(|one| one.id)
            .collect();
        Now {
            hidden,
            state,
            paths,
            shared,
            sight,
        }
    }

    pub fn list(&self, of: &Thing, wanted: &Wanted) -> Result<Listed<Card>, Fault> {
        self.may(ATTACHED)?;
        caught_up(self.session)?;
        let now = self.now();
        let all = match of {
            Thing::Attached {
                attached,
                version: None,
            } => return Ok(Listed::whole(vec![self.one(&now, attached)?])),
            _ => now.files(self.record, of, wanted.deep)?,
        };
        let until = Instant::now() + self.within;
        let after = wanted.after.as_deref();
        let left = all
            .iter()
            .filter(|id| after.is_none_or(|after| id.as_str() > after))
            .filter(|id| wants(wanted.endings.as_deref(), id));
        let mut listed = Listed::whole(Vec::new());
        let mut last: Option<&String> = None;
        for id in left {
            if (self.stopped)() {
                return Err(Refused::Cancelled.into());
            }
            let card = now.card(id).filter(|one| !keeps_keys(&one.name));
            if card.is_none() || now.hides(&now.users_of(id)?, id) {
                continue;
            }
            // Only one that is told of is left for the next page.
            let enough = listed.items.len() == MOST_LISTED || Instant::now() >= until;
            if enough && last.is_some() {
                listed.next = last.cloned();
                break;
            }
            listed.items.extend(card);
            last = Some(id);
        }
        Ok(listed)
    }

    fn one(&self, now: &Now, file: &Inside) -> Result<Card, Refused> {
        self.seen(now, file.as_str())?;
        let card = now.card(file.as_str()).ok_or(Refused::Missing)?;
        match keeps_keys(&card.name) {
            true => Err(Refused::Unfit),
            false => Ok(card),
        }
    }

    fn seen(&self, now: &Now, id: &str) -> Result<(), Refused> {
        let users = now.users_of(id)?;
        let mut using = users.iter().take_while(|_| !(self.stopped)());
        let seen = now.state.kept.contains_key(id)
            && (now.brought(self.record, id) || using.any(|one| now.uses(one, id)))
            && !now.hides(&users, id);
        match seen {
            true => Ok(()),
            false if (self.stopped)() => Err(Refused::Cancelled),
            false => Err(Refused::Missing),
        }
    }

    /// Whether the plugin sees each file, or brought it, as all stands now.
    pub fn lent(&self) -> impl Fn(&str) -> bool {
        let now = self.now();
        move |id| now.brought(self.record, id) || self.seen(&now, id).is_ok()
    }

    /// Whether it is in sight now, and may be read whole.
    pub fn given(&self, file: &Inside) -> Result<(), Fault> {
        self.may(CONTENT)?;
        caught_up(self.session)?;
        self.one(&self.now(), file)?;
        Ok(())
    }

    /// What `shape` makes of its name and its bytes, given only while it is still in sight once it is made.
    pub fn read<T>(
        &self,
        file: &Inside,
        form: FileForm,
        most: u64,
        shape: impl FnOnce(&str, &[u8]) -> Result<T, Refused>,
    ) -> Result<T, Fault> {
        self.may(match form {
            FileForm::Preview => ATTACHED,
            _ => CONTENT,
        })?;
        caught_up(self.session)?;
        let id = file.as_str();
        let now = self.now();
        self.one(&now, file)?;
        let bytes = now.bytes(id, most)?;
        let made = shape(&as_it_was(&name_of(id)), &bytes)?;
        self.seen(&self.now(), id)?;
        Ok(made)
    }
}

impl Now {
    /// Whether that document or task is in sight and uses the file by what the plugin may read of it.
    fn uses(&self, user: &str, id: &str) -> bool {
        let task = user.parse().ok().and_then(|id| self.state.tasks.get(&id));
        self.sight.shows(user) && task.is_none_or(|task| self.of_task(task).contains(id))
    }

    fn brought(&self, record: &Installed, id: &str) -> bool {
        self.state.brought.get(id) == Some(&whose(record))
    }

    fn users_of(&self, id: &str) -> Result<Vec<String>, Refused> {
        brainsty::users_of(&self.paths, id).ok_or(Refused::Busy)
    }

    /// Whether something the person keeps from plugins uses it too: then it is kept from them with it.
    fn hides(&self, users: &[String], id: &str) -> bool {
        let used = |kept: &Doc| match self.state.of_a_task(kept) {
            // One that cannot be read now may use it.
            Some(task) => {
                users.contains(&task.to_string())
                    && self.read_of(kept).is_none_or(|all| all.contains(id))
            }
            None => users.contains(&kept.file),
        };
        self.hidden
            .iter()
            .filter_map(|id| self.state.docs.get(id))
            .any(used)
    }

    fn pages(&self, task: &Task) -> impl Iterator<Item = &Doc> {
        let all = self.state.docs.values();
        let id = task.id;
        all.filter(move |one| self.state.of_a_task(one) == Some(id))
    }

    fn of_task(&self, task: &Task) -> BTreeSet<String> {
        let shown = self.pages(task).filter(|one| self.sight.shows(&one.file));
        let mut all = links::files_of(task);
        all.extend(shown.flat_map(|page| self.of_page(page)));
        all
    }

    fn of_page(&self, page: &Doc) -> BTreeSet<String> {
        self.read_of(page).unwrap_or_default()
    }

    fn read_of(&self, page: &Doc) -> Option<BTreeSet<String>> {
        let text = tisty_session::reading::doc(&self.paths.docs(), &page.file, || false);
        text.map(|text| links::files_in(&text)).ok()
    }

    /// The files of what is in sight of that, by the documents and tasks that use them.
    fn files(
        &self,
        record: &Installed,
        of: &Thing,
        deep: bool,
    ) -> Result<BTreeSet<String>, Refused> {
        let state = &self.state;
        let docs = state
            .docs
            .values()
            .filter(|one| self.sight.shows(&one.file));
        match of {
            Thing::Doc {
                doc,
                entry: None,
                version: None,
            } => {
                let mut docs = docs;
                let kept = docs.find(|one| one.file == doc.as_str());
                let kept = kept.ok_or(Refused::Missing)?;
                match state.of_a_task(kept) {
                    Some(_) => Ok(self.of_page(kept)),
                    None => self.indexed([kept.file.as_str()].into_iter()),
                }
            }
            Thing::Task { task } => {
                let shown = |id: &str| self.sight.shows(id);
                let task = state
                    .tasks
                    .values()
                    .find(|one| one.id.to_string() == task.0.to_string());
                let task = task.filter(|one| shown(&one.id.to_string()));
                Ok(self.of_task(task.ok_or(Refused::Missing)?))
            }
            Thing::Folder { folder } => {
                let id = folder.0.to_string();
                let known = state.folders.keys().find(|one| one.to_string() == id);
                if !known.is_some_and(|one| folder_reached(state, record, *one)) {
                    return Err(Refused::Missing);
                }
                let inside = docs.filter(|kept| match deep {
                    true => folders_up(state, kept.folder).contains(&id),
                    false => kept.folder.is_some_and(|one| one.to_string() == id),
                });
                self.indexed(inside.map(|one| one.file.as_str()))
            }
            _ => Err(Refused::Unfit),
        }
    }

    /// With nothing indexed yet it is asked again later, never told as a document with no files.
    fn indexed<'a>(
        &self,
        users: impl Iterator<Item = &'a str>,
    ) -> Result<BTreeSet<String>, Refused> {
        brainsty::files_used(&self.paths, users).ok_or(Refused::Busy)
    }

    /// The very bytes Tisty kept: in a shared folder, or through a link, there may be others under its name.
    fn bytes(&self, id: &str, most: u64) -> Result<Vec<u8>, Refused> {
        let shared = self.shared.as_deref();
        let Some(at) = where_it_lies(id, self.paths.data(), shared) else {
            let lacks = shared_shut(&self.paths.private(), shared);
            return Err(lacks.map_or(Refused::Behind, Refused::Lacks));
        };
        // Reading one a cloud left behind would bring it down, and nobody asked for that.
        if holes::a_hole(&at) {
            return Err(Refused::Behind);
        }
        let file = std::fs::File::open(&at).map_err(|why| missed(&why))?;
        let mut bytes = Vec::new();
        file.take(most + 1)
            .read_to_end(&mut bytes)
            .map_err(|why| missed(&why))?;
        if bytes.len() as u64 > most {
            return Err(Refused::TooBig);
        }
        let kept = self.state.kept.get(id).map(|(sha256, _)| sha256);
        match kept == Some(&attach::printed(&bytes)) {
            true => Ok(bytes),
            false => Err(Refused::Changed),
        }
    }

    fn card(&self, id: &str) -> Option<Card> {
        let bytes = self.state.kept.get(id).map(|(_, bytes)| *bytes)?;
        let name = name_of(id);
        Some(Card {
            of: serde_json::from_value(serde_json::json!({ "attached": id })).ok()?,
            media: media::of(&name),
            bytes,
            changed_at: changed_at(id, self.paths.data(), self.shared.as_deref()),
            name,
        })
    }
}

/// What it was called before Tisty put its stamp in it.
fn name_of(id: &str) -> String {
    let leaf = id.rsplit('/').next().unwrap_or(id);
    let stamp = format!("-{}", attach::stamped_by(leaf));
    match leaf.split_once(&stamp) {
        Some((name, ending)) if attach::stamped(leaf) && !name.is_empty() => {
            format!("{name}{ending}")
        }
        _ => leaf.to_owned(),
    }
}

/// The names it may have had: as it is kept it loses a first dot, and other marks are written as hyphens.
fn may_have_been(name: &str) -> impl Iterator<Item = String> {
    let all = [
        name.to_owned(),
        name.replace('-', "."),
        name.replace('-', "_"),
    ];
    all.into_iter().flat_map(|one| [format!(".{one}"), one])
}

fn keeps_keys(name: &str) -> bool {
    may_have_been(name).any(|one| closed::file(&one) == Some(Shut::Keys))
}

/// A file of variables is known as one again, so all its values are covered.
fn as_it_was(name: &str) -> String {
    may_have_been(name)
        .find(|one| Hides::of(one) == Hides::Every)
        .unwrap_or_else(|| name.to_owned())
}

#[cfg(test)]
#[path = "attached_test.rs"]
pub mod tests;
