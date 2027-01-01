//! Where a place is on this computer when a plugin suggests it or the person looks for it, and what it is called. What
//! no yes could open leads nowhere.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use tauri::Manager;
use tisty_plugin::calls::files::{PlaceKind, PlaceUse};
use tisty_plugin::placed::{Distro, Leads, Placed, Suggested, Told, id_of};

use super::standing::Here;
use crate::wiring::places::Registered;
use crate::{Session, held};

/// How many folders one suggestion with a wildcard may offer.
pub const MOST_FOUND: usize = 50;
/// How many names that start so are looked at, to find them.
const MOST_LOOKED: usize = 2_000;

/// What the home folder and a whole drive are called.
pub type Called<'a> = (&'a str, &'a str);

/// The names in the person's language.
pub fn called(app: &tauri::AppHandle) -> Called<'static> {
    let session = app.state::<Mutex<Session>>();
    let lang = crate::native::lang(held(&session).locale.as_deref());
    let said = |key| tisty_core::i18n::t(lang, key);
    (said("core.homeFolder"), said("core.wholeDrive"))
}

// The home folder is called after its owner, which no plugin is to learn.
fn title_of(at: &Path, home: &Path, (called, whole): Called<'_>) -> String {
    let own = at == home || at.canonicalize().ok() == home.canonicalize().ok();
    match at.file_name() {
        Some(name) if !own => name.to_string_lossy().into_owned(),
        // The root of a share may say whose it is.
        None if !own => whole.to_owned(),
        _ => called.to_owned(),
    }
}

/// What a plugin calls a place it suggests, where it is, and what the person is to see it called.
pub type Suggesting<'a> = (&'a str, &'a str, Option<&'a str>);

pub struct Look<'a> {
    pub here: &'a Here<'a>,
    pub called: Called<'a>,
    pub kind: PlaceKind,
    pub uses: &'a [PlaceUse],
    /// Those the person is told that come from a folder.
    pub endings: &'a [String],
}

impl Look<'_> {
    pub fn placed(&self, id: String, at: PathBuf, home: &Path) -> Option<Placed> {
        let real = self.here.reaches(&at, self.kind)?;
        // A drive of the network may be one of its folders, and only where it leads says so.
        let into = self.here.into(&real).ok()?;
        Some(Placed {
            id,
            title: title_of(&at, home, self.called),
            kind: self.kind,
            uses: self.uses.to_vec(),
            distro: into.map(|(one, _)| tied_to(one)),
            real,
            at,
            suggested: None,
            endings: self.endings.to_vec(),
        })
    }

    fn fits(&self, at: &Path) -> bool {
        match std::fs::metadata(at) {
            Ok(told) => match self.kind {
                PlaceKind::Folder => told.is_dir(),
                PlaceKind::Files => told.is_file(),
            },
            Err(_) => true,
        }
    }

    /// What one suggestion is here, or in a distribution. What no yes could open is left out, and nobody is told.
    pub fn suggested(
        &self,
        (name, said, title): Suggesting<'_>,
        inside: Option<&Registered>,
        stopped: &mut BTreeSet<String>,
    ) -> Vec<Placed> {
        let unsaid = |_: &str| None;
        let found = Suggested::read(said).and_then(|one| match inside {
            Some(distro) => {
                let home = self.here.home_in(distro)?;
                Some((one.leads(&home, &unsaid)?, home))
            }
            None => Some((
                one.leads(&self.here.home, self.here.env)?,
                self.here.home.clone(),
            )),
        });
        let Some((leads, home)) = found else {
            return Vec::new();
        };
        let (Leads::To(at) | Leads::Among(at, _)) = &leads;
        // It may lead into a distribution of its own, by its variable or by a link.
        let into = match (inside, self.here.into(at)) {
            (Some(one), _) => Some(one),
            (None, Ok(None)) => None,
            (None, Ok(Some((one, true)))) => Some(one),
            (None, Ok(Some((one, false)))) => {
                stopped.insert(one.name.clone());
                return Vec::new();
            }
            (None, Err(())) => return Vec::new(),
        };
        let all = match leads {
            Leads::To(at) => vec![(None, at)],
            Leads::Among(folder, starts) => among(&folder, &starts),
        };
        let distro = into.map(tied_to);
        all.into_iter()
            // Each one a wildcard finds may be a link of its own.
            .filter(|(_, at)| match self.here.into(at) {
                Ok(Some((led, _))) => into.is_some_and(|one| one.id == led.id),
                Ok(None) => into.is_none() || inside.is_some(),
                Err(()) => false,
            })
            .filter(|(_, at)| self.fits(at))
            .filter_map(|(found, at)| {
                let id = id_of(name, inside.map(|one| one.name.as_str()), found.as_deref());
                let new = self.placed(id, at, &home)?;
                // Those a wildcard finds are told apart by the names of their folders alone.
                let title = title.filter(|_| found.is_none());
                Some(Placed {
                    title: title.map_or_else(|| new.title.clone(), str::to_owned),
                    suggested: Some(Told {
                        name: name.to_owned(),
                        at: said.to_owned(),
                        inside: inside.is_some(),
                    }),
                    ..new
                })
                .map(|one| Placed {
                    distro: distro.clone().or_else(|| one.distro.clone()),
                    ..one
                })
            })
            .take(MOST_FOUND)
            .collect()
    }
}

fn among(folder: &Path, starts: &str) -> Vec<(Option<String>, PathBuf)> {
    let Ok(all) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut names: Vec<String> = all
        .flatten()
        .filter_map(|one| one.file_name().into_string().ok())
        .filter(|name| name.starts_with(starts) && name.len() > starts.len())
        .take(MOST_LOOKED)
        .collect();
    names.sort();
    names
        .into_iter()
        .map(|name| (Some(name.clone()), folder.join(name)))
        .collect()
}

pub fn tied_to(one: &Registered) -> Distro {
    Distro {
        name: one.name.clone(),
        id: one.id.clone(),
    }
}

#[cfg(test)]
#[path = "led_test.rs"]
mod tests;
