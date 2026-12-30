//! How a place stands on this computer. Nothing else looks at the disk of one: a single look inside a distribution
//! that is stopped starts it.

use std::cell::OnceCell;
use std::io::ErrorKind;
use std::path::{Component, Path, PathBuf};

use tisty_plugin::calls::files::{PlaceKind, PlaceState};
use tisty_plugin::closed::{self, Shut};
use tisty_plugin::placed::{Distro, Placed};

use crate::platform::{Current, Distros, Facts};
use crate::plugin_bridge::own_folders::{OwnFolders, settled};
use crate::wiring::places::{Registered, distro_home};

/// The Linux distributions of this computer, as the system tells of them.
#[derive(Clone, Copy)]
pub struct Linux<'a> {
    pub registered: &'a dyn Fn() -> Vec<Registered>,
    pub running: &'a dyn Fn() -> Vec<String>,
    /// The home inside one. It is asked only of one that runs.
    pub inside: &'a dyn Fn(&Registered) -> Option<PathBuf>,
}

/// This computer, as a place is judged on it.
pub struct Here<'a> {
    pub home: PathBuf,
    pub env: &'a dyn Fn(&str) -> Option<PathBuf>,
    own: &'a dyn Fn(&Path) -> bool,
    linux: Linux<'a>,
    seen: OnceCell<Vec<(Registered, bool)>>,
}

