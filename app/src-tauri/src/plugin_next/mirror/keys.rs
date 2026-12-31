//! The passwords and keys that would leave with what a mirror writes: what the person said of them, read each time as
//! they may take it back, and those they are still to be asked about. The plugin learns neither.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Mutex;

use tauri::Manager;
use tisty_core::api::sharing::veiled::{self, Hides, Seal, VeilKey};
use tisty_core::api::syncing::mirror::{Act, Arriving, Foreseen, Keys, Leaving, Why, unsigned};
use tisty_core::event::Whose;
use tisty_plugin::calls::Refused;

use super::clashes::{self, Asks, ClashTold, Table, may_answer, on_table};
use super::list::Looked;
use crate::plugin_mirroring::{Wake, noted, wake};
use crate::plugin_passing::{self, Holding, Source, SourceKind, Toward, Word, kept};
use crate::plugins::kept::approved::Approved;
use crate::{Answer, Refusal, Session};

/// Some that go to one place, for the person to say of all of them at once.
#[derive(Debug)]
pub struct Unsaid {
    pub plugin: String,
    pub from: Source,
    pub all: Vec<Holding>,
}

#[derive(Debug)]
struct One {
    plugin: String,
    from: Source,
    what: Holding,
}

#[derive(Debug)]
pub struct KeysOut {
    private: PathBuf,
    /// What the person calls each place.
    titles: BTreeMap<(Whose, String), String>,
    unsaid: RefCell<BTreeMap<String, One>>,
}

impl KeysOut {
    pub fn new(private: PathBuf, titles: BTreeMap<(Whose, String), String>) -> Self {
        Self {
            private,
            titles,
            unsaid: RefCell::default(),
        }
    }

    fn one(&self, what: &Leaving<'_>) -> Result<One, Why> {
        let (by, _, place) = unsigned(what.from).ok_or(Why::Unread)?;
        let about = clashes::named_by(what.from, what.doc, what.at, what.part);
        let key = VeilKey::here(&self.private).map_err(|_| Why::Failed)?;
        // Two readings of the same bytes would not show the same ones.
        let keys = match what.words.contains(&0) {
            true => Default::default(),
            false => veiled::prints(&veiled::words(what.words), Hides::Known, &key, &about),
        };
        let file = what.at.strip_prefix(what.root).unwrap_or(what.at);
        let title = self.titles.get(&(by.clone(), place.to_owned()));
        Ok(One {
            plugin: by.plugin,
            from: Source {
                toward: Toward::Out,
                place: kept::source_of(place),
                title: title.cloned().unwrap_or_default(),
                mark: what.root.to_string_lossy().into_owned(),
                kind: SourceKind::Folder,
                stays: true,
            },
            what: Holding {
                about,
                title: file.to_string_lossy().replace('\\', "/"),
                found: veiled::told(what.words),
                keys,
            },
        })
    }
}

impl Keys for KeysOut {
    fn let_out(&self, what: &Leaving<'_>) -> Result<(), Why> {
        let one = self.one(what)?;
        if one.what.keys.is_empty() {
            return Err(Why::Secret);
        }
        match plugin_passing::said_going_out(&self.private, &one.plugin, &one.from, &one.what) {
            Some(Word::AsIs) => Ok(()),
            Some(_) => Err(Why::Secret),
            None => {
                let mut unsaid = self.unsaid.borrow_mut();
                unsaid.insert(one.what.about.clone(), one);
                Err(Why::Keys)
            }
        }
    }

    fn let_in(&self, what: &Arriving<'_>) -> Result<Seal, Why> {
        let key = VeilKey::here(&self.private).map_err(|_| Why::Failed)?;
        let about = what.about();
        let prints = |text: &str| veiled::prints(text, what.hides, &key, &about);
        // Whoever reads the document has read those there already.
        let keys = prints(&String::from_utf8_lossy(what.words));
        let had = prints(what.had);
        match keys.is_disjoint(&had) {
            true => Ok(key.seal(about)),
            false if keys.is_subset(&had) => Ok(Seal::open()),
            // Covering them all would take from the document the ones the person has in it.
            false => Err(Why::Secret),
        }
    }
}

