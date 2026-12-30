//! What is done with the passwords and keys Tisty finds in what a plugin reads. The person says it, in a window of
//! Tisty's that no plugin opens, changes or answers. Whatever nobody said is covered.

use std::collections::{BTreeMap, HashMap};
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tauri::Manager;
use tisty_core::api::sharing::veiled::Found;
use tisty_plugin::bridge::holds;
use tisty_plugin::calls::Refused;
use tisty_plugin::calls::secrets::PASS;

use crate::plugin_bridge::Approved;
use crate::plugin_capture::only;
use crate::plugin_next::Asked;
use crate::plugin_sends::Who;
use crate::to_window::ToWindow;
use crate::{Answer, Refusal};

#[path = "plugin_passing_kept.rs"]
pub mod kept;
#[path = "plugin_passing_readers.rs"]
mod readers;

use kept::Kept;
use readers::Readers;

const ASKED_IN: &str = "main";
const GLANCE: Duration = Duration::from_millis(100);
/// Past so many in a row that brought nothing, a plugin asks no more until Tisty opens again.
const NOES_IN_A_ROW: usize = 3;
const THINGS_SHOWN: usize = 50;
const KEYS_SHOWN: usize = 20;
/// With more than these it starts again, and asks again.
const MOST_SAID: usize = 10_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Word {
    Covered,
    LeftOut,
    AsIs,
}

/// One thing with something in it that reads as a password.
#[derive(Debug, Clone)]
pub struct Holding {
    /// That very thing as it stands: once it changes, it is another one.
    pub about: String,
    /// What the person knows it by.
    pub title: String,
    pub found: Vec<Found>,
}

/// Where it comes from, and what else will.
#[derive(Debug, Clone)]
pub struct Source {
    pub place: String,
    pub title: String,
    /// Where it leads now.
    pub mark: String,
    pub kind: SourceKind,
    /// Whether it is still there once this is over, so what is said of it may be kept.
    pub stays: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SourceKind {
    Folder,
    Attached,
    #[cfg_attr(not(tisty_flag = "plugin_talks"), allow(dead_code))]
    Talk,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
struct KeyShown {
    named: String,
    line: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
struct ThingShown {
    title: String,
    keys: Vec<KeyShown>,
    more: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Shown {
    ticket: String,
    plugin: Who,
    things: Vec<ThingShown>,
    more: usize,
    from: SourceKind,
    from_title: String,
    readers: Readers,
    /// Whether «as it is» may hold for what comes next too: never when somebody could send it away.
    lasts: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Said {
    word: Word,
    /// The same for what comes next from there.
    lasting: bool,
}

const UNSAID: Said = Said {
    word: Word::Covered,
    lasting: false,
};

struct Question {
    shown: Shown,
    said: Option<Said>,
}

#[derive(Default)]
struct Inside {
    /// One reads at a time: whoever comes after may find it already said.
    taken: bool,
    question: Option<Question>,
    noes: BTreeMap<String, usize>,
    /// What was said of each thing, for the page that asked and no other.
    of_things: HashMap<[String; 3], (Word, Readers)>,
    /// What was said of what comes next from what is kept nowhere.
    of_places: HashMap<[String; 2], Word>,
}

#[derive(Default)]
pub struct Passing {
    inside: Mutex<Inside>,
    moved: Condvar,
}

struct Turn<'a>(&'a Passing);

impl Drop for Turn<'_> {
    fn drop(&mut self) {
        self.0.inside().taken = false;
        self.0.moved.notify_all();
    }
}

#[derive(Clone, Copy)]
struct Heard<'a> {
    tell: &'a dyn Fn(),
    stopped: &'a dyn Fn() -> bool,
    asking: &'a dyn Fn(bool),
}

/// Waiting on the person, for its turn to ask them too.
struct OnThePerson<'a>(&'a dyn Fn(bool));

impl<'a> OnThePerson<'a> {
    fn now(asking: &'a dyn Fn(bool)) -> Self {
        asking(true);
        Self(asking)
    }
}

impl Drop for OnThePerson<'_> {
    fn drop(&mut self) {
        (self.0)(false);
    }
}

