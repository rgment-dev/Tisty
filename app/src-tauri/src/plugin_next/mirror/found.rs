//! The files with words that there are in a folder outside, and where in Tisty what comes of them may go.

use std::io::{ErrorKind, Read};
use std::path::{Path, PathBuf};

use tisty_core::State;
use tisty_core::api::sharing::veiled::{Seal, VeilKey};
use tisty_core::api::syncing::mirror::{Lands, Outside, Texts, Why};
use tisty_core::api::syncing::{agents, holes};
use tisty_core::event::Whose;
use tisty_core::model::Kept;
use tisty_plugin::bridge::{Kind, Target, reaches};
use tisty_plugin::calls::files::PlaceKind;
use tisty_plugin::media;
use tisty_plugin::record::Installed;

use super::here::Ground;
use crate::folder_open;
use crate::plugin_bridge::lacks;
use crate::plugins::kept::found::folders_up;
use crate::plugins::kept::placed::standing::{Here as Computer, same, shown};

const BACK: &str = "mirror.in";
/// How many files one folder brings. Past them it is not a folder of notes, and each round looks at every one.
pub const MOST_FILES: usize = 2_000;
const MOST_LOOKED: usize = 20_000;
const DEEPEST: usize = 32;
/// Enough to tell a program or a picture whose name says nothing.
const PEEKED: u64 = 512;
/// What a program calls a file it has not ended.
const HALFWAY: &[&str] = &[
    "tmp",
    "temp",
    "part",
    "partial",
    "crdownload",
    "download",
    "swp",
];

pub struct Found<'a> {
    pub ground: &'a Ground<'a>,
    pub state: &'a State,
    key: Option<VeilKey>,
    doors: lacks::Doors,
}

impl<'a> Found<'a> {
    pub fn of(ground: &'a Ground<'a>, state: &'a State) -> Self {
        let private = ground.private();
        // The key is made the first time, and only for a mirror that brings.
        let brings = state
            .mirrors()
            .any(|one| one.union.is_some_and(|one| one.comes));
        Self {
            ground,
            state,
            key: brings.then(|| VeilKey::here(&private).ok()).flatten(),
            doors: lacks::Doors::here(&private),
        }
    }
}

impl Outside for Found<'_> {
    fn texts(&self, by: &Whose, place: &str, root: &Path, inside: &str) -> Result<Texts, Why> {
        let on = self.ground.computer();
        let guarded = |at: &Path| self.doors.unasked(Some(&on.home), at).is_some();
        // Choosing a folder the system guards already asked about it, so only others are asked about here.
        let chosen = guarded(root);
        let asks = Asks {
            unasked: &|at| !chosen && guarded(at),
            comes: &|at| self.ground.brings(by, place, at),
        };
        texts(on, root, inside, asks)
    }

    fn takes(&self, whose: &Whose, lands: Lands) -> bool {
        let record = self.ground.record(whose);
        record.is_some_and(|record| takes(self.state, record, lands))
    }

    fn keeps(&self, whose: &Whose, kept: &Kept) -> bool {
        let record = self.ground.record(whose);
        record.is_some_and(|record| super::keeps(self.state, record, kept))
    }

    fn bears(&self) -> bool {
        true
    }

    fn seal(&self, about: String) -> Option<Seal> {
        self.key.as_ref().map(|key| key.seal(about))
    }
}

/// Whether what a mirror of this plugin brings may go to that folder: one that is there, not put away, not of an
/// assistant, and where the person lets it bring.
pub fn takes(state: &State, record: &Installed, lands: Lands) -> bool {
    let open = |at| {
        state.folders.contains_key(&at)
            && !agents::holds_folder(state, at)
            && folder_open(state, at, true).is_ok()
    };
    let folders = folders_up(state, lands.folder);
    let target = Target::Doc {
        folders: &folders,
        root: None,
        held_back: false,
        kind: Kind::DOC,
    };
    lands.folder.is_none_or(open) && reaches(record, BACK, target)
}

#[derive(Clone, Copy)]
struct Asks<'a> {
    unasked: &'a dyn Fn(&Path) -> bool,
    /// Whether the person said that such a file comes.
    comes: &'a dyn Fn(&Path) -> bool,
}

struct Walk<'a> {
    on: &'a Computer<'a>,
    asks: Asks<'a>,
    looked: usize,
    found: Texts,
}

