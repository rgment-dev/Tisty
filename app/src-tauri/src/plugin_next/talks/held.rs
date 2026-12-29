//! The conversations that are open, each of one plugin, and what ends them.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::time::Duration;

use tisty_plugin::calls::things::Thing;
use tisty_plugin::calls::{Id, Refused};
use tisty_plugin::record::Installed;
use tisty_plugin::trust::Provenance;
use tisty_talks::agents::Way;
use tisty_talks::open::{Held, Open, Opening, Patience, Tell};
use tisty_talks::pieces::By;
use tisty_talks::talk::{Errand, Talk};

use super::kept::{self, Earlier};

pub const OPEN_AT_MOST: usize = 6;
pub const OPEN_EACH_AT_MOST: usize = 3;
/// Those that ended by themselves, still there to be read.
const OVER_EACH_AT_MOST: usize = 3;
const LOOKED_AFTER: Duration = Duration::from_millis(250);

/// What a plugin may do with a conversation, asked again before each thing and all the while one is open.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Rights {
    pub open: bool,
    pub send: bool,
    pub keys: bool,
}

impl Rights {
    pub fn of(record: &Installed) -> Self {
        Self::told(record, |id| tisty_plugin::bridge::holds(record, id))
    }

    /// Only one Tisty reviewed talks with an agent, whatever it was given.
    pub fn told(record: &Installed, holds: impl Fn(&str) -> bool) -> Self {
        let open = record.provenance >= Provenance::Reviewed && holds("talks.open");
        Self {
            open,
            send: open && holds("talks.send"),
            keys: holds("secrets.pass"),
        }
    }
}

/// The words waiting where the person writes.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Field {
    pub text: String,
    pub things: Vec<Thing>,
}

pub struct Talking {
    pub id: Id,
    pub plugin: String,
    pub client: &'static str,
    pub name: String,
    pub title: Option<String>,
    pub of: Option<Thing>,
    pub folder: PathBuf,
    pub open: Open,
    field: Mutex<Field>,
    at: Arc<Mutex<jiff::Timestamp>>,
    /// The session already kept to go on with.
    kept: Mutex<Option<String>>,
}

pub struct Asked {
    pub plugin: String,
    pub way: &'static Way,
    pub program: PathBuf,
    pub name: String,
    pub title: Option<String>,
    pub of: Option<Thing>,
    /// One earlier, to go on with.
    pub earlier: Option<Earlier>,
    /// Where it may write; its own empty folder when nobody chose one.
    pub folder: Option<PathBuf>,
    pub patience: Patience,
}

/// Where on this computer the conversations have what they need.
#[derive(Clone)]
pub struct Places {
    pub private: PathBuf,
    pub rooms: PathBuf,
}

type Judge = Arc<dyn Fn(&str) -> Rights + Send + Sync>;
pub type Lead<'a> = &'a dyn Fn(Command) -> std::io::Result<Held>;

#[derive(Default)]
struct Inside {
    all: BTreeMap<ulid::Ulid, Arc<Talking>>,
    watched: bool,
}

#[derive(Default)]
pub struct Talks {
    inside: Arc<Mutex<Inside>>,
}

fn held<T>(one: &Mutex<T>) -> MutexGuard<'_, T> {
    one.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Talking {
    pub fn at(&self) -> String {
        held(&self.at).to_string()
    }

    pub fn fill(&self, field: Field) {
        *held(&self.field) = field;
    }

    fn keep(&self, private: &Path) {
        let (session, again) = self
            .open
            .read(|talk| (talk.session().map(str::to_owned), talk.can_be_resumed()));
        let Some(session) = session.filter(|_| again) else {
            return;
        };
        let mut kept = held(&self.kept);
        if kept.as_ref() == Some(&session) {
            return;
        }
        let one = Earlier {
            talk: self.id,
            client: self.client.to_owned(),
            name: self.name.clone(),
            session: session.clone(),
            folder: self.folder.clone(),
            title: self.title.clone(),
            of: self.of.clone(),
            at: self.at(),
        };
        if kept::keep(private, &self.plugin, one).is_ok() {
            *kept = Some(session);
        }
    }
}

impl Talks {
    pub fn of(&self, plugin: &str) -> Vec<Arc<Talking>> {
        let inside = held(&self.inside);
        let theirs = inside.all.values().filter(|one| one.plugin == plugin);
        theirs.cloned().collect()
    }

