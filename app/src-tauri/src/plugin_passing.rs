//! What is done with the passwords and keys Tisty finds in what a plugin reads. The person says it, in a window of
//! Tisty's that no plugin opens, changes or answers. Whatever nobody said is covered.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::Path;
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tauri::Manager;
use tisty_core::api::sharing::veiled::Found;
use tisty_plugin::bridge::holds;
use tisty_plugin::calls::Refused;
use tisty_plugin::calls::secrets::PASS;
use tisty_plugin::record::Installed;

use crate::plugins::kept::approved::Approved;
use crate::plugins::kept::from_window::only;
use crate::plugins::kept::who::Who;
use crate::to_window::ToWindow;
use crate::{Answer, Refusal};

#[path = "plugins/kept/passing_kept.rs"]
pub mod kept;
#[path = "plugin_passing_readers.rs"]
mod readers;

use kept::Kept;
pub use readers::{Outlets, Readers};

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

/// Where what holds them goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Toward {
    /// To the plugin, which reads it.
    Read,
    /// To a document of Tisty's, which others read.
    In,
    /// The same, of a file that has marks already: one more would be taken for another of them.
    Marked,
    /// The same, of one with a password that a mark would leave in sight.
    Showing,
    /// To a file of the person's. Covered, its mark would be written there in place of the password.
    Out,
    /// To the plugin, which reads it and makes a file of the person's with it.
    Shaped,
}

impl Toward {
    const EVERY: [Self; 6] = [
        Self::Read,
        Self::In,
        Self::Marked,
        Self::Showing,
        Self::Out,
        Self::Shaped,
    ];

    /// Whether a document of Tisty's has it in the end.
    pub const fn into_tisty(self) -> bool {
        matches!(self, Self::In | Self::Marked | Self::Showing)
    }

    /// What can be done with them, and first what is done when nobody says.
    const fn offers(self, passes: bool) -> &'static [Word] {
        match (self, passes) {
            (Self::Out, _) | (Self::Marked | Self::Showing | Self::Shaped, true) => {
                &[Word::LeftOut, Word::AsIs]
            }
            (Self::Marked | Self::Showing | Self::Shaped, false) => &[Word::LeftOut],
            (Self::In, false) => &[Word::Covered, Word::LeftOut],
            (Self::Read | Self::In, _) => &[Word::Covered, Word::LeftOut, Word::AsIs],
        }
    }
}

/// One thing with something in it that reads as a password.
#[derive(Debug, Clone)]
pub struct Holding {
    /// That very thing as it stands: once it changes, it is another one.
    pub about: String,
    /// What the person knows it by.
    pub title: String,
    pub found: Vec<Found>,
    /// Those very ones, by `veiled::prints`. What is said in a review holds for them alone, so without any it is not kept.
    pub keys: BTreeSet<String>,
}

/// Where it comes from, and what else will.
#[derive(Debug, Clone)]
pub struct Source {
    pub toward: Toward,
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
    toward: Toward,
    words: &'static [Word],
    from: SourceKind,
    from_title: String,
    readers: Readers,
    /// Whether «as it is» may hold for what comes next too: never when somebody could send it away.
    lasts: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Said {
    /// None when they closed it and said nothing.
    word: Option<Word>,
    /// The same for what comes next from there.
    lasting: bool,
}

struct Question {
    shown: Shown,
    said: Option<Said>,
}

struct OfThing {
    word: Word,
    readers: Readers,
    at: At,
}

/// A place of a plugin, in one sense.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct At {
    plugin: String,
    place: String,
    toward: Toward,
}

impl At {
    fn of(plugin: &str, from: &Source) -> Self {
        Self {
            plugin: plugin.to_owned(),
            place: from.place.clone(),
            toward: from.toward,
        }
    }
}

/// A place of a plugin, as it was given when the person was asked.
struct Given {
    at: At,
    ended: usize,
}

#[derive(Default)]
struct Inside {
    /// One reads at a time: whoever comes after may find it already said.
    taken: bool,
    question: Option<Question>,
    noes: BTreeMap<String, usize>,
    /// What was said of each thing, for the page that asked and no other.
    of_things: HashMap<[String; 3], OfThing>,
    /// What was said of what comes next from what is kept nowhere.
    of_places: HashMap<At, Word>,
    /// How many times what was said of a place ended.
    ended: HashMap<At, usize>,
    /// What ended and is still written on disk: it counts for nothing there.
    unwritten: HashSet<At>,
}

impl Inside {
    fn ended(&self, at: &At) -> usize {
        self.ended.get(at).copied().unwrap_or(0)
    }