fn texts(on: &Computer<'_>, root: &Path, inside: &str, asks: Asks<'_>) -> Result<Texts, Why> {
    let mut at = root.to_owned();
    let steps = inside.split('/').filter(|step| !step.is_empty());
    for step in steps {
        at.push(step);
        let told = std::fs::symlink_metadata(&at).map_err(|why| missed(&why))?;
        let kind = match told.is_dir() {
            true => PlaceKind::Folder,
            false => PlaceKind::Files,
        };
        if on.barred(&at, kind) {
            return Err(Why::Barred);
        }
        if told.is_symlink() || std::fs::read_link(&at).is_ok() {
            return Err(Why::Linked);
        }
        if (asks.unasked)(&at) {
            return Err(Why::Shut);
        }
    }
    if !is_itself(&at) {
        return Err(Why::Linked);
    }
    let mut walk = Walk {
        on,
        asks,
        looked: 0,
        found: Texts::default(),
    };
    if at.is_file() {
        walk.one(at);
        return Ok(walk.found);
    }
    std::fs::read_dir(&at).map_err(|why| missed(&why))?;
    walk.through(&at, 0);
    Ok(walk.found)
}

fn missed(why: &std::io::Error) -> Why {
    match why.kind() {
        ErrorKind::PermissionDenied => Why::Shut,
        _ => Why::NoPlace,
    }
}

/// Whether it leads nowhere else, by a link or by another way to write it.
fn is_itself(at: &Path) -> bool {
    at.canonicalize()
        .is_ok_and(|real| same(Path::new(&shown(&real)), at))
}

impl Walk<'_> {
    fn through(&mut self, folder: &Path, deep: usize) {
        let Ok(all) = std::fs::read_dir(folder) else {
            return;
        };
        if !is_itself(folder) {
            return;
        }
        let names = all
            .flatten()
            .filter_map(|one| one.file_name().into_string().ok());
        let mut names: Vec<String> = names.filter(|name| counts(name)).collect();
        names.sort();
        for name in names {
            if self.found.more {
                return;
            }
            self.looked += 1;
            if self.looked > MOST_LOOKED {
                self.found.more = true;
                return;
            }
            let at = folder.join(&name);
            let Ok(told) = std::fs::symlink_metadata(&at) else {
                continue;
            };
            // A junction says it is a folder, and still leads elsewhere.
            if told.is_symlink() || std::fs::read_link(&at).is_ok() {
                continue;
            }
            if told.is_file() {
                self.one(at);
            } else if told.is_dir()
                && deep < DEEPEST
                && !self.on.barred(&at, PlaceKind::Folder)
                && !(self.asks.unasked)(&at)
            {
                self.through(&at, deep + 1);
            }
        }
    }

    fn one(&mut self, at: PathBuf) {
        let name = at.file_name().unwrap_or_default().to_string_lossy();
        if !worded(&name) || !(self.asks.comes)(&at) || self.on.barred(&at, PlaceKind::Files) {
            return;
        }
        if media::of(&name) == media::OTHER && !peeked(&at) {
            return;
        }
        match self.found.files.len() < MOST_FILES {
            true => self.found.files.push(at),
            false => self.found.more = true,
        }
    }
}

/// Whether a name below a folder is looked at: not what a program hides, nor what it has not ended.
pub fn counts(name: &str) -> bool {
    let ending = name
        .rsplit_once('.')
        .map(|(_, ending)| ending.to_lowercase());
    let halfway = ending.is_some_and(|ending| HALFWAY.contains(&&*ending));
    let odd = name.trim() != name || name.contains(|one: char| one.is_control() || one == '\\');
    !(name.starts_with(['.', '~']) || name.ends_with('~') || halfway || odd)
}

/// Whether its ending says that it has words, or says nothing.
pub fn worded(name: &str) -> bool {
    const OF_WORDS: &[&str] = &["json", "jsonl", "toml", "xml", "yaml"];
    let media = media::of(name);
    let told = media.strip_prefix("application/");
    media == media::OTHER
        || media.starts_with("text/")
        || told.is_some_and(|one| OF_WORDS.contains(&one))
}

// One the cloud left behind would come down to be looked at, and it waits as any other does.
fn peeked(at: &Path) -> bool {
    if holes::a_hole(at) {
        return true;
    }
    let mut first = Vec::new();
    let read = std::fs::File::open(at).and_then(|one| one.take(PEEKED).read_to_end(&mut first));
    read.is_ok() && !first.contains(&0)
}

#[cfg(test)]
#[path = "found_test.rs"]
mod tests;
