//! The passwords and keys that would leave with what a mirror writes, or come with what it brings: what the person said
//! of them, read each time as they may take it back, and those they are still to be asked about. The plugin learns neither.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::Mutex;

use tauri::Manager;
use tisty_core::api::sharing::veiled::{self, Hides, Seal, VeilKey};
use tisty_core::api::syncing::mirror::{
    Act, Arriving, Book, Foreseen, Keys, Leaving, Thing, Why, unsigned,
};
use tisty_core::event::Whose;
use tisty_core::{Paths, State};
use tisty_plugin::bridge::holds;
use tisty_plugin::calls::Refused;
use tisty_plugin::calls::secrets::PASS;
use tisty_plugin::record::Installed;

use super::clashes::{self, Asks, ClashTold, Table, may_answer, on_table};
use super::list::Looked;
use crate::plugin_mirroring::{Wake, noted, wake};
use crate::plugin_passing::{self, Holding, Readers, Source, SourceKind, Toward, Word, kept};
use crate::plugins::kept::approved::Approved;
use crate::{Answer, Refusal, Session};

/// Some that go to one place, or come from it, for the person to say of all of them at once.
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
pub struct KeysHere {
    paths: Paths,
    plugins: BTreeMap<Whose, Installed>,
    /// What the person calls each place.
    titles: BTreeMap<(Whose, String), String>,
    /// Whether the agents of the person read their documents, as they do until it is known.
    agents: Cell<bool>,
    /// Who reads what each plugin brings or is given, looked for once and only when there is a password.
    readers: RefCell<BTreeMap<(Whose, Toward), Option<Readers>>>,
    unsaid: RefCell<BTreeMap<String, One>>,
}

impl KeysHere {
    pub fn new(
        paths: Paths,
        plugins: BTreeMap<Whose, Installed>,
        titles: BTreeMap<(Whose, String), String>,
    ) -> Self {
        Self {
            paths,
            plugins,
            titles,
            agents: Cell::new(true),
            readers: RefCell::default(),
            unsaid: RefCell::default(),
        }
    }

    pub fn looks(&self, state: &State) {
        self.agents.set(!state.assistants.is_empty());
        self.readers.take();
    }

    fn readers(&self, by: &Whose, record: &Installed, toward: Toward) -> Option<Readers> {
        let mut all = self.readers.borrow_mut();
        let one = all.entry((by.clone(), toward));
        one.or_insert_with(|| Readers::in_a_round(&self.paths, record, (toward, self.agents.get())))
            .clone()
    }

    fn key(&self) -> Result<VeilKey, Why> {
        VeilKey::here(&self.paths.private()).map_err(|_| Why::Failed)
    }

    fn from(&self, (by, place): (&Whose, &str), root: &Path, toward: Toward) -> Source {
        let title = self.titles.get(&(by.clone(), place.to_owned()));
        Source {
            toward,
            place: kept::source_of(place),
            title: title.cloned().unwrap_or_default(),
            mark: root.to_string_lossy().into_owned(),
            kind: SourceKind::Folder,
            stays: true,
        }
    }

    fn leaves(&self, what: &Leaving<'_>) -> Result<One, Why> {
        let (by, _, place) = unsigned(what.from).ok_or(Why::Unread)?;
        let about = clashes::named_by(what.from, what.doc, what.at, what.part);
        let toward = match what.turned {
            true => Toward::Shaped,
            false => Toward::Out,
        };
        // Two readings of the same bytes would not show the same ones.
        let keys = match what.words.contains(&0) {
            true => Default::default(),
            false => {
                let words = veiled::words(what.words);
                veiled::prints(&words, Hides::Known, &self.key()?, &about)
            }
        };
        Ok(One {
            from: self.from((&by, place), what.root, toward),
            plugin: by.plugin,
            what: Holding {
                about,
                title: inside(what.root, what.at),
                found: veiled::told(what.words),
                keys,
            },
        })
    }

