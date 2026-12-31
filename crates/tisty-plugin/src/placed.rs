//! A place outside Tisty the person chose for a plugin: how a plugin suggests one, how it is named and what is kept of it.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::calls::files::{
    LONGEST_PLACE as LONGEST_ID, LONGEST_PLACE_NAME as LONGEST_NAME, PlaceKind, PlaceUse,
};
use crate::manifest::hidden_or_reordering;

pub const MOST_PLACES: usize = 200;
const LONGEST_VARIABLE: usize = 64;
/// What a name of a plugin's never holds, so one it writes is never taken for one Tisty made.
const MADE: char = '@';

/// Whether a plugin may name a suggestion like this.
pub fn names(said: &str) -> bool {
    (1..=LONGEST_NAME).contains(&said.len())
        && said.starts_with(|one: char| one.is_ascii_lowercase())
        && !said.ends_with('-')
        && said
            .chars()
            .all(|one| one.is_ascii_lowercase() || one.is_ascii_digit() || one == '-')
}

/// The id of the place a suggestion becomes, the same on every computer, with the distribution it is in and the
/// folder a wildcard found.
pub fn id_of(name: &str, distro: Option<&str>, found: Option<&str>) -> String {
    let whole = [distro, found]
        .into_iter()
        .flatten()
        .fold(name.to_owned(), |id, one| format!("{id}{MADE}{one}"));
    if whole.chars().count() <= LONGEST_ID {
        return whole;
    }
    let print = crate::package::sha256(whole.as_bytes());
    format!("{name}{MADE}{}", &print[..16])
}

/// Where a plugin suggests to look: {home}/.codex, {env:CODEX_HOME|{home}/.codex}, {home}/.copilot-*.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Suggested {
    base: Base,
    steps: Vec<String>,
    /// How the name of each folder it takes starts, when the last step ends in *.
    wild: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Base {
    Home,
    Variable {
        name: String,
        usual: Option<Vec<String>>,
    },
}

/// Where a suggestion leads on a computer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Leads {
    To(PathBuf),
    /// Each folder in this one whose name starts so.
    Among(PathBuf, String),
}

impl Suggested {
    pub fn read(said: &str) -> Option<Self> {
        let (base, rest) = match said.strip_prefix("{env:") {
            Some(inner) => {
                let ends = shuts(inner)?;
                (variable(&inner[..ends])?, &inner[ends + 1..])
            }
            None => (Base::Home, said.strip_prefix("{home}")?),
        };
        let mut steps = steps(rest)?;
        let wild = match steps.last().is_some_and(|one| one.contains('*')) {
            true => Some(before_the_star(&steps.pop()?)?),
            false => None,
        };
        (!steps.iter().any(|one| one.contains('*'))).then_some(Self { base, steps, wild })
    }

    /// Nothing when it names a variable that is not set and says nothing for that. In a distribution no variable is
    /// known: those of this computer are not its own.
    pub fn leads(&self, home: &Path, env: &dyn Fn(&str) -> Option<PathBuf>) -> Option<Leads> {
        let root = match &self.base {
            Base::Home => home.to_path_buf(),
            Base::Variable { name, usual } => match env(name).filter(|one| one.is_absolute()) {
                Some(root) => root,
                None => joined(home, usual.as_ref()?),
            },
        };
        let at = joined(&root, &self.steps);
        Some(match &self.wild {
            Some(starts) => Leads::Among(at, starts.clone()),
            None => Leads::To(at),
        })
    }
}

fn joined(root: &Path, steps: &[String]) -> PathBuf {
    steps
        .iter()
        .fold(root.to_path_buf(), |at, one| at.join(one))
}

// The brace that closes, past the ones that open and close inside.
fn shuts(said: &str) -> Option<usize> {
    let mut deep = 0;
    said.char_indices().find_map(|(at, one)| {
        match one {
            '{' => deep += 1,
            '}' if deep == 0 => return Some(at),
            '}' => deep -= 1,
            _ => {}
        }
        None
    })
}

fn variable(said: &str) -> Option<Base> {
    let (name, usual) = match said.split_once('|') {
        Some((name, usual)) => (name, Some(steps(usual.strip_prefix("{home}")?)?)),
        None => (said, None),
    };
    let plain = (1..=LONGEST_VARIABLE).contains(&name.len())
        && !name.starts_with(|one: char| one.is_ascii_digit())
        && name
            .bytes()
            .all(|one| one.is_ascii_uppercase() || one.is_ascii_digit() || one == b'_');
    let starred = usual.iter().flatten().any(|one| one.contains('*'));
    (plain && !starred).then(|| Base::Variable {
        name: name.to_owned(),
        usual,
    })
}

