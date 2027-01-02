//! The options of a menu that wait for what a document says, for which folder it is or for how a mirror stands,
//! judged with no plugin asked.

use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};

use tisty_core::api::documents::selecting::{Selection, Sight};
use tisty_core::api::syncing::mirror::Book;
use tisty_core::cache::Cache;
use tisty_core::event::DeviceId;
use tisty_core::model::{FolderId, Kept};
use tisty_core::{Paths, State};
use tisty_plugin::bars::{OfFolders, OfMirrors, When};
use tisty_plugin::calls::files::PlaceKind;
use tisty_plugin::contributes::{Bar, BarItem};
use tisty_plugin::record::Installed;

use crate::plugins::door::mirrors::StandsNow;
use crate::plugins::door::reach::doc_reached;
use crate::plugins::kept::approved::Approved;
use crate::plugins::kept::folders::Given;
use crate::plugins::kept::found::{doc_named, folders_up};
use crate::plugins::kept::items::Items;
use crate::plugins::kept::mirrors::here::given_for;
use crate::plugins::kept::mirrors::kept;
use crate::plugins::kept::selected::selection;
use crate::plugins::running::cards::folder_of;
use crate::plugins::running::items::readers;
use crate::{Session, held};

/// What a menu opens on: a document with the folder it is in, or a folder.
struct Under<'a> {
    kept: Option<&'a Kept>,
    folder: Option<FolderId>,
}

impl Under<'_> {
    fn itself(&self) -> Option<FolderId> {
        self.folder.filter(|_| self.kept.is_none())
    }

    fn is_root(&self, state: &State) -> bool {
        let folder = self.itself().and_then(|id| state.folders.get(&id));
        folder.is_some_and(|one| one.parent.is_none())
    }

    fn holds(&self, state: &State, one: &Kept) -> bool {
        match (self.kept, self.folder) {
            (Some(kept), _) => kept.id == one.id,
            (None, Some(folder)) => {
                folders_up(state, folder_of(state, one)).contains(&folder.to_string())
            }
            (None, None) => false,
        }
    }
}

struct Ground<'a> {
    state: &'a State,
    paths: &'a Paths,
    computer: &'a DeviceId,
    cache: OnceCell<Option<Cache>>,
    book: OnceCell<Option<Book>>,
}

impl<'a> Ground<'a> {
    fn new(state: &'a State, paths: &'a Paths, computer: &'a DeviceId) -> Self {
        Self {
            state,
            paths,
            computer,
            cache: OnceCell::new(),
            book: OnceCell::new(),
        }
    }

    fn cache(&self) -> Option<&Cache> {
        let open = || Cache::open(self.paths.cache()).ok().flatten();
        self.cache.get_or_init(open).as_ref()
    }

    fn book(&self) -> Option<&Book> {
        let open = || Book::open(&self.paths.mirrors(), &tisty_core::machine::here()?).ok();
        self.book.get_or_init(open).as_ref()
    }

    fn under(&self, at: Bar, id: &str) -> Option<Under<'a>> {
        match at {
            Bar::Doc => {
                let kept = doc_named(self.state, id)?;
                Some(Under {
                    kept: Some(kept),
                    folder: folder_of(self.state, kept),
                })
            }
            Bar::Folder => Some(Under {
                kept: None,
                folder: Some(id.parse().ok()?),
            }),
            _ => None,
        }
    }

    fn is_as_asked(&self, record: &Installed, when: &When, kept: Option<&Kept>) -> bool {
        let Some(asked) = &when.filter else {
            return true;
        };
        let read = serde_json::from_value(asked.clone()).ok();
        let read = read.and_then(|filter| selection(filter, &|_| None, "when").ok());
        let (Some(kept), Some(read)) = (kept, read) else {
            return false;
        };
        let only = Selection {
            docs: [kept.id].into(),
            ..read
        };
        let sight = Sight {
            state: self.state,
            root: &self.paths.docs(),
            cache: self.cache(),
            computer: self.computer,
            plugin: &record.id,
            reaches: &|one| doc_reached(self.state, record, one),
        };
        !only.over(&sight).picked.is_empty()
    }

    fn stand(&self, record: &Installed, under: &Under<'_>) -> Option<OfMirrors> {
        let places = crate::plugins::kept::placed::read(&self.paths.private(), &record.id).ok()?;
        let gives = |place: &str, ways| {
            let one = places
                .get(place)
                .filter(|one| one.kind == PlaceKind::Folder);
            one.is_some_and(|one| given_for(&one.uses, ways))
        };
        let here = kept::Here {
            state: self.state,
            root: &self.paths.docs(),
            cache: self.cache(),
            computer: self.computer,
            book: self.book()?,
            gives: &gives,
        };
        here.stand(&StandsNow::of(record), &|one| under.holds(self.state, one))
    }

    fn met(
        &self,
        records: &[Installed],
        (at, id): (Bar, &str),
        (given, items): (&Given<'_>, &Items),
        bars: impl Fn(&Installed) -> Vec<BarItem>,
    ) -> BTreeMap<String, Vec<String>> {
        let Some(under) = self.under(at, id) else {
            return BTreeMap::new();
        };
        let readers = readers(self.state, records, at, id);
        let over = under.folder.and_then(|folder| given.over(folder));
        let reading = records.iter().filter(|one| readers.contains(&one.id));
        reading
            .map(|record| {
                let shown = over.is_some_and(|(_, plugin)| plugin == record.id);
                let stands = OnceCell::new();
                let stood = || *stands.get_or_init(|| self.stand(record, &under));
                let holds = |bar: &str, when: &When| {
                    let there = when.folder.is_none_or(|asked| match asked {
                        OfFolders::Chosen => shown,
                        OfFolders::Root => under.is_root(self.state),
                        OfFolders::Told => under
                            .itself()
                            .is_some_and(|folder| items.goes_in(record, bar, folder)),
                    });
                    there
                        && self.is_as_asked(record, when, under.kept)
                        && when.mirror.is_none_or(|asked| stood() == Some(asked))
                };
                let here = bars(record).into_iter().filter(|one| {
                    let when = one.when.as_ref().filter(|when| when.looks());
                    one.at == at && when.is_some_and(|when| holds(&one.id, when))
                });
                (record.id.clone(), here.map(|one| one.id).collect())
            })
            .collect()
    }
}

/// The options that wait for a document or a folder such as this one, by plugin. One left out does not show.
#[tauri::command(async)]
pub fn plugin_bars_met(
    session: tauri::State<'_, Mutex<Session>>,
    approved: tauri::State<'_, Approved>,
    items: tauri::State<'_, Items>,
    at: Bar,
    id: String,
    plugins: BTreeSet<String>,
) -> BTreeMap<String, Vec<String>> {
    let (state, paths, computer) = {
        let now = held(&session);
        let computer = now.config.device_id.clone();
        (Arc::clone(&now.state), now.paths.clone(), computer)
    };
    let cache = paths.plugins();
    let mut records = approved.records();
    records.retain(|one| plugins.contains(&one.id));
    let given = Given::read(&state, &paths.private(), &cache);
    let ground = Ground::new(&state, &paths, &computer);
    ground.met(&records, (at, &id), (&given, &items), |record| {
        let manifest = crate::plugins::kept::approved::approved_manifest(&cache, record);
        manifest.map_or_else(Vec::new, |one| one.contributes.bars)
    })
}

#[cfg(test)]
#[path = "bars_test.rs"]
mod tests;