    fn cleared(&mut self, private: &Path, at: &At) -> std::io::Result<()> {
        let gone = kept::let_go(private, &at.plugin, &at.place, Some(at.toward));
        match gone {
            Ok(()) => self.unwritten.remove(at),
            Err(_) => self.unwritten.insert(at.clone()),
        };
        gone
    }

    /// Whether what is on disk of that place counts, once what ended is gone from there.
    fn counts(&mut self, private: &Path, at: &At) -> bool {
        !self.unwritten.contains(at) || self.cleared(private, at).is_ok()
    }

    fn stands(&self, given: &Given) -> bool {
        self.ended(&given.at) == given.ended
    }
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
        let said = inside.of_things.get(&key)?;
        if said.word != Word::AsIs || now.within(&said.readers) {
            return Some(said.word);
        }
        inside.of_things.remove(&key);
        None
    }

    /// What the person said of a place ends, wherever it is held, in one sense or in every one.
    pub fn let_go(
        &self,
        private: &Path,
        (plugin, place): (&str, &str),
        toward: Option<Toward>,
    ) -> std::io::Result<()> {
        let mut inside = self.inside();
        let senses = Toward::EVERY.into_iter();
        let mut told = Ok(());
        for toward in senses.filter(|one| toward.is_none_or(|toward| toward == *one)) {
            let at = At {
                plugin: plugin.to_owned(),
                place: place.to_owned(),
                toward,
            };
            inside.of_places.remove(&at);
            inside.of_things.retain(|_, one| one.at != at);
            *inside.ended.entry(at.clone()).or_default() += 1;
            told = told.and(inside.cleared(private, &at));
        }
        told
    }

    fn given(&self, plugin: &str, from: &Source) -> Given {
        let at = At::of(plugin, from);
        let ended = self.inside().ended(&at);
        Given { at, ended }
    }

    fn on_disk(
        &self,
        private: &Path,
        plugin: &str,
        (one, from): (Option<&Holding>, &Source),
        by: (&Readers, &[Word]),
    ) -> Option<Word> {
        let counts = self.inside().counts(private, &At::of(plugin, from));
        counts
            .then(|| kept::said(private, plugin, from, one, by))
            .flatten()
    }

    fn left_out(
        &self,
        private: &Path,
        plugin: &str,
        (one, from): (&Holding, &Source),
        now: &Readers,
    ) -> bool {
        let of_it = |([by, _, about], said): (&[String; 3], &OfThing)| {
            by == plugin && *about == one.about && said.word == Word::LeftOut
        };
        let inside = self.inside();
        if inside.of_things.iter().any(of_it) {
            return true;
        }
        let place = inside.of_places.get(&At::of(plugin, from)).copied();
        drop(inside);
        let kept = || {
            let by = (now, from.toward.offers(true));
            self.on_disk(private, plugin, (Some(one), from), by)
        };
        place.or_else(kept) == Some(Word::LeftOut)
    }

    fn keep(
        &self,
        (page, given): (Page<'_>, &Given),
        all: &[&Holding],
        (word, readers): (Word, &Readers),
    ) {
        let mut inside = self.inside();
        if !inside.stands(given) {
            return;
        }
        if inside.of_things.len() + all.len() > MOST_SAID {
            inside.of_things.clear();
        }
        inside.of_things.extend(all.iter().map(|one| {
            let key = [page.plugin, page.page, &one.about].map(str::to_owned);
            let said = OfThing {
                word,
                readers: readers.clone(),
                at: given.at.clone(),
            };
            (key, said)
        }));
    }

    fn enough(&self, plugin: &str) -> bool {
        let noes = self.inside().noes.get(plugin).copied();
        noes.unwrap_or(0) >= NOES_IN_A_ROW
    }

    /// Up until the person answers, or whoever asked gives it up: then nothing is left on screen.
    fn asked(&self, shown: Shown, heard: Heard<'_>) -> Option<Said> {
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
        self.inside().question = None;
        (heard.tell)();
        said.filter(|_| !stopped)
    }

    /// One given up counts as a no: asking and taking it back over and over would never tire the plugin.
    fn counted(&self, plugin: &str, said: Option<Said>) {
        let mut inside = self.inside();
        match said {
            Some(said) if said.lasting || said.word == Some(Word::AsIs) => {
                inside.noes.remove(plugin);
            }
            _ => *inside.noes.entry(plugin.to_owned()).or_default() += 1,
        }
    }

    fn now(&self) -> Option<Shown> {
        let inside = self.inside();
        let open = inside.question.as_ref().filter(|one| one.said.is_none());
        open.map(|one| one.shown.clone())
    }

    fn answer(&self, ticket: &str, word: Option<Word>, lasting: bool) -> bool {
        let mut inside = self.inside();
        let open = inside.question.as_mut();
        let Some(open) = open.filter(|one| one.shown.ticket == ticket && one.said.is_none()) else {
            return false;
        };
        if word.is_some_and(|word| !open.shown.words.contains(&word)) {
            return false;
        }
        let lasting = lasting && word.is_some_and(|word| word != Word::AsIs || open.shown.lasts);
        open.said = Some(Said { word, lasting });
        drop(inside);
        self.moved.notify_all();
        true
    }
}