fn steps(said: &str) -> Option<Vec<String>> {
    if said.is_empty() {
        return Some(Vec::new());
    }
    let good = |one: &str| {
        !matches!(one, "" | "." | "..")
            && !one.ends_with(['.', ' '])
            && !one.contains(['\\', ':', '~', '?', '"', '<', '>', '|', '{', '}'])
            && !one
                .chars()
                .any(|one| one.is_control() || hidden_or_reordering(one))
    };
    said.strip_prefix('/')?
        .split('/')
        .map(|one| good(one).then(|| one.to_owned()))
        .collect()
}

fn before_the_star(said: &str) -> Option<String> {
    let starts = said.strip_suffix('*')?;
    (starts.contains(char::is_alphabetic) && !starts.contains('*')).then(|| starts.to_owned())
}

/// The endings of files as they are kept and told: in small letters, with no dot before them and each once. None when
/// one says nothing, or could pass for something else where the person reads it.
pub fn endings<'a>(said: impl IntoIterator<Item = &'a str>) -> Option<Vec<String>> {
    let odd = |one: char| {
        one.is_whitespace()
            || one.is_control()
            || hidden_or_reordering(one)
            || ['/', '\\', '*', ','].contains(&one)
    };
    let mut all = Vec::new();
    for one in said {
        let bare = one.trim_start_matches('.').to_lowercase();
        if bare.is_empty() || bare.contains(odd) {
            return None;
        }
        if !all.contains(&bare) {
            all.push(bare);
        }
    }
    Some(all)
}

/// Whether a file of that name has one of those endings. With none said, any does.
pub fn ends_in(endings: &[String], name: &str) -> bool {
    let name = name.to_lowercase();
    let has = |one: &String| {
        let rest = name.strip_suffix(one.as_str());
        rest.and_then(|rest| rest.strip_suffix('.'))
            .is_some_and(|rest| !rest.is_empty())
    };
    endings.is_empty() || endings.iter().any(has)
}

/// The distribution a place is in. Its name alone could be that of another one, made after it was gone.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Distro {
    pub name: String,
    pub id: String,
}

/// One place as it is kept on this computer. Where it is never leaves Tisty.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Placed {
    pub id: String,
    pub title: String,
    pub kind: PlaceKind,
    pub uses: Vec<PlaceUse>,
    /// Where the person was told it is.
    pub at: PathBuf,
    /// Where that was, links followed, when they said yes.
    pub real: PathBuf,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub suggested: Option<Told>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub distro: Option<Distro>,
    /// Of the files a mirror brings from this folder, when the person was told that only those come.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub endings: Vec<String>,
}

/// The suggestion it came from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Told {
    pub name: String,
    pub at: String,
    /// Whether it was looked for inside the distribution, and not on this computer.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub inside: bool,
}

impl Placed {
    /// Whether what it was suggested by leads somewhere else now: its variable changed, came or went.
    pub fn moved(&self, home: &Path, env: &dyn Fn(&str) -> Option<PathBuf>) -> bool {
        let Some(told) = &self.suggested else {
            return false;
        };
        let leads = Suggested::read(&told.at).and_then(|one| one.leads(home, env));
        match leads {
            Some(Leads::To(at)) => at != self.at,
            Some(Leads::Among(folder, _)) => self.at.parent() != Some(folder.as_path()),
            None => true,
        }
    }

    /// Whether the person said yes to bring at least the files of those endings.
    pub fn brings(&self, endings: &[String]) -> bool {
        let asked = |one: &String| self.endings.contains(one);
        self.endings.is_empty() || (!endings.is_empty() && endings.iter().all(asked))
    }
}

/// The places of one plugin on this computer.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Places(Vec<Placed>);

impl Places {
    pub fn iter(&self) -> impl Iterator<Item = &Placed> {
        self.0.iter()
    }

    pub fn get(&self, id: &str) -> Option<&Placed> {
        self.0.iter().find(|one| one.id == id)
    }

    /// Whether there is room for all of these.
    pub fn fits(&self, new: &[Placed]) -> bool {
        let more = new.iter().filter(|one| self.get(&one.id).is_none());
        self.0.len() + more.count() <= MOST_PLACES
    }

    /// Keeps what the person said yes to. The same folder keeps what it already could do; another one starts anew.
    pub fn keep(&mut self, mut new: Placed) {
        match self.0.iter_mut().find(|one| one.id == new.id) {
            Some(old) => {
                if old.real == new.real && old.distro == new.distro && old.kind == new.kind {
                    // What comes from it is what the person read the last time they were asked about that.
                    if !new.uses.contains(&PlaceUse::In) {
                        new.endings.clone_from(&old.endings);
                    }
                    let more: Vec<_> = old
                        .uses
                        .iter()
                        .copied()
                        .filter(|one| !new.uses.contains(one))
                        .collect();
                    new.uses.extend(more);
                }
                *old = new;
            }
            None => self.0.push(new),
        }
    }

    pub fn forget(&mut self, id: &str) -> bool {
        let before = self.0.len();
        self.0.retain(|one| one.id != id);
        self.0.len() < before
    }
}

#[cfg(test)]
#[path = "placed_test.rs"]
mod tests;
