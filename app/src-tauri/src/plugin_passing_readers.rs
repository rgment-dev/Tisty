//! Who could read a password once a plugin has it, and by what ways it could leave this computer.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use tauri::Manager;
use tisty_core::{Config, Paths};
use tisty_plugin::bridge::holds;
use tisty_plugin::calls::network::{LOCAL, SITE};
use tisty_plugin::calls::secrets::PASS;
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

/// What of a plugin says who reads what it is given, as it stood when it was asked.
#[derive(Debug, Clone)]
pub struct Outlets {
    pub id: String,
    name: String,
    /// Whether it may be given a password as it is.
    pub passes: bool,
    ways: Vec<(&'static str, Way)>,
    talks: bool,
    /// The addresses its permissions name.
    hosts: Vec<String>,
    /// Whether the person gives it addresses one by one.
    asks_sites: bool,
    opens: bool,
    keeps: bool,
    reads: bool,
    travels: bool,
}

impl Outlets {
    /// `holds` is asked of each permission, so whoever keeps account of them may.
    pub fn of(record: &Installed, holds: &dyn Fn(&str) -> bool) -> Self {
        let hosts = record.granted.iter().filter_map(|one| match &one.reach {
            Reach::Hosts(hosts) if one.id != PROGRAMS && holds(&one.id) => Some(hosts),
            _ => None,
        });
        let any = |of: &[&str]| of.iter().any(|one| holds(one));
        Self {
            id: record.id.clone(),
            name: record.name.clone(),
            passes: holds(PASS),
            ways: (WAYS.iter().copied())
                .filter(|(permission, _)| holds(permission))
                .collect(),
            talks: crate::plugins::kept::talked::converses(record),
            hosts: hosts.flatten().cloned().collect(),
            asks_sites: any(&[SITE, LOCAL]),
            opens: holds(OPENS),
            keeps: any(KEEPS),
            reads: any(READS),
            travels: holds(TRAVELS),
        }
    }

    pub fn now(record: &Installed) -> Self {
        Self::of(record, &|permission| holds(record, permission))
    }
}

impl Reader {
    fn of(private: &Path, plugin: &Outlets, toward: Toward) -> Self {
        // What a mirror brought in goes out by another only once the person is asked of that too.
        let mirrored = toward.into_tisty() || toward == Toward::Shaped;
        let asked = |permission: &str| mirrored && permission.starts_with("mirror.");
        let mut ways: BTreeSet<Way> = (plugin.ways.iter())
            .filter(|(permission, _)| !asked(permission))
            .map(|(_, way)| *way)
            .collect();
        if plugin.talks || crate::plugins::kept::talked::ever(private, &plugin.id) {
            ways.insert(Way::Talks);
        }
        // One of these may name several addresses, each parted from the next by a blank.
        let named = plugin.hosts.iter().flat_map(|one| one.split_whitespace());
        let mut sites: BTreeSet<String> = named.map(host_of).collect();
        if plugin.asks_sites {
            sites.extend(crate::plugins::kept::given_sites::sites(
                private, &plugin.id,
            ));
        }
        // What it writes in the address of a link to one of these goes out with nobody asked.
        let opens = match plugin.opens {
            true => crate::plugins::kept::sites::always(private, &plugin.id),
            false => BTreeSet::new(),
        };
        if !opens.is_empty() {
            ways.insert(Way::Sites);
            sites.extend(opens);
        }
        Self {
            name: plugin.name.clone(),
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
            Toward::In | Toward::Marked | Toward::Showing | Toward::Shaped => {
                Self::in_a_round(&paths, &Outlets::now(record), (toward, agents))
            }
            Toward::Read => {
                let all = app.state::<Approved>().records();
                let by = (toward, agents, syncs);
                Some(Self::of(&paths.private(), &Outlets::now(record), &all, by))
            }
        }
    }

    /// Of what a mirror leaves in a document, or its plugin makes a file with. A round has no window to ask, so whoever
    /// asks the person reads it from the disk too: told apart, a yes would be forgotten at once.
    pub fn in_a_round(
        paths: &Paths,
        plugin: &Outlets,
        (toward, agents): (Toward, bool),
    ) -> Option<Self> {
        let config = Config::load(&paths.config_file()).ok()??;
        let community = crate::plugins::kept::community::let_in(&config);
        let all = crate::plugins::running::open::all_wanted(&paths.plugins(), community);
        let by = (toward, agents, config.sync.is_some());
        Some(Self::of(&paths.private(), plugin, &all, by))
    }

    fn of(
        private: &Path,
        plugin: &Outlets,
        all: &[Installed],
        (toward, agents, syncs): (Toward, bool, bool),
    ) -> Self {
        let keeps = toward.into_tisty() || plugin.keeps;
        let others = (all.iter())
            .filter(|one| keeps && one.id != plugin.id)
            .map(Outlets::now)
            .filter(|one| one.reads)
            .map(|one| (one.id.clone(), Reader::of(private, &one, toward)));
        Self {
            own: Reader::of(private, plugin, toward),
            others: others.collect(),
            agents: keeps && agents,
            travels: syncs && (keeps || plugin.travels),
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