    /// One of its own, or none: a plugin is never told that another has it.
    pub fn one(&self, plugin: &str, id: Id) -> Result<Arc<Talking>, Refused> {
        let inside = held(&self.inside);
        let one = inside.all.get(&id.0).filter(|one| one.plugin == plugin);
        one.cloned().ok_or(Refused::Missing)
    }

    pub fn begin(
        &self,
        asked: Asked,
        places: &Places,
        lead: Lead<'_>,
        judge: Judge,
        tell: Tell,
    ) -> Result<Arc<Talking>, Refused> {
        let mut inside = held(&self.inside);
        let runs = |one: &&Arc<Talking>| one.open.is_running();
        let running = inside.all.values().filter(runs).count();
        let theirs = |one: &&Arc<Talking>| one.plugin == asked.plugin && one.open.is_running();
        let theirs = inside.all.values().filter(theirs).count();
        if running >= OPEN_AT_MOST || theirs >= OPEN_EACH_AT_MOST {
            return Err(Refused::Full);
        }
        let again = asked.earlier.as_ref().map(|one| one.talk.0);
        if again.is_some_and(|id| inside.all.get(&id).is_some_and(|one| one.open.is_running())) {
            return Err(Refused::Busy);
        }
        // Before anything is opened, so even a Tisty that falls right after knows it talked.
        kept::talks(&places.private, &asked.plugin).map_err(|_| Refused::Failed)?;
        let id = match &asked.earlier {
            Some(earlier) => earlier.talk,
            None => Id(ulid::Ulid::generate()),
        };
        let own = places.rooms.join(id.0.to_string());
        let folder = match asked.earlier.as_ref().map(|one| one.folder.clone()) {
            Some(folder) => folder,
            None => asked.folder.unwrap_or_else(|| own.join("work")),
        };
        // Where it starts it reads how to behave, so no other conversation may have written there.
        let room = own.join("start");
        std::fs::create_dir_all(&folder).map_err(|_| Refused::Failed)?;
        std::fs::create_dir_all(&room).map_err(|_| Refused::Failed)?;
        let at = Arc::new(Mutex::new(jiff::Timestamp::now()));
        let said = Arc::clone(&at);
        let opening = Opening {
            way: asked.way,
            program: asked.program,
            room,
            errand: Errand::Talk {
                folder: folder.clone(),
                resume: asked.earlier.map(|one| one.session),
            },
            patience: asked.patience,
        };
        let tell = Box::new(move || {
            *held(&said) = jiff::Timestamp::now();
            tell();
        });
        let open = Open::begin(opening, lead, tell).map_err(|_| Refused::NotRunning)?;
        let one = Arc::new(Talking {
            id,
            plugin: asked.plugin,
            client: asked.way.client,
            name: asked.name,
            title: asked.title,
            of: asked.of,
            folder,
            open,
            field: Mutex::default(),
            at,
            kept: Mutex::default(),
        });
        inside.all.insert(id.0, Arc::clone(&one));
        if !std::mem::replace(&mut inside.watched, true) {
            let (inside, private) = (Arc::downgrade(&self.inside), places.private.clone());
            std::thread::spawn(move || watched(&inside, &private, &judge));
        }
        Ok(one)
    }
}

/// While anything is open, what a plugin may do is asked again: a permission taken back ends what it let in, with no
/// need for the plugin or the agent to say another word.
fn watched(inside: &Weak<Mutex<Inside>>, private: &Path, judge: &Judge) {
    loop {
        std::thread::sleep(LOOKED_AFTER);
        let Some(inside) = inside.upgrade() else {
            return;
        };
        let all: Vec<Arc<Talking>> = {
            let mut inside = held(&inside);
            if inside.all.is_empty() {
                inside.watched = false;
                return;
            }
            inside.all.values().cloned().collect()
        };
        let mut over: BTreeMap<&str, usize> = BTreeMap::new();
        for one in all.iter().rev() {
            let may = judge(&one.plugin);
            if may.open {
                one.keep(private);
            }
            let mut gone = !may.open;
            if !one.open.is_running() {
                let many = over.entry(&one.plugin).or_default();
                *many += 1;
                gone |= *many > OVER_EACH_AT_MOST;
            }
            if gone {
                one.open.end();
                let all = &mut held(&inside).all;
                // One gone on with since keeps its name, and is not this one.
                if all.get(&one.id.0).is_some_and(|now| Arc::ptr_eq(now, one)) {
                    all.remove(&one.id.0);
                }
            } else if !may.send && one.open.read(|talk| talk.answers() == Some(By::Plugin)) {
                one.open.with(Talk::stop);
            }
        }
    }
}

#[cfg(test)]
#[path = "held_test.rs"]
mod tests;
