use std::path::Path;
use std::sync::Mutex;
use std::time::Instant;

use serde_json::{Value, json};
use tisty_plugin::calls::files::{FilesList, MOST_LISTED, PlaceKind};
use tisty_plugin::calls::things::{LONGEST_PATH, Thing};
use tisty_plugin::calls::{Fault, Listed, Refused, json as said};
use tisty_plugin::media;
use tisty_plugin::placed::Placed;

use crate::plugins::asking::called::Called;
use crate::plugins::asking::files::{
    Card, LISTS_WITHIN, Wanted, in_a_place, kept_in, place_of, wants,
};
use crate::plugins::kept::placed::reading::{Unasked, reached};
use crate::plugins::kept::placed::standing::{Here, same};

/// How much one call goes through before it hands back what it has, with where to go on.
const MOST_LOOKED: usize = 20_000;
const DEEPEST: usize = 32;

fn card(place: &str, inside: Option<&str>, at: &Path) -> Option<Card> {
    let told = std::fs::symlink_metadata(at)
        .ok()
        .filter(std::fs::Metadata::is_file)?;
    let name = at.file_name()?.to_str()?.to_owned();
    let of = match inside {
        Some(file) => json!({ "place": place, "file": file }),
        None => json!({ "place": place }),
    };
    let changed = told.modified().ok();
    Some(Card {
        // One that cannot be named the way a plugin names it is not there for it.
        of: serde_json::from_value(of).ok()?,
        media: media::of(&name),
        bytes: told.len(),
        changed_at: changed
            .and_then(|at| jiff::Timestamp::try_from(at).ok())
            .map(|at| at.to_string()),
        name,
    })
}

struct Walk<'a> {
    here: &'a Here<'a>,
    place: &'a str,
    endings: Option<Vec<String>>,
    deep: bool,
    after: Vec<String>,
    /// Folders the system would ask the person about, only for looking into them.
    unasked: Unasked<'a>,
    until: Instant,
    stopped: &'a dyn Fn() -> bool,
    found: Vec<Card>,
    looked: usize,
    last: Vec<String>,
}

impl Walk<'_> {
    /// Whether it ended before the end: the page is full, or it looked at enough.
    fn through(&mut self, folder: &Path, way: &mut Vec<String>) -> bool {
        let Ok(all) = std::fs::read_dir(folder) else {
            return false;
        };
        // Put in its place since it was looked at, a link would have led this elsewhere.
        if !folder.canonicalize().is_ok_and(|real| same(&real, folder)) {
            return false;
        }
        let mut names: Vec<String> = all
            .flatten()
            .filter_map(|one| one.file_name().into_string().ok())
            .filter(|name| nameable(name))
            .collect();
        names.sort();
        for name in names {
            way.push(name);
            let full = self.one(folder, way);
            way.pop();
            if full {
                return true;
            }
        }
        false
    }

    fn one(&mut self, folder: &Path, way: &mut Vec<String>) -> bool {
        // On the way to the last one told, it is only gone through again.
        let on_the_way = self.after.starts_with(way);
        if !on_the_way && way.as_slice() < self.after.as_slice() {
            return false;
        }
        if (self.stopped)() {
            return true;
        }
        let Some(name) = way.last().cloned() else {
            return false;
        };
        let at = folder.join(&name);
        let Ok(told) = std::fs::symlink_metadata(&at) else {
            return false;
        };
        let kind = match told.is_dir() {
            true => PlaceKind::Folder,
            false => PlaceKind::Files,
        };
        // A list stops only at what it tells of.
        if self.here.barred(&at, kind) {
            return false;
        }
        if !on_the_way {
            let late = self.looked > 0 && Instant::now() >= self.until;
            let full = self.found.len() >= MOST_LISTED || self.looked >= MOST_LOOKED;
            if full || late {
                return true;
            }
            // What comes after could not be asked for from here.
            if way.iter().map(|one| one.chars().count() + 1).sum::<usize>() > LONGEST_PATH {
                return false;
            }
            self.looked += 1;
            self.last.clone_from(way);
        }
        if told.is_dir() {
            // A junction says it is a folder, and still leads elsewhere.
            let led = std::fs::read_link(&at).is_ok();
            let goes = self.deep && way.len() < DEEPEST && !led && (self.unasked)(&at).is_none();
            return goes && self.through(&at, way);
        }
        if told.is_file()
            && *way != self.after
            && wants(self.endings.as_deref(), &name)
            && let Some(card) = card(self.place, Some(&way.join("/")), &at)
        {
            self.found.push(card);
        }
        false
    }
}

/// Whether a plugin can name it back: what is trimmed or refused in what it says would be another file, or none.
fn nameable(name: &str) -> bool {
    name.trim() == name && !name.contains(|one: char| one.is_control() || one == '\\')
}

fn listed(
    here: &Here<'_>,
    place: &Placed,
    inside: Option<&str>,
    wanted: Wanted,
    unasked: Unasked<'_>,
    stopped: &dyn Fn() -> bool,
) -> Result<Listed<Card>, Refused> {
    let until = Instant::now() + LISTS_WITHIN;
    let at = reached(here, place, inside, unasked)?;
    if !at.is_dir() {
        let one = card(&place.id, inside, &at).ok_or(Refused::Missing)?;
        return Ok(Listed::whole(vec![one]));
    }
    let mut walk = Walk {
        here,
        place: &place.id,
        endings: wanted.endings,
        deep: wanted.deep,
        after: match &wanted.after {
            Some(said) => way_of(said.strip_prefix('/').ok_or(Refused::Invalid)?),
            None => Vec::new(),
        },
        unasked,
        until,
        stopped,
        found: Vec::new(),
        looked: 0,
        last: Vec::new(),
    };
    let mut way = inside.map(way_of).unwrap_or_default();
    let more = walk.through(&at, &mut way);
    if stopped() {
        return Err(Refused::Cancelled);
    }
    let next = more.then(|| format!("/{}", walk.last.join("/")));
    Ok(Listed {
        items: walk.found,
        next,
    })
}

fn way_of(said: &str) -> Vec<String> {
    said.split('/').map(str::to_owned).collect()
}

pub fn list(asked: &Called<'_>) -> Result<Value, Fault> {
    let args = tisty_plugin::calls::read::<FilesList>(asked.args)?;
    let endings = args.endings.0.map(|all| {
        let bare = |one: &str| one.trim_start_matches('.').to_owned();
        all.into_iter().map(|one| bare(one.as_str())).collect()
    });
    let wanted = Wanted {
        endings,
        deep: args.deep.0.unwrap_or(true),
        after: args.after.0.map(|one| one.into_string()),
    };
    if !matches!(args.of, Thing::Place { .. }) {
        let session = tauri::Manager::state::<Mutex<crate::Session>>(asked.app);
        return Ok(said(&kept_in(asked, &session).list(&args.of, &wanted)?)?);
    }
    let (named, inside) = place_of(&args.of)?;
    let all = in_a_place(asked, named, |here, place, unasked| {
        listed(here, place, inside, wanted, unasked, asked.stopped)
    })?;
    Ok(said(&all)?)
}

#[cfg(test)]
#[path = "listing_test.rs"]
pub mod tests;