/// Who asks: a plugin, and which of its pages.
#[derive(Clone, Copy)]
struct Page<'a> {
    plugin: &'a str,
    page: &'a str,
}

impl Passing {
    fn inside(&self) -> MutexGuard<'_, Inside> {
        self.inside.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn waited<'a>(&'a self, inside: MutexGuard<'a, Inside>) -> MutexGuard<'a, Inside> {
        let waited = self.moved.wait_timeout(inside, GLANCE);
        waited.unwrap_or_else(PoisonError::into_inner).0
    }

    fn turn(&self, stopped: &dyn Fn() -> bool) -> Result<Turn<'_>, Refused> {
        loop {
            if stopped() {
                return Err(Refused::Cancelled);
            }
            let mut inside = self.inside();
            if !inside.taken {
                inside.taken = true;
                return Ok(Turn(self));
            }
            drop(self.waited(inside));
        }
    }

    fn of_thing(&self, page: Page<'_>, about: &str, now: &Readers) -> Option<Word> {
        let key = [page.plugin, page.page, about].map(str::to_owned);
        let mut inside = self.inside();
        let (word, then) = inside.of_things.get(&key)?;
        if *word != Word::AsIs || now.within(then) {
            return Some(*word);
        }
        inside.of_things.remove(&key);
        None
    }

    fn keep(&self, page: Page<'_>, all: &[&Holding], word: Word, readers: &Readers) {
        let mut inside = self.inside();
        if inside.of_things.len() + all.len() > MOST_SAID {
            inside.of_things.clear();
        }
        inside.of_things.extend(all.iter().map(|one| {
            let key = [page.plugin, page.page, &one.about].map(str::to_owned);
            (key, (word, readers.clone()))
        }));
    }

    fn enough(&self, plugin: &str) -> bool {
        let noes = self.inside().noes.get(plugin).copied();
        noes.unwrap_or(0) >= NOES_IN_A_ROW
    }

    /// Up until the person answers. Whoever asked and went away leaves nothing on screen, and that counts as a no: asking
    /// and taking it back over and over would never tire the plugin.
    fn asked(&self, shown: Shown, heard: Heard<'_>) -> Result<Said, Refused> {
        let plugin = shown.plugin.id.clone();
        self.inside().question = Some(Question { shown, said: None });
        (heard.tell)();
        let mut stopped = false;
        let said = loop {
            let inside = self.inside();
            let said = inside.question.as_ref().and_then(|one| one.said);
            if stopped || said.is_some() {
                break said;
            }
            drop(self.waited(inside));
            stopped = (heard.stopped)();
        };
        let mut inside = self.inside();
        inside.question = None;
        match said {
            Some(said) if said.lasting || said.word == Word::AsIs => {
                inside.noes.remove(&plugin);
            }
            _ => *inside.noes.entry(plugin).or_default() += 1,
        }
        drop(inside);
        (heard.tell)();
        match stopped {
            true => Err(Refused::Cancelled),
            false => Ok(said.unwrap_or(UNSAID)),
        }
    }

    fn now(&self) -> Option<Shown> {
        let inside = self.inside();
        let open = inside.question.as_ref().filter(|one| one.said.is_none());
        open.map(|one| one.shown.clone())
    }

    fn answer(&self, ticket: &str, word: Word, lasting: bool) -> bool {
        let mut inside = self.inside();
        let open = inside.question.as_mut();
        let Some(open) = open.filter(|one| one.shown.ticket == ticket && one.said.is_none()) else {
            return false;
        };
        let lasting = lasting && (word != Word::AsIs || open.shown.lasts);
        open.said = Some(Said { word, lasting });
        drop(inside);
        self.moved.notify_all();
        true
    }
}