/// No variable of this computer says anything inside a distribution.
fn unsaid(_: &str) -> Option<PathBuf> {
    None
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stood {
    pub state: PlaceState,
    /// Where it is read. None when nothing of it may be.
    pub real: Option<PathBuf>,
}

impl Stood {
    fn shut(state: PlaceState) -> Self {
        Self { state, real: None }
    }
}

impl<'a> Here<'a> {
    pub fn with(
        home: PathBuf,
        env: &'a dyn Fn(&str) -> Option<PathBuf>,
        own: &'a dyn Fn(&Path) -> bool,
        linux: Linux<'a>,
    ) -> Self {
        Self {
            home,
            env,
            own,
            linux,
            seen: OnceCell::new(),
        }
    }

    /// Each distribution, and whether it runs. Looked at once, and only when something is in one.
    pub fn distros(&self) -> &[(Registered, bool)] {
        self.seen.get_or_init(|| {
            let all = (self.linux.registered)();
            if all.is_empty() {
                return Vec::new();
            }
            let running = (self.linux.running)();
            all.into_iter()
                .map(|one| {
                    let runs = running.contains(&one.name);
                    (one, runs)
                })
                .collect()
        })
    }

    fn found(&self, distro: &Distro) -> Option<&(Registered, bool)> {
        self.distros()
            .iter()
            .find(|(one, _)| one.id == distro.id && one.name == distro.name)
    }

    /// The distribution a path leads into, by its words and those of the links on its way: looking at one that is
    /// stopped would start it. `Err` when nobody knows it.
    pub fn into(&self, at: &Path) -> Result<Option<&(Registered, bool)>, ()> {
        let Some(name) = leads_into(at, &|one| std::fs::read_link(one).ok()) else {
            return Ok(None);
        };
        let mut all = self.distros().iter();
        all.find(|(one, _)| one.name.to_lowercase() == name)
            .map(Some)
            .ok_or(())
    }

    /// The one answer everything that reads or writes in a place asks for, right before it does.
    pub fn stands(&self, place: &Placed) -> Stood {
        let distro = match &place.distro {
            Some(distro) => match self.found(distro) {
                None => return Stood::shut(PlaceState::Unset),
                Some((_, false)) => return Stood::shut(PlaceState::Stopped),
                Some((one, true)) => Some(one),
            },
            None => None,
        };
        // A drive of the network says it leads there only by where it was seen to lead.
        for at in [&place.at, &place.real] {
            match self.into(at) {
                Ok(None) => {}
                Ok(Some((one, _))) if distro.is_some_and(|its| its.id == one.id) => {}
                _ => return Stood::shut(PlaceState::Moved),
            }
        }
        let real = match place.at.canonicalize() {
            Ok(real) => real,
            Err(why) if why.kind() == ErrorKind::PermissionDenied => {
                return Stood::shut(PlaceState::Barred);
            }
            Err(_) => return Stood::shut(PlaceState::Missing),
        };
        // It leads elsewhere by a link that was not there, or what may not be reached came to be there.
        if !same(&real, &place.real) || self.barred(&real, place.kind) {
            return Stood::shut(PlaceState::Moved);
        }
        match opens(&real, place.kind) {
            Ok(true) => {}
            Ok(false) => return Stood::shut(PlaceState::Missing),
            Err(why) if why.kind() == ErrorKind::PermissionDenied => {
                return Stood::shut(PlaceState::Barred);
            }
            Err(_) => return Stood::shut(PlaceState::Missing),
        }
        let inside = place.suggested.as_ref().is_some_and(|told| told.inside);
        let moved = match distro.filter(|_| inside) {
            Some(one) => (self.linux.inside)(one).is_none_or(|home| place.moved(&home, &unsaid)),
            None => place.moved(&self.home, self.env),
        };
        Stood {
            state: match moved {
                true => PlaceState::Moved,
                false => PlaceState::Ready,
            },
            real: Some(real),
        }
    }

    /// What no yes opens: Tisty's own folders, and where a program keeps passwords or keys.
    pub fn barred(&self, real: &Path, kind: PlaceKind) -> bool {
        (self.own)(real) || closed::path(real, kind == PlaceKind::Folder) == Some(Shut::Keys)
    }

    /// Where it is, links followed, or where it would be once it is there. None when no yes opens it.
    pub fn reaches(&self, at: &Path, kind: PlaceKind) -> Option<PathBuf> {
        let real = settled(at);
        let shut = |one: &Path| self.barred(one, kind);
        (at.is_absolute() && !shut(at) && !shut(&real)).then_some(real)
    }

    /// Where the suggestions are looked for inside a distribution that runs.
    pub fn home_in(&self, distro: &Registered) -> Option<PathBuf> {
        (self.linux.inside)(distro)
    }
}

const MOST_LINKS: usize = 40;

fn leads_into(at: &Path, link: &dyn Fn(&Path) -> Option<PathBuf>) -> Option<String> {
    let mut at = at.to_owned();
    for _ in 0..MOST_LINKS {
        if let Some(name) = named_in(&at) {
            return Some(name);
        }
        let mut here = PathBuf::new();
        let mut parts = at.components();
        let next = parts.by_ref().find_map(|part| {
            here.push(part);
            let to = matches!(part, Component::Normal(_)).then(|| link(&here))??;
            Some(match (to.is_absolute(), here.parent()) {
                (false, Some(folder)) => folder.join(to),
                _ => to,
            })
        });
        at = next?.join(parts.as_path());
    }
    None
}

// \\wsl.localhost\Ubuntu\home, however it is written.
fn named_in(at: &Path) -> Option<String> {
    let said = shown(at).replace('/', "\\").to_lowercase();
    let rest = [r"\\wsl.localhost\", r"\\wsl$\"]
        .iter()
        .find_map(|root| said.strip_prefix(root))?;
    rest.split('\\').next().map(str::to_owned)
}

// A folder that was not there yet may come with another case where the system sets none apart.
pub fn same(one: &Path, other: &Path) -> bool {
    let folded = |one: &Path| one.to_string_lossy().to_lowercase();
    one == other || (Current::NAMES_FOLD_CASE && folded(one) == folded(other))
}

// macOS tells what a folder is and still does not let in, so only opening it says.
fn opens(real: &Path, kind: PlaceKind) -> std::io::Result<bool> {
    let told = std::fs::metadata(real)?;
    match kind {
        PlaceKind::Folder if told.is_dir() => std::fs::read_dir(real).map(|_| true),
        PlaceKind::Files if told.is_file() => std::fs::File::open(real).map(|_| true),
        _ => Ok(false),
    }
}

/// A path as the person writes it, without what Windows puts before one it resolved.
pub fn shown(at: &Path) -> String {
    let said = at.to_string_lossy();
    match said.strip_prefix(r"\\?\UNC\") {
        Some(rest) => format!(r"\\{rest}"),
        None => said.strip_prefix(r"\\?\").unwrap_or(&said).to_owned(),
    }
}

/// Whatever `look` asks, answered by this computer as it is now.
pub fn on_this_computer<T>(look: impl FnOnce(&Here<'_>) -> T) -> Option<T> {
    let var = |name: &str| std::env::var_os(name).map(PathBuf::from);
    let home = var(<Current as Facts>::HOME_VAR)?;
    let folders = OwnFolders::default();
    let own = |at: &Path| folders.hold(at) || folders.are(at);
    let (registered, running) = (|| Current.registered(), || Current.running());
    let inside = |one: &Registered| distro_home(&one.name, one.uid).map(|home| home.home);
    let linux = Linux {
        registered: &registered,
        running: &running,
        inside: &inside,
    };
    let here = Here::with(home, &var, &own, linux);
    Some(look(&here))
}

#[cfg(test)]
#[path = "standing_test.rs"]
mod tests;
