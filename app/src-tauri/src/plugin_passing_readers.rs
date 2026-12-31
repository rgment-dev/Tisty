//! Who could read a password once a plugin has it, and by what ways it could leave this computer.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use tauri::Manager;
use tisty_core::{Config, Paths};
use tisty_plugin::bridge::holds;
use tisty_plugin::calls::network::{LOCAL, SITE};
use tisty_plugin::manifest::Reach;
use tisty_plugin::programs_here::PROGRAMS;
use tisty_plugin::record::Installed;

use super::Toward;
use crate::plugins::kept::approved::Approved;
use crate::{Session, held};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Way {
    /// It talks with an agent, or did.
    Talks,
    Sites,
    /// It publishes documents.
    Shares,
    /// It runs scripts.
    Runs,
    /// It writes files outside Tisty.
    Writes,
}

const WAYS: &[(&str, Way)] = &[
    ("talks.open", Way::Talks),
    ("talks.send", Way::Talks),
    ("network.fetch", Way::Sites),
    (SITE, Way::Sites),
    (LOCAL, Way::Sites),
    ("network.signIn", Way::Sites),
    ("share.folio", Way::Shares),
    ("share.provider", Way::Shares),
    ("processes.run", Way::Runs),
    ("processes.keep", Way::Runs),
    ("agents.hooks", Way::Runs),
    ("linked.write", Way::Writes),
    ("linked.resolve", Way::Writes),
    ("agents.write", Way::Writes),
    ("agents.resolve", Way::Writes),
    ("mirror.out", Way::Writes),
    ("mirror.obeyed", Way::Writes),
    ("mirror.runnable", Way::Writes),
];

/// What leaves words in Tisty, where others read them.
const KEEPS: &[&str] = &[
    "docs.write",
    "docs.add",
    "docs.organize",
    "blocks.write",
    "tasks.write",
    "tasks.change",
    "files.add",
    "reviews.propose",
];

const READS: &[&str] = &[
    "docs.read",
    "docs.private",
    "tasks.read",
    "tasks.journal",
    "files.attached",
    "files.attached-content",
    "history.read",
    "reviews.read",
];

const TRAVELS: &str = "store.synced";
const OPENS: &str = "ui.open";

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reader {
    pub name: String,
    pub ways: BTreeSet<Way>,
    /// Those of its manifest, those the person gave it and those it opens without asking.
    pub sites: BTreeSet<String>,
}

impl Reader {
    fn of(private: &Path, record: &Installed, toward: Toward) -> Self {
        // What a mirror brought in goes out by another only once the person is asked of that too.
        let asked = |permission: &str| {
            matches!(toward, Toward::In | Toward::Shaped) && permission.starts_with("mirror.")
        };
        let mut ways: BTreeSet<Way> = WAYS
            .iter()
            .filter(|(permission, _)| !asked(permission))
            .filter(|(permission, _)| holds(record, permission))
            .map(|(_, way)| *way)
            .collect();
        if crate::plugins::kept::talked::talks(private, record) {
            ways.insert(Way::Talks);
        }
        let named = record.granted.iter().filter_map(|one| match &one.reach {
            Reach::Hosts(hosts) if one.id != PROGRAMS && holds(record, &one.id) => Some(hosts),
            _ => None,
        });
        // One of these may name several addresses, each parted from the next by a blank.
        let named = named.flatten().flat_map(|one| one.split_whitespace());
        let mut sites: BTreeSet<String> = named.map(host_of).collect();
        if holds(record, SITE) || holds(record, LOCAL) {
            sites.extend(crate::plugins::kept::given_sites::sites(
                private, &record.id,
            ));
        }
        // What it writes in the address of a link to one of these goes out with nobody asked.
        let opens = match holds(record, OPENS) {
            true => crate::plugins::kept::sites::always(private, &record.id),
            false => BTreeSet::new(),
        };
        if !opens.is_empty() {
            ways.insert(Way::Sites);
            sites.extend(opens);
        }
        Self {
            name: record.name.clone(),
            ways,
            sites,
        }
    }