/// Whether it waits for what the person says of its passwords, and for nothing else.
pub fn waits(seen: &Foreseen) -> bool {
    seen.act == Act::Wait(Why::Keys)
}

impl Table<'_> {
    fn with_keys(&self) -> impl Iterator<Item = (usize, &Foreseen, String)> {
        let all = self.seen.iter().enumerate();
        all.filter(|(_, seen)| waits(seen))
            .map(|(nth, seen)| (nth, seen, clashes::name(self.things[nth].from, seen)))
    }

    pub(super) fn keys_told(&self, doc: &str) -> Vec<ClashTold> {
        let its = self.with_keys().filter(|(_, seen, _)| seen.doc == doc);
        its.map(|(nth, _, review)| ClashTold {
            review,
            by: self.by(nth),
            file: self.place(nth).1,
            asks: Asks::Keys,
        })
        .collect()
    }

    pub(super) fn asks_of_keys(&self, review: &str) -> bool {
        self.with_keys().any(|(_, _, name)| name == review)
    }

    /// The one that is named, and after it all the others that wait to go to that very place.
    fn unsaid(&self, review: &str) -> Answer<Unsaid> {
        let gone = || Refusal::of("clashGone");
        let mut waiting: Vec<_> = self.with_keys().collect();
        waiting.sort_by_key(|(_, _, name)| name != review);
        let mut held = self.ground.keys().unsaid.take();
        let mut all = waiting.into_iter().filter_map(|(_, seen, name)| {
            let mut one = held.remove(&name)?;
            if seen.part.is_some() {
                // Several of them may be of one file.
                one.what.title = format!("{} · {}", one.what.title, self.title(&seen.doc));
            }
            Some(one)
        });
        let first = all.next().filter(|one| one.what.about == review);
        let first = first.ok_or_else(gone)?;
        let beside =
            |one: &One| (&one.plugin, &one.from.place) == (&first.plugin, &first.from.place);
        let rest: Vec<_> = all.filter(beside).map(|one| one.what).collect();
        Ok(Unsaid {
            plugin: first.plugin,
            from: first.from,
            all: std::iter::once(first.what).chain(rest).collect(),
        })
    }
}

/// Asked in the main window of Tisty, whoever's window it is asked from. Whether they said something.
#[tauri::command]
pub async fn mirror_keys_ask(window: tauri::WebviewWindow, review: String) -> Answer<bool> {
    // It waits for the person, however long they take.
    let asked = tauri::async_runtime::spawn_blocking(move || asked(&window, &review));
    asked.await.map_err(|_| Refusal::of("clashUnread"))?
}

fn asked(window: &tauri::WebviewWindow, review: &str) -> Answer<bool> {
    let app = window.app_handle();
    let session = app.state::<Mutex<Session>>();
    may_answer(window, &session, review)?;
    let Unsaid { plugin, from, all } =
        on_table(&session, Looked::wanted, |table| table.unsaid(review))?;
    let record = app.state::<Approved>().record(&plugin);
    let record = record.ok_or_else(|| Refusal::of("clashGone"))?;
    let stopped = || app.get_webview_window(window.label()).is_none();
    match plugin_passing::asked_in_a_review(app, &record, &all, &from, &stopped) {
        Ok(_) => {}
        Err(Refused::Cancelled) => return Ok(false),
        Err(Refused::Changed) => return Err(Refusal::of("reviewChanged")),
        Err(Refused::Failed) => return Err(Refusal::of("unwritable")),
        Err(_) => return Err(Refusal::of("clashGone")),
    }
    let private = crate::held(&session).paths.private();
    let said = plugin_passing::said_going_out(&private, &plugin, &from, &all[0]).is_some();
    if said {
        noted(app);
        wake(app, Wake::Look);
    }
    Ok(said)
}

#[cfg(test)]
#[path = "keys_test.rs"]
mod tests;