    /// What the person said of it, or that it is not theirs to say.
    fn said_of(&self, what: &Leaving<'_>, one: &One) -> Result<Option<Word>, Why> {
        let (private, from) = (self.paths.private(), &one.from);
        if !what.turned {
            let said = plugin_passing::said_going_out(&private, &one.plugin, from, &one.what);
            return Ok(said);
        }
        let (by, ..) = unsigned(what.from).ok_or(Why::Unread)?;
        let record = self.plugins.get(&by).ok_or(Why::Off)?;
        let now = (self.readers(&by, record, from.toward)).ok_or(Why::Failed)?;
        let its = (from, Some(&one.what));
        let said = plugin_passing::said_in_a_round(&private, record, its, &now);
        match said.is_none() && !holds(record, PASS) {
            true => Err(Why::Secret),
            false => Ok(said),
        }
    }

    /// Whether the person said nothing yet of the passwords that come from there.
    pub fn told_nothing(&self, name: &str) -> bool {
        let unsaid = self.unsaid.borrow();
        let one = unsaid.get(name);
        one.is_some_and(|one| one.from.toward.into_tisty())
    }

    fn asks(&self, one: One) {
        let mut unsaid = self.unsaid.borrow_mut();
        unsaid.insert(one.what.about.clone(), one);
    }
}

fn inside(root: &Path, at: &Path) -> String {
    let file = at.strip_prefix(root).unwrap_or(at);
    file.to_string_lossy().replace('\\', "/")
}

impl Keys for KeysHere {
    fn let_out(&self, what: &Leaving<'_>) -> Result<(), Why> {
        let one = self.leaves(what)?;
        if one.what.keys.is_empty() {
            return Err(Why::Secret);
        }
        match self.said_of(what, &one)? {
            Some(Word::AsIs) => Ok(()),
            Some(_) => Err(Why::Secret),
            None => {
                self.asks(one);
                Err(Why::Keys)
            }
        }
    }

    fn let_in(&self, what: &Arriving<'_>) -> Result<Seal, Why> {
        let (by, _, place) = unsigned(what.from).ok_or(Why::Unread)?;
        let record = self.plugins.get(&by).ok_or(Why::Off)?;
        let (key, about) = (
            self.key()?,
            clashes::named_by(what.from, what.doc, what.at, None),
        );
        let seal = key.seal(what.about());
        let text = String::from_utf8_lossy(what.words);
        let prints = |words: &str| {
            let mut all = veiled::prints(words, what.hides, &key, &about);
            if what.whole.is_some() {
                let left = what.in_sight(words);
                all.extend(left.iter().map(|one| key.print(&about, one.as_bytes())));
            }
            all
        };
        let keys = prints(&text);
        if what.whole.is_none() && keys.is_empty() {
            return Ok(seal);
        }
        // Whoever reads the document has read those there already, but not a plugin that turns it.
        let had = prints(what.had);
        if what.whole != Some(Why::Marked) && !what.turned && keys.is_subset(&had) {
            return Ok(Seal::open());
        }
        let now = (self.readers(&by, record, Toward::In)).ok_or(Why::Failed)?;
        let private = self.paths.private();
        let toward = match what.whole {
            None => Toward::In,
            Some(Why::Marked) => Toward::Marked,
            Some(_) => Toward::Showing,
        };
        let from = self.from((&by, place), what.root, toward);
        let mut one = Holding {
            about,
            title: inside(what.root, what.at),
            found: what.found(),
            keys,
        };
        let said = |from: &Source, one: &Holding| {
            plugin_passing::said_in_a_round(&private, record, (from, Some(one)), &now)
        };
        // What they said of those that can be covered holds while they say nothing of these.
        let of_others = what.whole.and_then(|_| {
            let from = self.from((&by, place), what.root, Toward::In);
            said(&from, &one).filter(|word| match word {
                Word::LeftOut => !one.keys.is_empty(),
                Word::AsIs => toward == Toward::Showing,
                Word::Covered => false,
            })
        });
        // Covering them all would take from the document the ones the person has in it, so they say it of that very file.
        let takes = !one.keys.is_disjoint(&had);
        let mut lost = BTreeSet::new();
        if toward == Toward::Marked {
            lost = had.difference(&one.keys).cloned().collect();
            one.keys.extend(lost.iter().cloned());
            one.keys.insert(key.print(&one.about, b"marked"));
        }
        let of_it = kept::said_of_it(&private, &record.id, &from, &one);
        let left = matches!(of_it, Some((Word::LeftOut, _)));
        let enough = |word: &Word| match word {
            Word::Covered => !takes || of_it == Some((Word::Covered, true)),
            Word::AsIs => lost.is_empty() || of_it == Some((Word::AsIs, true)),
            Word::LeftOut => true,
        };
        let word = said(&from, &one).filter(enough);
        match word.or(of_others.filter(|word| !left || *word == Word::LeftOut)) {
            Some(Word::AsIs) => Ok(Seal::open()),
            Some(Word::Covered) => Ok(seal),
            Some(Word::LeftOut) => Err(Why::Secret),
            None => {
                self.asks(One {
                    plugin: by.plugin,
                    from,
                    what: one,
                });
                let waits = holds(record, PASS) || takes || left;
                match (what.whole, waits) {
                    (Some(why), _) => Err(why),
                    (None, true) => Err(Why::Keys),
                    (None, false) => Ok(seal),
                }
            }
        }
    }