fn shown(
    who: Who,
    all: &[&Holding],
    from: &Source,
    (readers, words): (&Readers, &'static [Word]),
) -> Shown {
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
        toward: from.toward,
        words,
        from: from.kind,
        from_title: from.title.clone(),
        lasts: from.stays && !readers.may_send(),
        readers: readers.clone(),
    }
}

/// A call that reads something for a plugin, and who would be asked of it.
pub struct Reading<'a> {
    pub app: &'a tauri::AppHandle,
    pub who: Who,
    pub print: &'a str,
    /// Whether it may ask to have one as it is.
    pub passes: bool,
    pub page: Option<&'a str>,
    pub stopped: &'a dyn Fn() -> bool,
    pub asking: &'a dyn Fn(bool),
}

impl Reading<'_> {
    fn standing(&self) -> Option<Installed> {
        let now = self.app.state::<Approved>().record(&self.who.id);
        now.filter(|now| now.print == self.print)
    }
}

/// What to do with each of those, asking the person for the ones they said nothing of. With no permission, and in what
/// a page only watches, nobody is asked: it is covered.
pub fn said_of(asked: Reading<'_>, all: &[Holding], from: &Source) -> Result<Vec<Word>, Refused> {
    let covered = || vec![Word::Covered; all.len()];
    if all.is_empty() || !asked.passes {
        return Ok(covered());
    }
    let passing = asked.app.state::<Passing>();
    let private = {
        let session = asked.app.state::<Mutex<crate::Session>>();
        crate::held(&session).paths.private()
    };
    let readers = || {
        let record = asked.standing().filter(|now| holds(now, PASS));
        record.and_then(|record| Readers::now(asked.app, &record, from.toward))
    };
    let door = Asking {
        passing: &passing,
        private: &private,
        readers: &readers,
        offered: &|| from.toward.offers(true),
        heard: Heard {
            tell: &|| tell(asked.app),
            stopped: asked.stopped,
            asking: asked.asking,
        },
    };
    door.said_of(asked.who.clone(), asked.page, all, from)
}

/// Whether the person said to leave it out of what the plugin reads, on any of its pages. Nobody is asked.
pub fn left_out(asked: &Reading<'_>, one: &Holding, from: &Source) -> bool {
    if !asked.passes {
        return false;
    }
    let Some(record) = asked.standing() else {
        return true;
    };
    let session = asked.app.state::<Mutex<crate::Session>>();
    let private = crate::held(&session).paths.private();
    let now = Readers::now(asked.app, &record, from.toward);
    let passing = asked.app.state::<Passing>();
    now.is_some_and(|now| passing.left_out(&private, &record.id, (one, from), &now))
}

fn standing(app: &tauri::AppHandle, record: &Installed) -> Option<Installed> {
    let now = app.state::<Approved>().record(&record.id);
    now.filter(|now| now.print == record.print)
}

/// What the person said already of those keys in that file, or of all that comes from there.
pub fn kept_of(
    app: &tauri::AppHandle,
    record: &Installed,
    from: &Source,
    one: &Holding,
) -> Option<Word> {
    let session = app.state::<Mutex<crate::Session>>();
    let private = crate::held(&session).paths.private();
    let now = Readers::now(app, record, from.toward)?;
    let offered = from.toward.offers(holds(record, PASS));
    let passing = app.state::<Passing>();
    passing.on_disk(&private, &record.id, (Some(one), from), (&now, offered))
}

/// The same of what a mirror brings into a document or its plugin turns into a file, for a round, which asks nobody, or of
/// all that comes from there when it is of none. `now` are those that read it there.
pub fn said_in_a_round(
    private: &Path,
    plugin: &Outlets,
    (from, one): (&Source, Option<&Holding>),
    now: &Readers,
) -> Option<Word> {
    let offered = from.toward.offers(plugin.passes);
    kept::said(private, &plugin.id, from, one, (now, offered))
}

