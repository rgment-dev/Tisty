//! The files kept inside Tisty. One is in sight of a plugin only while something it may read uses it: with no
//! document nor task of its own to read, it sees none.

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use tisty_core::Paths;
use tisty_core::api::documents::attach;
use tisty_core::api::links::brainsty;
use tisty_core::state::State;
use tisty_plugin::bridge::holds;
use tisty_plugin::calls::files::FileForm;
use tisty_plugin::calls::things::{Inside, Thing};
use tisty_plugin::calls::{Fault, Listed, Refused};
use tisty_plugin::media;
use tisty_plugin::record::Installed;

use super::{Card, MOST_LISTED, Wanted, holes, missed, wants};
use crate::finding::{changed_at, where_it_lies};
use crate::plugin_bridge::files::shared_shut;
use crate::plugin_bridge::{Sight, caught_up, folders_up, lacks, sight};
use crate::{Session, held};

const ATTACHED: &str = "files.attached";
const CONTENT: &str = "files.attached-content";

pub struct Kept<'a> {
    pub session: &'a Mutex<Session>,
    pub record: &'a Installed,
    pub stopped: &'a dyn Fn() -> bool,
}

struct Now {
    state: Arc<State>,
    paths: Paths,
    shared: Option<PathBuf>,
    sight: Sight,
}

impl Kept<'_> {
    fn may(&self, permission: &'static str) -> Result<(), Refused> {
        match holds(self.record, permission) {
            true => Ok(()),
            false => Err(Refused::Lacks(lacks::missing(self.record, permission))),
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
        Now {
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
            _ => now.used(&now.users(of, wanted.deep)?),
        };
        let after = wanted.after.as_deref();
        let mut left = all
            .iter()
            .filter(|id| after.is_none_or(|after| id.as_str() > after))
            .filter(|id| wants(wanted.endings.as_deref(), id))
            .filter_map(|id| Some((id, now.card(id)?)));
        let (ids, items): (Vec<&String>, Vec<Card>) = left.by_ref().take(MOST_LISTED).unzip();
        let next = left.next().and(ids.last()).map(|id| (*id).clone());
        if (self.stopped)() {
            return Err(Refused::Cancelled.into());
        }
        Ok(Listed { items, next })
    }

    fn one(&self, now: &Now, file: &Inside) -> Result<Card, Refused> {
        self.seen(now, file.as_str())?;
        now.card(file.as_str()).ok_or(Refused::Missing)
    }

    fn seen(&self, now: &Now, id: &str) -> Result<(), Refused> {
        let shows = |one: &str| !(self.stopped)() && now.sight.shows(one);
        let seen = now.state.kept.contains_key(id) && brainsty::file_seen(&now.paths, id, shows);
        match seen {
            true => Ok(()),
            false if (self.stopped)() => Err(Refused::Cancelled),
            false => Err(Refused::Missing),
        }
    }

    /// The name and the bytes of one, only while it is in sight before and after they are read.
    pub fn read(
        &self,
        file: &Inside,
        form: FileForm,
        most: u64,
    ) -> Result<(String, Vec<u8>), Fault> {
        self.may(match form {
            FileForm::Preview => ATTACHED,
            _ => CONTENT,
        })?;
        caught_up(self.session)?;
        let id = file.as_str();
        let now = self.now();
        self.seen(&now, id)?;
        let Some(at) = where_it_lies(id, now.paths.data(), now.shared.as_deref()) else {
            let lacks = shared_shut(&now.paths.private(), now.shared.as_deref());
            return Err(lacks.map_or(Refused::Behind, Refused::Lacks).into());
        };
        // Reading one a cloud left behind would bring it down, and nobody asked for that.
        if holes::a_hole(&at) {
            return Err(Refused::Behind.into());
        }
        let long = std::fs::metadata(&at).map_err(|why| missed(&why))?.len();
        if long > most {
            return Err(Refused::TooBig.into());
        }
        let bytes = std::fs::read(&at).map_err(|why| missed(&why))?;
        self.seen(&self.now(), id)?;
        Ok((name_of(id), bytes))
    }
}

impl Now {
    /// The documents and tasks whose files it is about, of those in sight.
    fn users(&self, of: &Thing, deep: bool) -> Result<Vec<String>, Refused> {
        let state = &self.state;
        let docs = |fits: &dyn Fn(&tisty_core::model::Kept) -> bool| -> Vec<String> {
            let mut all = state.docs.values().filter(|one| fits(one));
            let shown = all.by_ref().filter(|one| self.sight.shows(&one.file));
            shown.map(|one| one.file.clone()).collect()
        };
        match of {
            Thing::Doc {
                doc,
                entry: None,
                version: None,
            } => {
                let one = docs(&|kept| kept.file == doc.as_str());
                (!one.is_empty()).then_some(one).ok_or(Refused::Missing)
            }
            Thing::Task { task } => {
                let id = task.0.to_string();
                let known = state.tasks.keys().find(|one| one.to_string() == id);
                let known = known
                    .filter(|_| self.sight.shows(&id))
                    .ok_or(Refused::Missing)?;
                let mut all = docs(&|kept| state.of_a_task(kept) == Some(*known));
                all.push(id);
                Ok(all)
            }
            Thing::Folder { folder } => {
                let id = folder.0.to_string();
                if !state.folders.keys().any(|one| one.to_string() == id) {
                    return Err(Refused::Missing);
                }
                Ok(docs(&|kept| match deep {
                    true => folders_up(state, kept.folder).contains(&id),
                    false => kept.folder.is_some_and(|one| one.to_string() == id),
                }))
            }
            _ => Err(Refused::Unfit),
        }
    }

    fn used(&self, users: &[String]) -> BTreeSet<String> {
        let users = users.iter().map(String::as_str);
        brainsty::files_used(&self.paths, users).unwrap_or_default()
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

/// A file of variables loses its first dot as it is kept, and is one all the same.
pub fn judged(name: &str) -> String {
    match name == "env" || name.starts_with("env.") {
        true => format!(".{name}"),
        false => name.to_owned(),
    }
}

#[cfg(test)]
#[path = "attached_test.rs"]
mod tests;