    fn within(&self, then: &Self) -> bool {
        self.ways.is_subset(&then.ways) && self.sites.is_subset(&then.sites)
    }
}

fn host_of(said: &str) -> String {
    let at = url::Url::parse(said).ok();
    at.and_then(|at| at.host_str().map(str::to_owned))
        .unwrap_or_else(|| said.to_owned())
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Readers {
    /// The plugin that asks for it.
    pub own: Reader,
    /// By their ids, those that read what it may write in Tisty.
    pub others: BTreeMap<String, Reader>,
    /// Whether the agents of the person read it there too.
    pub agents: bool,
    /// Whether it goes to their other computers.
    pub travels: bool,
}

impl Readers {
    /// Nothing while nobody can tell.
    pub fn now(app: &tauri::AppHandle, record: &Installed, toward: Toward) -> Option<Self> {
        let (paths, agents, syncs) = {
            let session = app.state::<Mutex<Session>>();
            let session = held(&session);
            (
                session.paths.clone(),
                !session.state.assistants.is_empty(),
                session.config.sync.is_some(),
            )
        };
        match toward {
            // In a folder of the person's anything of theirs reads it, and no plugin more than it already did.
            Toward::Out => Some(Self::default()),
            Toward::In => Self::of_documents(&paths, record, agents),
            Toward::Shaped => Some(Self::of_shaper(&paths.private(), record)),
            Toward::Read => {
                let all = app.state::<Approved>().records();
                let by = (toward, agents, syncs);
                Some(Self::of(&paths.private(), record, &all, by))
            }
        }
    }

    /// Of what a mirror leaves in a document. A round has no window to ask, so whoever asks the person reads it from the
    /// disk too: told apart, a yes would be forgotten at once.
    pub fn of_documents(paths: &Paths, record: &Installed, agents: bool) -> Option<Self> {
        let config = Config::load(&paths.config_file()).ok()??;
        let community = crate::plugins::kept::community::let_in(&config);
        let all = crate::plugins::running::open::all_wanted(&paths.plugins(), community);
        let by = (Toward::In, agents, config.sync.is_some());
        Some(Self::of(&paths.private(), record, &all, by))
    }

    /// Of a document its plugin makes a file with. Whoever else reads the document has read it there already.
    pub fn of_shaper(private: &Path, record: &Installed) -> Self {
        Self {
            own: Reader::of(private, record, Toward::Shaped),
            ..Self::default()
        }
    }

    fn of(
        private: &Path,
        record: &Installed,
        all: &[Installed],
        (toward, agents, syncs): (Toward, bool, bool),
    ) -> Self {
        let any = |record: &Installed, of: &[&str]| of.iter().any(|one| holds(record, one));
        let keeps = toward == Toward::In || any(record, KEEPS);
        let others = all
            .iter()
            .filter(|one| keeps && one.id != record.id && any(one, READS))
            .map(|one| (one.id.clone(), Reader::of(private, one, toward)));
        Self {
            own: Reader::of(private, record, toward),
            others: others.collect(),
            agents: keeps && agents,
            travels: syncs && (keeps || holds(record, TRAVELS)),
        }
    }

    /// Whether any of them could take it off this computer. An agent sends what it reads to whoever answers for it.
    pub fn may_send(&self) -> bool {
        let sends = |one: &Reader| !one.ways.is_empty();
        self.agents || sends(&self.own) || self.others.values().any(sends)
    }

    /// Whether nobody reads it now that did not then, nor by a way that was not told.
    pub fn within(&self, then: &Self) -> bool {
        let known = |(id, one): (&String, &Reader)| {
            let was = then.others.get(id);
            was.is_some_and(|was| one.within(was))
        };
        self.own.within(&then.own)
            && self.others.iter().all(known)
            && (then.agents || !self.agents)
            && (then.travels || !self.travels)
    }
}

#[cfg(test)]
#[path = "plugin_passing_readers_test.rs"]
mod tests;