/// The same of what goes to a folder of the person's. Anything of theirs reads there, so nobody new ever does.
pub fn said_going_out(private: &Path, id: &str, from: &Source, one: &Holding) -> Option<Word> {
    let offered = Toward::Out.offers(false);
    kept::said(private, id, from, Some(one), (&Readers::default(), offered))
}

#[cfg(test)]
pub fn says_going_out(private: &Path, id: &str, from: &Source, one: Option<&Holding>, word: Word) {
    says(private, id, (from, one), word, &Readers::default());
}

#[cfg(test)]
pub fn says(
    private: &Path,
    id: &str,
    (from, one): (&Source, Option<&Holding>),
    word: Word,
    told: &Readers,
) {
    kept::keep(private, id, vec![Kept::of(from, one, word, told)]).unwrap();
}

/// Asked from a window of Tisty's where the person decides, with no call of the plugin. What they say is kept of each of
/// those, for the rounds that come after Tisty opens again. Past the ones listed, the rest is left out until the next
/// review lists it, unless they said it of the whole place.
pub fn asked_in_a_review(
    app: &tauri::AppHandle,
    record: &Installed,
    all: &[Holding],
    from: &Source,
    stopped: &dyn Fn() -> bool,
) -> Result<Vec<Word>, Refused> {
    let passing = app.state::<Passing>();
    let session = app.state::<Mutex<crate::Session>>();
    let private = crate::held(&session).paths.private();
    let door = Asking {
        passing: &passing,
        private: &private,
        readers: &|| standing(app, record).and_then(|now| Readers::now(app, &now, from.toward)),
        offered: &|| {
            let passes = standing(app, record).is_some_and(|now| holds(&now, PASS));
            from.toward.offers(passes)
        },
        heard: Heard {
            tell: &|| tell(app),
            stopped,
            asking: &|_| (),
        },
    };
    door.reviewed(crate::plugins::kept::who::who(record), all, from)
}

