//! The agents the person added on this computer, the only ones a plugin may talk with. Nobody but the person writes here, and
//! none of it travels: a command named on one computer would run on another.

use std::collections::{BTreeMap, BTreeSet};
use std::io::{Error, ErrorKind, Result};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

const FILE: &str = "talk-agents.json";
const SENT: &str = "talk-agents-sent.json";

/// Where a conversation may write when it opens.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Works {
    /// An empty folder of Tisty's, another for each.
    #[default]
    Apart,
    In(PathBuf),
    /// The person says each time.
    Asks,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Limits {
    /// Minutes with nobody saying anything before it closes.
    pub rests: u32,
    /// Minutes an answer may take, without those it waits for the person.
    pub answers: u32,
    /// Messages a plugin may send in a day with no person behind.
    pub alone: u32,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            rests: 30,
            answers: 10,
            alone: 20,
        }
    }
}

/// What was seen as it was tried. It is worth only for the very command it was tried with.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Tried {
    pub print: String,
    /// Whether Tisty can tell that it asks before it acts.
    pub asks: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Added {
    pub id: String,
    pub name: String,
    pub command: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub works: Works,
    #[serde(default)]
    pub limits: Limits,
    /// Those that may talk with it. One that is new may with none.
    #[serde(default)]
    pub plugins: BTreeSet<String>,
    #[serde(default)]
    pub on: bool,
    #[serde(default)]
    pub tried: Option<Tried>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct All {
    /// Whether any plugin may open any of them.
    #[serde(default)]
    pub on: bool,
    #[serde(default)]
    pub agents: Vec<Added>,
}

impl Added {
    pub fn print(&self, program: &Path) -> String {
        print(&self.command, &self.args, program)
    }

    /// Whether that program, as it is told to start now, was seen to ask first.
    pub fn asks(&self, program: &Path) -> bool {
        let tried = self.tried.as_ref();
        tried.is_some_and(|tried| tried.asks && tried.print == self.print(program))
    }
}

/// Another command, another parameter or another program under its name is another agent, of which nothing was seen.
pub fn print(command: &str, args: &[String], program: &Path) -> String {
    let mut all = Sha256::new();
    for one in [command, &program.to_string_lossy()]
        .into_iter()
        .chain(args.iter().map(String::as_str))
    {
        all.update(one.len().to_le_bytes());
        all.update(one);
    }
    let print = all.finalize();
    print.iter().map(|one| format!("{one:02x}")).collect()
}

impl All {
    pub fn open_to(&self, plugin: &str) -> impl Iterator<Item = &Added> {
        let open = |one: &&Added| self.on && one.on && one.plugins.contains(plugin);
        self.agents.iter().filter(open)
    }
}

// One writer at a time, or one of two would lose what the other had just written.
static WRITING: Mutex<()> = Mutex::new(());

fn whole<T: Default + for<'a> Deserialize<'a>>(at: &Path) -> Result<T> {
    match std::fs::read(at) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(Error::from),
        Err(why) if why.kind() == ErrorKind::NotFound => Ok(T::default()),
        Err(why) => Err(why),
    }
}

fn write(at: &Path, all: &impl Serialize) -> Result<()> {
    if let Some(folder) = at.parent() {
        std::fs::create_dir_all(folder)?;
    }
    tisty_core::store::write_atomic(at, &serde_json::to_vec_pretty(all)?).map_err(Error::other)
}

/// One that cannot be read is told and never taken for none, or the next change would write over it.
pub fn all(private: &Path) -> Result<All> {
    whole(&private.join(FILE))
}

pub fn change<T>(private: &Path, with: impl FnOnce(&mut All) -> T) -> Result<T> {
    let _one = WRITING.lock().unwrap_or_else(PoisonError::into_inner);
    let mut now = all(private)?;
    let told = with(&mut now);
    write(&private.join(FILE), &now)?;
    Ok(told)
}

/// A plugin that goes takes its leave with it: one that comes back begins with none.
pub fn forget(private: &Path, plugin: &str) -> Result<()> {
    taken_from(private, plugin).map(|_| ())
}

/// Takes a plugin off every agent, and says which it had.
pub fn taken_from(private: &Path, plugin: &str) -> Result<Vec<String>> {
    let names = |one: &Added| one.plugins.contains(plugin);
    match all(private) {
        // One that cannot be read opens nothing, and keeps nobody from taking a plugin away.
        Err(why) if broken(&why) => return Ok(Vec::new()),
        Err(why) => return Err(why),
        Ok(all) if !all.agents.iter().any(names) => return Ok(Vec::new()),
        Ok(_) => {}
    }
    change(private, |all| {
        let mut had = Vec::new();
        for one in &mut all.agents {
            if one.plugins.remove(plugin) {
                had.push(one.id.clone());
            }
        }
        had
    })
}

fn broken(why: &Error) -> bool {
    matches!(
        why.kind(),
        ErrorKind::InvalidData | ErrorKind::UnexpectedEof
    )
}

#[derive(Debug, Serialize, Deserialize)]
struct Sent {
    day: String,
    /// Whether nobody knows how many went that day, so no more do.
    #[serde(default)]
    lost: bool,
    /// By plugin, and then by agent.
    each: BTreeMap<String, BTreeMap<String, u32>>,
}

impl Sent {
    const fn of(day: String, lost: bool) -> Self {
        let each = BTreeMap::new();
        Self { day, lost, each }
    }

    fn read(at: &Path, day: String) -> Result<Self> {
        match std::fs::read(at) {
            Err(why) if why.kind() == ErrorKind::NotFound => Ok(Self::of(day, false)),
            Err(why) => Err(why),
            Ok(bytes) => Ok(match serde_json::from_slice::<Self>(&bytes) {
                Ok(sent) if sent.day == day => sent,
                Ok(_) => Self::of(day, false),
                Err(_) => Self::of(day, true),
            }),
        }
    }

    fn many(&mut self, plugin: &str, agent: &str) -> &mut u32 {
        let theirs = self.each.entry(plugin.to_owned()).or_default();
        theirs.entry(agent.to_owned()).or_default()
    }
}

/// Has a plugin send one more to an agent, if the day still holds one. The agent is asked for with the turn taken, so a leave
/// the person was taking back is no leave. Counted before it goes, so no crash gives it back.
/// `None` when the day is full.
pub fn one_more<T, E>(
    private: &Path,
    plugin: &str,
    day: jiff::civil::Date,
    agent: impl FnOnce(&All) -> std::result::Result<Added, E>,
    send: impl FnOnce() -> std::result::Result<T, E>,
) -> Result<Option<std::result::Result<T, E>>> {
    let _one = WRITING.lock().unwrap_or_else(PoisonError::into_inner);
    let agent = match agent(&all(private)?) {
        Ok(agent) => agent,
        Err(why) => return Ok(Some(Err(why))),
    };
    let at = private.join(SENT);
    let mut sent = Sent::read(&at, day.to_string())?;
    if sent.lost {
        // Written, so that it is known which day was lost and the next begins anew.
        write(&at, &sent)?;
        return Ok(None);
    }
    let many = sent.many(plugin, &agent.id);
    if *many >= agent.limits.alone {
        return Ok(None);
    }
    *many += 1;
    write(&at, &sent)?;
    let told = send();
    if told.is_err() {
        let many = sent.many(plugin, &agent.id);
        *many = many.saturating_sub(1);
        write(&at, &sent)?;
    }
    Ok(Some(told))
}

#[cfg(test)]
#[path = "added_test.rs"]
mod tests;