    fn left_out(&self, what: &Arriving<'_>) -> bool {
        let Some((by, _, place)) = unsigned(what.from) else {
            return false;
        };
        let about = clashes::named_by(what.from, what.doc, what.at, None);
        [Toward::In, Toward::Marked, Toward::Showing]
            .into_iter()
            .any(|toward| {
                let from = self.from((&by, place), what.root, toward);
                kept::left_out(&self.paths.private(), &by.plugin, &from, &about)
            })
    }
}

/// Whether it waits for what the person says of its passwords, and for nothing else.
pub fn waits(seen: &Foreseen) -> bool {
    matches!(seen.act, Act::Wait(why) if why.of_keys())
}

/// How many passwords of its file came in covered, and since then it goes no way but in.
pub fn covered(book: &Book, one: &Thing<'_>) -> usize {
    let row = book.row(one.spot()).filter(|row| row.doc == one.doc);
    row.map_or(0, |row| row.hid)
}

/// Whether nothing else of it is for the person to say first.
pub fn stands_covered(book: &Book, one: &Thing<'_>, seen: &Foreseen) -> bool {
    let stays = Act::Wait(Why::OnlyBack) == seen.act || Act::Wait(Why::NotOut) == seen.act;
    let still = stays || matches!(seen.act, Act::Rest | Act::Note);
    still && covered(book, one) > 0
}

impl Table<'_> {
    fn with_keys(&self) -> impl Iterator<Item = (usize, &Foreseen, String)> {
        let all = self.seen.iter().zip(&self.things).enumerate();
        let all = all.map(|(nth, (seen, one))| (nth, seen, clashes::name(one.from, seen)));
        all.filter(|(nth, seen, name)| {
            let came = stands_covered(self.book, &self.things[*nth], seen);
            waits(seen) || (came && self.ground.keys().told_nothing(name))
        })
    }

    pub(super) fn keys_told(&self, doc: &str) -> Vec<ClashTold> {
        let its = self.with_keys().filter(|(_, seen, _)| seen.doc == doc);
        its.map(|(nth, seen, review)| ClashTold {
            by: self.by(nth),
            file: self.place(nth).1,
            asks: match (waits(seen), self.ground.keys().told_nothing(&review)) {
                (false, _) => Asks::Covered,
                (true, true) => Asks::KeysIn,
                (true, false) => Asks::Keys,
            },
            covered: covered(self.book, &self.things[nth]),
            review,
        })
        .collect()
    }

    pub(super) fn asks_of_keys(&self, review: &str) -> bool {
        self.with_keys().any(|(_, _, name)| name == review)
    }

    /// The one that is named, and after it all the others that are to go to that very place, or to come from it.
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
        let of = |one: &One| {
            let from = &one.from;
            (one.plugin.clone(), from.place.clone(), from.toward)
        };
        let beside = |one: &One| of(one) == of(&first);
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
    let said = plugin_passing::kept_of(app, &record, &from, &all[0]).is_some();
    if said {
        noted(app);
        wake(app, Wake::Look);
    }
    Ok(said)
}

#[cfg(test)]
#[path = "keys_test.rs"]
mod tests;