struct Asking<'a> {
    passing: &'a Passing,
    private: &'a Path,
    /// Who could read it now, or nobody when the plugin may no longer have any.
    readers: &'a dyn Fn() -> Option<Readers>,
    offered: &'a dyn Fn() -> &'static [Word],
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
        let given = self.passing.given(&id, from);
        let known = |readers: &Readers| -> Vec<Option<Word>> {
            let of = |one: &Holding| self.passing.of_thing(page, &one.about, readers);
            all.iter().map(of).collect()
        };
        if let Some(said) = known(&readers).into_iter().collect() {
            return Ok(said);
        }
        let _waits = OnThePerson::now(self.heard.asking);
        let _turn = self.turn_for(&given)?;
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
            let question = shown(who, &unsaid, from, (&readers, (self.offered)()));
            let said = self.passing.asked(question, self.heard);
            self.passing.counted(&id, said);
            let Some(said) = said else {
                // Given up with nobody answering, it is as closed: asked again in a loop, it would only pester them.
                self.passing
                    .keep((page, &given), &unsaid, (Word::Covered, &readers));
                return Err(Refused::Cancelled);
            };
            word = self.settled(&given, from, said, &readers);
            self.passing.keep((page, &given), &unsaid, (word, &readers));
        }
        Ok(known.into_iter().map(|one| one.unwrap_or(word)).collect())
    }

    /// Nobody is asked about what was read of a folder that ended while it waited: it is to be read again.
    fn turn_for(&self, given: &Given) -> Result<Turn<'_>, Refused> {
        let turn = self.passing.turn(self.heard.stopped)?;
        let stands = self.passing.inside().stands(given);
        match stands {
            true => Ok(turn),
            false => Err(Refused::Changed),
        }
    }

    /// The person is at it already, so it never tires the plugin. Closed, nothing moves and nothing is kept.
    fn reviewed(&self, who: Who, all: &[Holding], from: &Source) -> Result<Vec<Word>, Refused> {
        let id = who.id.clone();
        let given = self.passing.given(&id, from);
        let _turn = self.turn_for(&given)?;
        let readers = (self.readers)().ok_or(Refused::Missing)?;
        let things: Vec<&Holding> = all.iter().collect();
        let question = shown(who, &things, from, (&readers, (self.offered)()));
        let said = self.passing.asked(question, self.heard);
        let said = said.ok_or(Refused::Cancelled)?;
        let stands = |word: Word| {
            let now = (self.readers)();
            now.is_some_and(|now| word != Word::AsIs || now.within(&readers))
                && (self.offered)().contains(&word)
        };
        let Some(word) = said.word.filter(|word| stands(*word)) else {
            return Ok(vec![Word::LeftOut; all.len()]);
        };
        let listed = &all[..all.len().min(THINGS_SHOWN)];
        let each = listed.iter().filter(|one| !one.keys.is_empty()).map(Some);
        let new = each.chain(said.lasting.then_some(None));
        let new = new.map(|one| Kept::of(from, one, word, &readers));
        let _asked = crate::UNFINISHED.after();
        let mut inside = self.passing.inside();
        if !inside.stands(&given) {
            return Ok(vec![Word::LeftOut; all.len()]);
        }
        if !inside.counts(self.private, &given.at) {
            return Err(Refused::Failed);
        }
        kept::keep(self.private, &id, new.collect()).map_err(|_| Refused::Failed)?;
        drop(inside);
        let rest = match said.lasting {
            true => word,
            false => Word::LeftOut,
        };
        let mut words = vec![word; listed.len()];
        words.resize(all.len(), rest);
        Ok(words)
    }

    /// What is done with what they said. Who could read it is looked at again: they were told of those of before.
    fn settled(&self, given: &Given, from: &Source, said: Said, told: &Readers) -> Word {
        let word = said.word.unwrap_or(Word::Covered);
        if word == Word::AsIs && !(self.readers)().is_some_and(|now| now.within(told)) {
            return Word::Covered;
        }
        let _asked = crate::UNFINISHED.after();
        // Held until it is kept, so that it cannot end in between.
        let mut inside = self.passing.inside();
        if !inside.stands(given) {
            return match word {
                Word::AsIs => Word::Covered,
                word => word,
            };
        }
        if !said.lasting {
            return word;
        }
        if !from.stays {
            inside.of_places.insert(given.at.clone(), word);
            return word;
        }
        let one = Kept::of(from, None, word, told);
        // Not kept, it is asked again the next time.
        if inside.counts(self.private, &given.at) {
            let _ = kept::keep(self.private, &given.at.plugin, vec![one]);
        }
        word
    }

    fn of_place(&self, id: &str, from: &Source, now: &Readers) -> Option<Word> {
        if !from.stays {
            let at = At::of(id, from);
            return self.passing.inside().of_places.get(&at).copied();
        }
        let by = (now, (self.offered)());
        self.passing.on_disk(self.private, id, (None, from), by)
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
    word: Option<Word>,
    lasting: bool,
) -> Answer<()> {
    only(&window, ASKED_IN)?;
    let counted = passing.answer(&ticket, word, lasting);
    counted.then_some(()).ok_or_else(|| Refusal::of("gone"))
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct KeptShown {
    toward: Toward,
    place: String,
    title: String,
    /// Of whatever comes from there, when they said so.
    word: Option<Word>,
    /// How many files of it they said something of apart.
    files: usize,
}

fn by_place(all: Vec<Kept>) -> Vec<KeptShown> {
    let mut shown: BTreeMap<(Toward, String), KeptShown> = BTreeMap::new();
    for one in all {
        let row = shown
            .entry((one.toward, one.place.clone()))
            .or_insert_with(|| KeptShown {
                toward: one.toward,
                place: one.place,
                title: String::new(),
                word: None,
                files: 0,
            });
        row.title = one.title;
        match one.about {
            Some(_) => row.files += 1,
            None => row.word = Some(one.word),
        }
    }
    shown.into_values().collect()
}

/// What was said of each place, on this computer.
#[tauri::command(async)]
pub fn plugin_passing_kept(
    id: String,
    session: tauri::State<'_, Mutex<crate::Session>>,
) -> Answer<Vec<KeptShown>> {
    let private = crate::plugins::kept::given_sites::private_of(&session, &id)?;
    let all = kept::all(&private, &id).map_err(|_| Refusal::of("unwritable"))?;
    Ok(by_place(all))
}

/// Asked again from the next time on.
#[tauri::command(async)]
pub fn plugin_passing_forget(
    window: tauri::WebviewWindow,
    passing: tauri::State<'_, Passing>,
    id: String,
    toward: Toward,
    place: String,
    session: tauri::State<'_, Mutex<crate::Session>>,
) -> Answer<()> {
    use crate::plugins::kept::mirrors::waking::{Wake, noted, wake};
    crate::plugins::running::setup::main_or_its_own(&window, &id)?;
    let private = crate::plugins::kept::given_sites::private_of(&session, &id)?;
    passing
        .let_go(&private, (&id, &place), Some(toward))
        .map_err(|_| Refusal::of("unwritable"))?;
    // What was to stay in for it waits to be asked again.
    noted(window.app_handle());
    wake(window.app_handle(), Wake::Look);
    Ok(())
}

#[cfg(test)]
#[path = "plugin_passing_test.rs"]
mod tests;
