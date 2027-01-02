use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use tauri::{AppHandle, Manager};
use tisty_core::api::programs::held_drafts::{self, HeldDrafts};
use tisty_core::event::Whose;
use tisty_plugin::record::Installed;

use crate::plugins::kept::approved::Approved;
use crate::plugins::kept::synced::whose;

mod keeping;
mod said;

pub(crate) use keeping::{Keeping, accepting};
pub(crate) use said::{is_of, times};

/// What every call of the family moves for who watches it.
pub(crate) const AREA: &str = "drafts";
const LOOSE: &str = "~loose";

/// The one keeper of what plugins hold on this computer: two of them would not know what the other told a page.
pub struct Drafts {
    pub(crate) held: HeldDrafts,
    /// One save at a time: two of the same draft would each write it.
    pub(crate) saves: Mutex<()>,
    /// Those whose drafts of the run before were looked at.
    begun: Mutex<BTreeSet<String>>,
    /// The windows the person closed without saving, with the plugins whose words went: one still on its way goes too.
    unsaved: Mutex<BTreeMap<String, BTreeSet<String>>>,
    app: AppHandle,
    saves_alone: SavesAlone,
}

/// What Tisty saves with no page asking, for whoever answers the calls: it is judged as they are.
#[derive(Clone, Copy)]
pub struct SavesAlone {
    /// What a plugin held when Tisty was cut or closed.
    pub left: fn(&AppHandle, &Installed),
    /// What every page that is open holds, for as long as that while.
    pub open: fn(&AppHandle, Duration),
    /// What a window that went held in its pages.
    pub window: fn(&AppHandle, &str),
}

impl Drafts {
    pub fn of(app: AppHandle, paths: &tisty_core::Paths, saves_alone: SavesAlone) -> Self {
        Self {
            held: HeldDrafts::at(paths),
            saves: Mutex::default(),
            begun: Mutex::default(),
            unsaved: Mutex::default(),
            app,
            saves_alone,
        }
    }

    /// Tisty is about to close, and its pages with it. What does not fit in that while is saved at the next start.
    pub fn all_gone(&self, within: Duration) {
        (self.saves_alone.open)(&self.app, within);
    }

    pub fn window_gone(&self, label: &str) {
        (self.saves_alone.window)(&self.app, label);
    }

    /// Once in each run, and nobody else asks for what that plugin holds until it is done.
    pub(crate) fn begins(&self, key: &str, goes_on: impl FnOnce() -> bool) {
        let mut begun = self.begun.lock().unwrap_or_else(PoisonError::into_inner);
        // One that could not be looked at now is looked at the next time it is asked for.
        if begun.insert(key.to_owned()) && !goes_on() {
            begun.remove(key);
        }
    }

    pub(crate) fn begins_again(&self, key: &str) {
        let mut begun = self.begun.lock().unwrap_or_else(PoisonError::into_inner);
        begun.remove(key);
    }

    fn unwanted(&self, label: &str) -> Vec<String> {
        let of = writer(label, None);
        let went = self.held.unwanted(|page| page.starts_with(&of));
        went.unwrap_or_else(|why| {
            untold("words the person let go of are still held", Some(why));
            Vec::new()
        })
    }

    fn left_unsaved(&self, label: &str) {
        let went = self.unwanted(label);
        let mut unsaved = self.unsaved.lock().unwrap_or_else(PoisonError::into_inner);
        unsaved.entry(label.to_owned()).or_default().extend(went);
    }

    /// Whose words went with that window, once it is gone and says nothing more.
    pub(crate) fn let_go(&self, label: &str) -> BTreeSet<String> {
        let taken = {
            let mut unsaved = self.unsaved.lock().unwrap_or_else(PoisonError::into_inner);
            unsaved.get_mut(label).map(std::mem::take)
        };
        let Some(mut went) = taken else {
            return BTreeSet::new();
        };
        went.extend(self.unwanted(label));
        went
    }
}

/// One installed by hand can take any id, so it never reads what the published one holds.
pub(crate) fn key_of(whose: &Whose) -> String {
    match whose.loose {
        true => loose(&whose.plugin),
        false => whose.plugin.clone(),
    }
}

pub(crate) fn loose(id: &str) -> String {
    format!("{id}{LOOSE}")
}

/// The plugin that name is of.
pub fn id_in(key: &str) -> &str {
    key.strip_suffix(LOOSE).unwrap_or(key)
}

/// All a plugin holds by now, each by its name.
pub fn held_by(paths: &tisty_core::Paths, id: &str) -> Result<Vec<String>, held_drafts::Refused> {
    let drafts = HeldDrafts::at(paths);
    let mut all = Vec::new();
    for key in [id.to_owned(), loose(id)] {
        all.extend(drafts.all(&key)?.into_iter().map(|one| one.id));
    }
    Ok(all)
}

/// A plugin that is gone leaves its words to the person, apart from any plugin that takes its id later. Asked again before
/// one is installed: whoever was there may have been removed by a Tisty that knew nothing of them, or cut halfway.
pub fn left_behind(private: &Path, id: &str) {
    let drafts = HeldDrafts::of(tisty_core::Paths::plugin_drafts_in(private));
    for key in [id.to_owned(), loose(id)] {
        untold(
            "the words a removed plugin held stay where it left them",
            drafts.left_behind(&key).err(),
        );
    }
}

/// The same plugin, installed by hand until now and published from here on, takes along what it holds.
pub fn turned(paths: &tisty_core::Paths, was: &Installed, now: &Installed) {
    let (from, to) = (key_of(&whose(was)), key_of(&whose(now)));
    if from != to {
        let taken = HeldDrafts::at(paths).taken_along(&from, &to);
        untold(
            "the words an updated plugin held stay where it left them",
            taken.err(),
        );
    }
}

/// A document deleted for good takes with it what plugins hold for it.
pub fn purged(paths: &tisty_core::Paths, file: &str) {
    let gone = HeldDrafts::at(paths).purged(file);
    untold("what plugins held for a deleted document stays", gone.err());
}

pub(crate) fn untold(what: &'static str, why: Option<held_drafts::Refused>) {
    use tisty_core::witness::{Fact, channel, warn};
    if let Some(why) = why {
        warn(
            channel::STORE,
            what,
            &[("why", Fact::Why(format!("{why:?}")))],
        );
    }
}

/// Each page is a hand of its own, for one window may show two of the same plugin.
pub(crate) fn writer(label: &str, page: Option<&str>) -> String {
    format!("{label}/{}", page.unwrap_or_default())
}

/// The person was told that the words of a window were not saved, and closed it all the same.
pub fn left_unsaved<R: tauri::Runtime>(app: &AppHandle<R>, label: &str) {
    if let Some(drafts) = app.try_state::<Drafts>() {
        drafts.left_unsaved(label);
    }
}

/// What the run before left of the plugins that are open, whether or not they ask for it.
pub fn all_begun(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        let left = app.state::<Drafts>().saves_alone.left;
        for record in app.state::<Approved>().records() {
            left(&app, &record);
        }
    });
}