fn shown(who: Who, all: &[&Holding], from: &Source, readers: &Readers) -> Shown {
    let things = all.iter().take(THINGS_SHOWN).map(|one| ThingShown {
        title: one.title.clone(),
        keys: one
            .found
            .iter()
            .take(KEYS_SHOWN)
            .map(|key| KeyShown {
                named: key.named.clone(),
                line: key.line,
            })
            .collect(),
        more: one.found.len().saturating_sub(KEYS_SHOWN),
    });
    Shown {
        ticket: ulid::Ulid::generate().to_string(),
        plugin: who,
        things: things.collect(),
        more: all.len().saturating_sub(THINGS_SHOWN),
        from: from.kind,
        from_title: from.title.clone(),
        lasts: from.stays && !readers.may_send(),
        readers: readers.clone(),
    }
}

/// What to do with each of those, asking the person for the ones they said nothing of. With no permission, and in what
/// a page only watches, nobody is asked: it is covered.
pub fn said_of(asked: &Asked<'_>, all: &[Holding], from: &Source) -> Result<Vec<Word>, Refused> {
    let covered = || vec![Word::Covered; all.len()];
    if all.is_empty() || !holds(asked.record, PASS) {
        return Ok(covered());
    }
    let passing = asked.app.state::<Passing>();
    let private = {
        let session = asked.app.state::<Mutex<crate::Session>>();
        crate::held(&session).paths.private()
    };
    let who = crate::answers::plugins::who(asked.record);
    let readers = || {
        let record = asked.app.state::<Approved>().record(&asked.record.id);
        let record = record.filter(|now| now.print == asked.record.print && holds(now, PASS));
        record.map(|record| Readers::now(asked.app, &record))
    };
    let door = Asking {
        passing: &passing,
        private: &private,
        readers: &readers,
        heard: Heard {
            tell: &|| tell(asked.app),
            stopped: asked.stopped,
            asking: asked.asking,
        },
    };
    door.said_of(who, asked.page, all, from)
}

struct Asking<'a> {
    passing: &'a Passing,
    private: &'a std::path::Path,
    /// Who could read it now, or nobody when the plugin may no longer have any.
    readers: &'a dyn Fn() -> Option<Readers>,
    heard: Heard<'a>,
}

impl Asking<'_> {
    fn said_of(
        &self,
        who: Who,
        page: Option<&str>,
        all: &[Holding],
        from: &Source,
    ) -> Result<Vec<Word>, Refused> {
        let id = who.id.clone();
        let covered = || Ok(vec![Word::Covered; all.len()]);
        let Some(readers) = (self.readers)() else {
            return covered();
        };
        if let Some(word) = self.of_place(&id, from, &readers) {
            return Ok(vec![word; all.len()]);
        }
        let Some(page) = page else {
            return covered();
        };
        let page = Page { plugin: &id, page };
        let known = |readers: &Readers| -> Vec<Option<Word>> {
            let of = |one: &Holding| self.passing.of_thing(page, &one.about, readers);
            all.iter().map(of).collect()
        };
        if let Some(said) = known(&readers).into_iter().collect() {
            return Ok(said);
        }
        let _waits = OnThePerson::now(self.heard.asking);
        let _turn = self.passing.turn(self.heard.stopped)?;
        // Whoever had the turn before may have asked of this very place.
        let Some(readers) = (self.readers)() else {
            return covered();
        };
        if let Some(word) = self.of_place(&id, from, &readers) {
            return Ok(vec![word; all.len()]);
        }
        let known = known(&readers);
        let unsaid: Vec<&Holding> = std::iter::zip(all, &known)
            .filter(|(_, word)| word.is_none())
            .map(|(one, _)| one)
            .collect();
        let mut word = Word::Covered;
        if !unsaid.is_empty() && !self.passing.enough(&id) {
            let question = shown(who, &unsaid, from, &readers);
            let said = self.passing.asked(question, self.heard);
            if said.is_err() {
                // Given up with nobody answering, it is as closed: asked again in a loop, it would only pester them.
                self.passing.keep(page, &unsaid, Word::Covered, &readers);
            }
            let said = said?;
            word = self.settled(&id, from, said, &readers);
            self.passing.keep(page, &unsaid, word, &readers);
        }
        Ok(known.into_iter().map(|one| one.unwrap_or(word)).collect())
    }

    /// What is done with what they said. Who could read it is looked at again: they were told of those of before.
    fn settled(&self, id: &str, from: &Source, said: Said, told: &Readers) -> Word {
        let Said { word, lasting } = said;
        if word == Word::AsIs && !(self.readers)().is_some_and(|now| now.within(told)) {
            return Word::Covered;
        }
        if !lasting {
            return word;
        }
        if !from.stays {
            let key = [id, &from.place].map(str::to_owned);
            self.passing.inside().of_places.insert(key, word);
            return word;
        }
        let one = Kept {
            word,
            title: from.title.clone(),
            mark: from.mark.clone(),
            readers: told.clone(),
        };
        let _asked = crate::UNFINISHED.after();
        // Not kept, it is asked again the next time.
        let _ = kept::keep(self.private, id, &from.place, one);
        word
    }

    fn of_place(&self, id: &str, from: &Source, now: &Readers) -> Option<Word> {
        if !from.stays {
            let key = [id, &from.place].map(str::to_owned);
            return self.passing.inside().of_places.get(&key).copied();
        }
        kept::said(self.private, id, &from.place, &from.mark, now)
    }
}

fn tell(app: &tauri::AppHandle) {
    let _ = ToWindow::PluginPassing.to(app, ASKED_IN);
    let waits = app.state::<Passing>().now().is_some();
    if let Some(window) = app.get_webview_window(ASKED_IN).filter(|_| waits) {
        crate::viewing::fronted(&window);
    }
}

#[tauri::command(async)]
pub fn plugin_passing(
    window: tauri::WebviewWindow,
    passing: tauri::State<'_, Passing>,
) -> Answer<Option<Shown>> {
    only(&window, ASKED_IN)?;
    Ok(passing.now())
}

#[tauri::command(async)]
pub fn plugin_passing_answer(
    window: tauri::WebviewWindow,
    passing: tauri::State<'_, Passing>,
    ticket: String,
    word: Word,
    lasting: bool,
) -> Answer<()> {
    only(&window, ASKED_IN)?;
    let counted = passing.answer(&ticket, word, lasting);
    counted.then_some(()).ok_or_else(|| Refusal::of("gone"))
}

#[derive(Debug, Serialize)]
pub struct KeptShown {
    place: String,
    title: String,
    word: Word,
}

/// What was said of each place a plugin reads, on this computer.
#[tauri::command(async)]
pub fn plugin_passing_kept(
    id: String,
    session: tauri::State<'_, Mutex<crate::Session>>,
) -> Answer<Vec<KeptShown>> {
    let private = crate::plugin_given_sites::private_of(&session, &id)?;
    let all = kept::all(&private, &id).map_err(|_| Refusal::of("unwritable"))?;
    let shown = all.into_iter().map(|(place, one)| KeptShown {
        place,
        title: one.title,
        word: one.word,
    });
    Ok(shown.collect())
}

/// Asked again from the next time on.
#[tauri::command(async)]
pub fn plugin_passing_forget(
    window: tauri::WebviewWindow,
    id: String,
    place: String,
    session: tauri::State<'_, Mutex<crate::Session>>,
) -> Answer<()> {
    crate::viewing::plugin_setup::main_or_its_own(&window, &id)?;
    let private = crate::plugin_given_sites::private_of(&session, &id)?;
    kept::let_go(&private, &id, &place).map_err(|_| Refusal::of("unwritable"))
}

#[cfg(test)]
#[path = "plugin_passing_test.rs"]
mod tests;
