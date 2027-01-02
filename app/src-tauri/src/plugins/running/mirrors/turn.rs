//! One round of every mirror of every plugin on this computer, from what stands now.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{File, TryLockError};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use jiff::Timestamp;
use tisty_core::State;
use tisty_core::api::documents::docs;
use tisty_core::api::sharing::veiled::{Seal, VeilKey};
use tisty_core::api::syncing::linked::path_key;
use tisty_core::api::syncing::mirror::{
    self, Act, Asking, Book, Desk, Due, FILED, Held, Laid, Lands, Line, Of, Shaped, Side, Spot,
    Stood, Thing, Unformed, Union, Unread, Ways, Why, signed, unformed, unsigned,
};
use tisty_core::event::Whose;
use tisty_core::model::{DocId, Kept};
use tisty_plugin::calls::mirror::ShapeInto;
use tisty_plugin::record::Installed;

use super::bringing::{May, born, brought};
use super::telling::{Alone, Did};
use crate::plugins::door::mirrors::{StandsNow, as_it_stands};
use crate::plugins::kept::mirrors::Mirrored;
use crate::plugins::kept::mirrors::asked::needs;
use crate::plugins::kept::mirrors::here::{Ground as Judge, named};
use crate::plugins::kept::mirrors::taking::ties;
use crate::plugins::kept::placed::standing::Here as Computer;
use crate::plugins::kept::stored as store;
use crate::plugins::kept::synced::whose;
use crate::plugins::running::mirrors::forming::{Ask, Forms, Wanted};
use crate::plugins::running::mirrors::shape::Unshaped;
use crate::session::{Aside, Reads};
use crate::viewing::Stirred;
use crate::{Session, held};

const TURN: &str = "round.lock";
pub const BOOK: &str = "book.json";
/// What is done with this computer as it is right then.
pub type Look<'l> = &'l mut dyn FnMut(&Computer<'_>);

/// What a round asks of the app, each time anew: any of it may have changed since the last look.
pub struct Ground<'a> {
    pub session: &'a Mutex<Session>,
    pub machine: &'a str,
    /// Shows what there is outside Tisty on this computer, looked at anew each time.
    pub on: &'a dyn Fn(Look<'_>),
    /// Puts in order what has to be before anything moves, such as the notes of an earlier Tisty, and gives back the
    /// mirrors it could not, or what signs the files of one of their places. Those stand still, and no other for them.
    pub before: &'a dyn Fn(&Aside, &Path) -> BTreeSet<String>,
    /// The plugin as the person has it now, or nothing when it is off, paused, withdrawn or gone.
    pub standing: &'a dyn Fn(&Whose) -> Option<Installed>,
    /// Told of each document that took words from outside, for whoever has it open.
    pub wrote: &'a dyn Fn(Stirred),
    /// What the plugins turned already, kept from one round to the next.
    pub forms: &'a RefCell<Forms>,
    /// Asks the page of a plugin for the shape of a piece.
    pub ask: Ask<'a>,
}

impl Ground<'_> {
    /// `None` when nobody can tell where the person's folders are.
    fn looks<T>(&self, how: impl Fn(&Computer<'_>) -> T) -> Option<T> {
        let mut seen = None;
        (self.on)(&mut |on| seen = Some(how(on)));
        seen
    }
}

/// Why nothing at all moves on this computer, until it is mended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stuck {
    /// What the person paused or said no to cannot be read, so it is not guessed.
    Unread,
    /// A later Tisty wrote it.
    Newer,
}

#[derive(Debug)]
pub enum Ran {
    /// Nobody keeps anything the same with anything.
    Nothing,
    /// Another Tisty is at it, so this one is still due.
    Busy,
    Stuck(Stuck),
    Done(Told),
}

#[derive(Debug, Default)]
pub struct Told {
    /// The book is not as it was, so whoever shows it reads it again.
    pub noted: bool,
    /// Its plugin turned something meanwhile, so another round has more to do right away.
    pub again: bool,
    /// Whose mirrors could not be put in order, so they stand still.
    pub unready: BTreeSet<String>,
    pub stood: Vec<Stood>,
    pub held: Vec<Held>,
    /// What waits of each plugin and why, whether anything does or not.
    pub waits: Waits,
    /// Those whose mirrors did something.
    pub did: BTreeSet<String>,
    /// What each mirror did by itself whose person asked to be told of it.
    pub alone: Alone,
    /// The folders to listen to, and in each the files that count.
    pub files: BTreeMap<PathBuf, Vec<PathBuf>>,
    /// Those where whatever file there is counts, though it is new.
    pub open: BTreeMap<PathBuf, Vec<PathBuf>>,
    /// Whether some file became a document.
    pub born: bool,
    /// Whether some file is still being written, so another look is due soon.
    pub soon: bool,
}

pub type Waits = BTreeMap<String, BTreeSet<String>>;

struct Owner {
    whose: Whose,
    key: String,
    union: Union,
    print: String,
    /// Where what it brings goes.
    lands: Option<Lands>,
    /// The person wants to hear what it does by itself.
    tells: bool,
}

type Owners = BTreeMap<String, Owner>;

fn owners(state: &State, book: &Book) -> Owners {
    let set = state.mirrors().filter_map(|one| {
        let grant = book.granted(&one.name(), &one.print());
        let owner = Owner {
            lands: grant.and_then(|one| one.lands),
            tells: grant.is_some_and(|one| one.asking == Some(Asking::Tells)),
            whose: one.whose.clone(),
            key: one.key.to_owned(),
            print: one.print(),
            union: one.union.clone()?,
        };
        Some((one.name(), owner))
    });
    set.collect()
}

pub fn round(ground: &Ground<'_>) -> Ran {
    let seen = Aside::of(&held(ground.session));
    if seen.state().mirrors().next().is_none() {
        return Ran::Nothing;
    }
    let home = seen.paths().mirrors();
    let alone = match turn(&home) {
        Ok(turn) => turn,
        Err(TryLockError::WouldBlock) => return Ran::Busy,
        Err(TryLockError::Error(_)) => return Ran::Stuck(Stuck::Unread),
    };
    let before = Book::open(&home, ground.machine);
    // What was cut halfway goes back first. A file that cannot yet is for nobody to write.
    let halfway = mirror::mended(&home, ground.machine);
    if halfway.stuck.is_some() && halfway.waits.is_empty() {
        return Ran::Stuck(Stuck::Unread);
    }
    let unready = (ground.before)(&seen, &home);
    let mut book = match Book::open(&home, ground.machine) {
        Ok(book) => book,
        Err(Unread::Newer) => return Ran::Stuck(Stuck::Newer),
        Err(_) => return Ran::Stuck(Stuck::Unread),
    };
    // Said on the disk too: each file is asked about there right before it is written.
    let released = seen.state().released();
    if book.releases(released.clone()) {
        let said = Book::change(&home, ground.machine, |book| book.releases(released));
        if said.is_err() {
            return Ran::Stuck(Stuck::Unread);
        }
    }
    let owners = owners(seen.state(), &book);
    let whose: BTreeSet<&Whose> = owners.values().map(|one| &one.whose).collect();
    let records: Vec<Installed> = whose.into_iter().filter_map(ground.standing).collect();
    let laid = ground.looks(|on| {
        let judge = Judge::of(
            on,
            seen.paths(),
            (as_it_stands, &records),
            named(seen.state()),
        );
        let titles = titles(&owners, &judge);
        (judge.laid(seen.state(), seen.device(), &book), titles)
    });
    let Some((mut laid, titles)) = laid else {
        return Ran::Nothing;
    };
    // A file that one of those goes to is not for another to take while they stand still.
    let still = |one: &&Due| unready.contains(&one.mirror) || unready.contains(one.from());
    let still: Vec<&Due> = laid.due.iter().filter(still).collect();
    // A place that is away has no files, so nothing is told of it.
    let waits: BTreeSet<String> = still.iter().map(|one| one.mirror.clone()).collect();
    let kept: BTreeSet<String> = (still.iter())
        .map(|one| path_key(&one.thing().at))
        .collect();
    laid.stand_still(&kept, &book);
    let things: Vec<_> = laid.due.iter().map(Due::thing).collect();
    let waits_back: BTreeSet<String> = halfway.waits.iter().map(|at| path_key(at)).collect();
    let mut lacking = unformed(&book, &things);
    lacking.retain(|one| !waits_back.contains(&path_key(&one.thing.at)));
    let wanted = wanted(&seen, &records, &lacking);
    let forms = ground.forms.borrow();
    let known = forms.of(&wanted);
    // With what its plugin gave already, and one with nothing yet waits.
    let things: Vec<_> = (things.iter())
        .map(|one| Thing {
            shaped: one.shaped.map(|shaped| Shaped {
                formed: known.get(&(one.from, one.at.as_path())).copied(),
                ..shaped
            }),
            ..one.clone()
        })
        .collect();
    let roots = things
        .iter()
        .map(|one| (one.from.to_owned(), one.root.to_owned()))
        .collect();
    let mut began: BTreeMap<_, Began> = BTreeMap::new();
    for (one, due) in things.iter().zip(&laid.due) {
        let named = (one.from.to_owned(), one.doc.to_owned(), one.at.clone());
        let (ways, new) = (one.ways, due.is_new());
        // Several pieces of one file are one here.
        let mut lines = began.remove(&named).map_or_else(Vec::new, |one| one.lines);
        lines.extend_from_slice(due.lines());
        began.insert(named, Began { ways, new, lines });
    }
    let mut table = Table {
        ground,
        owners: &owners,
        roots,
        began,
        last: None,
        born: false,
    };
    let was = owners.values().any(|one| one.tells).then(|| book.clone());
    let stood = mirror::round(&home, &mut book, &things, &mut table);
    let born = table.born;
    filed(ground.session, &records, &book, &laid);
    let did = did(&owners, &laid.due, &stood);
    let told = was.map_or_else(Alone::new, |was| {
        by_itself(&owners, &titles, &was, (&laid.due, &stood))
    });
    let soon = laid.due.iter().zip(&stood).any(|(due, one)| {
        due.came() && one.act == Act::Wait(Why::Moving) && mirror::settling(due.at())
    });
    let files = heard(things.iter().map(|one| (one.root, &*one.at, one.plain)));
    drop(known);
    drop(forms);
    // Asking takes long, so nobody else waits for this round meanwhile.
    drop(alone);
    let table = RefCell::new(table);
    // The person may take any of them away while others are asked for.
    let ask: Ask<'_> = &|one, piece| {
        let still = table.borrow_mut().stands(one.from, one.id, &one.at);
        still.map_err(|_| Unshaped::Withdrawn)?;
        // What the person said was weighed with the permissions it had then.
        let now = unsigned(one.from).and_then(|(by, ..)| (ground.standing)(&by));
        if now.as_ref() != Some(one.record) {
            return Err(Unshaped::Withdrawn);
        }
        let known = lacking.iter().find(|known| {
            let thing = known.thing;
            (thing.from, thing.doc, &thing.at) == (one.from, one.id, &one.at)
        });
        if !known.is_some_and(Unformed::stands) {
            return Err(Unshaped::Withdrawn);
        }
        (ground.ask)(one, piece)
    };
    let settled: BTreeSet<_> = (laid.due.iter().zip(&stood))
        .filter(|(_, one)| !matches!(one.act, Act::Wait(_)))
        .map(|(due, one)| (due.from(), one.doc.as_str(), one.at.as_path()))
        .collect();
    let mut wanted = wanted;
    wanted.retain(|one| !settled.contains(&(one.from, one.id, one.at.as_path())));
    let again = ground.forms.borrow_mut().turn(&wanted, ask).again;
    Ran::Done(Told {
        again,
        noted: before.is_ok_and(|before| before != book),
        unready: (owners.iter())
            .filter(|(name, _)| unready.contains(*name) || waits.contains(*name))
            .map(|(_, one)| one.whose.plugin.clone())
            .collect(),
        waits: waiting(&owners, &laid, &stood),
        did,
        alone: told,
        stood,
        held: laid.held,
        files,
        open: laid.open,
        born,
        soon,
    })
}

/// Says to every computer whose files these are. What cannot be said now is said after another round.
fn filed(session: &Mutex<Session>, records: &[Installed], book: &Book, laid: &Laid) {
    for record in records {
        let now = Timestamp::now();
        let mut session = held(session);
        let by = &session.config.device_id;
        let ops = (session.state).filing(by, now, &whose(record), (book, laid));
        if let Ok(ops) = ops {
            let _ = store::keep(&mut session, record, FILED, now, ops);
        }
    }
}

/// What the pages of the plugins are to be asked for. One that cannot be named to its plugin waits.
fn wanted<'a>(
    seen: &'a Aside,
    records: &'a [Installed],
    lacking: &[Unformed<'a>],
) -> Vec<Wanted<'a>> {
    if lacking.is_empty() {
        return Vec::new();
    }
    let Ok(key) = VeilKey::here(&seen.paths().private()) else {
        return Vec::new();
    };
    let all = lacking.iter().filter_map(|one| {
        let thing = one.thing;
        let (by, mirror, place) = unsigned(thing.from)?;
        let record = records.iter().find(|one| whose(one) == by)?;
        let kept = (thing.doc.parse::<DocId>().ok()).and_then(|id| seen.state().docs.get(&id));
        let file = thing.at.strip_prefix(thing.root).ok()?;
        let file = file.to_str()?.replace('\\', "/");
        // Each plugin and each file have marks of their own, so none says what two of them share.
        let about = format!("{}\0mirror\0{}\0{file}", record.id, thing.from);
        Some(Wanted {
            from: thing.from,
            record,
            mirror,
            place,
            file,
            root: thing.root,
            at: thing.at.clone(),
            doc: match (one.from, kept) {
                (_, Some(kept)) => &kept.file,
                // A file that is no document yet.
                (Side::File, None) => "",
                (Side::Doc, None) => return None,
            },
            id: thing.doc,
            words: thing.words,
            there: one.there.clone(),
            into: match one.from {
                Side::Doc => ShapeInto::File,
                Side::File => ShapeInto::Markdown,
            },
            cut: thing.shaped?.cut,
            seal: match one.bare {
                true => Seal::open(),
                false => key.seal(about),
            },
        })
    });
    all.collect()
}

/// When the file was last written: one that waits is told again each time somebody writes in it.
fn written(at: &Path) -> Option<std::time::SystemTime> {
    std::fs::metadata(at).and_then(|one| one.modified()).ok()
}

fn waiting(owners: &Owners, laid: &Laid, stood: &[Stood]) -> Waits {
    let mut all: Waits = (owners.values())
        .map(|one| (one.whose.plugin.clone(), BTreeSet::new()))
        .collect();
    let files = laid.due.iter().zip(stood).filter_map(|(due, one)| {
        let waits = matches!(one.act, Act::Wait(_));
        waits.then(|| {
            (
                &due.mirror,
                format!("{}{one:?}{:?}", due.from(), written(&one.at)),
            )
        })
    });
    let held = laid
        .held
        .iter()
        .map(|one| (&one.mirror, format!("{one:?}")));
    for (mirror, said) in files.chain(held) {
        let owner = owners.get(mirror);
        if let Some(its) = owner.and_then(|one| all.get_mut(&one.whose.plugin)) {
            its.insert(said);
        }
    }
    all
}

fn did(owners: &Owners, due: &[Due], stood: &[Stood]) -> BTreeSet<String> {
    let quiet = |one: &Stood| matches!(one.act, Act::Rest | Act::Wait(_));
    // The files left behind come after, and nothing tells whose they were.
    if stood.iter().skip(due.len()).any(|one| !quiet(one)) {
        return (owners.values())
            .map(|one| one.whose.plugin.clone())
            .collect();
    }
    let busy = due.iter().zip(stood).filter(|(_, one)| !quiet(one));
    busy.filter_map(|(one, _)| owners.get(&one.mirror))
        .map(|one| one.whose.plugin.clone())
        .collect()
}

/// What the person calls the places of those that tell them what they do, by how each is signed.
fn titles(owners: &Owners, judge: &Judge<'_>) -> BTreeMap<String, String> {
    let telling = owners.iter().filter(|(_, one)| one.tells);
    let all = telling.flat_map(|(name, one)| {
        one.union.to.iter().filter_map(move |to| {
            let (title, _) = judge.called(&one.whose, &to.place)?;
            Some((signed(name, &to.place), title))
        })
    });
    all.collect()
}

/// `was` is the book before the round: what the person had just said yes to is nothing it did by itself, and only there
/// is it said whose a file left behind was.
fn by_itself(
    owners: &Owners,
    titles: &BTreeMap<String, String>,
    was: &Book,
    (due, stood): (&[Due], &[Stood]),
) -> Alone {
    let telling = owners.values().filter(|one| one.tells);
    let mut all: Alone = telling
        .map(|one| ((one.whose.plugin.clone(), one.key.clone()), Did::default()))
        .collect();
    let answered = |due: &Due| was.answered(due.thing().spot()).is_some();
    let agreed: BTreeSet<_> = (due.iter().filter(|due| answered(due)))
        .map(|due| (due.from(), due.thing().doc))
        .collect();
    for (nth, one) in stood.iter().enumerate() {
        let from = match due.get(nth) {
            Some(due) => (!answered(due)).then(|| due.from()),
            // The file it leaves behind goes with the yes to where it goes now.
            None => {
                let spot = Spot::of(&one.at, one.part.as_ref(), &one.doc);
                let from = was.row(spot).map(|row| row.from.as_str());
                from.filter(|from| !agreed.contains(&(*from, one.doc.as_str())))
            }
        };
        let Some((from, (by, key, place))) = from.and_then(|from| Some((from, unsigned(from)?)))
        else {
            continue;
        };
        if !(owners.get(&mirror::named(&by, key))).is_some_and(|one| one.tells) {
            continue;
        }
        let title = titles.get(from).map_or(place, String::as_str);
        if let Some(did) = Did::of(one, title) {
            let its = all.entry((by.plugin, key.to_owned())).or_default();
            its.more(did);
        }
    }
    all
}

/// The files to listen to, by their folder. Those in a distribution of Linux are left for the next look: listening goes
/// to the disk by itself, and that would start one the person shut down.
fn heard<'a>(
    files: impl Iterator<Item = (&'a Path, &'a Path, bool)>,
) -> BTreeMap<PathBuf, Vec<PathBuf>> {
    let mut all: BTreeMap<PathBuf, Vec<PathBuf>> = BTreeMap::new();
    for (root, at, _) in files.filter(|(_, _, in_linux)| !in_linux) {
        all.entry(root.to_owned()).or_default().push(at.to_owned());
    }
    all
}

// Never waited for: whoever has it does all there is to do, and this one looks again later.
pub(super) fn turn(home: &Path) -> Result<File, TryLockError> {
    std::fs::create_dir_all(home).map_err(TryLockError::Error)?;
    let one = File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(home.join(TURN))
        .map_err(TryLockError::Error)?;
    one.try_lock()?;
    Ok(one)
}

/// How a document was with its file when the round began.
#[derive(Clone)]
struct Began {
    /// Which ways it could go. One that lost any since waits for the next.
    ways: Ways,
    /// There was a file, and no document of it yet.
    new: bool,
    /// The scripts it names, with the line each had.
    lines: Vec<Line>,
}

struct Table<'a> {
    ground: &'a Ground<'a>,
    owners: &'a Owners,
    /// Where each place led when the round began.
    roots: BTreeMap<String, PathBuf>,
    began: BTreeMap<(String, String, PathBuf), Began>,
    /// The mirror and place last let go on, and the file: the words that come right after are through it.
    last: Option<(String, PathBuf)>,
    born: bool,
}

impl Table<'_> {
    /// One that is not among them was left behind, and it is only taken away.
    fn began(&self, from: &str, doc: &str, at: &Path) -> Began {
        let named = (from.to_owned(), doc.to_owned(), at.to_owned());
        let known = self.began.get(&named);
        known.cloned().unwrap_or(Began {
            ways: Ways {
                out: true,
                back: false,
            },
            new: false,
            lines: Vec::new(),
        })
    }

    fn owner(&self, from: &str) -> Option<&Owner> {
        let (by, key, _) = unsigned(from)?;
        self.owners.get(&mirror::named(&by, key))
    }

    fn only_comes(&self, from: &str) -> bool {
        self.owner(from).is_some_and(|one| one.union.only_comes())
    }

    /// Where the document of a file goes when there is none yet. Of a folder kept both ways it is that same folder, and
    /// only for a file that had no document when the round began: one the person took away meanwhile is not made again.
    fn lands(&self, from: &str, began: &Began) -> Option<Lands> {
        let owner = self.owner(from)?;
        let lands = owner.union.lands(owner.lands);
        lands.filter(|_| owner.union.only_comes() || began.new)
    }

    /// The plugin that keeps this file, once all that let it be laid still holds.
    fn record(&self, from: &str, at: &Path, began: &Began) -> Result<Installed, Why> {
        let ways = began.ways;
        let (by, key, place) = unsigned(from).ok_or(Why::Unread)?;
        let record = (self.ground.standing)(&by).ok_or(Why::Off)?;
        // Another Tisty may have written since, and what it cannot read now it goes by as it was.
        let _ = crate::session::caught_up(self.ground.session);
        let seen = Aside::of(&held(self.ground.session));
        let set = (seen.state().mirrors()).find(|one| *one.whose == by && one.key == key);
        let set = set.ok_or(Why::Unagreed)?;
        let owner = self.owners.get(&set.name()).ok_or(Why::Unread)?;
        if set.print() != owner.print {
            return Err(Why::Unagreed);
        }
        // Looked at anew for each file: a distribution may have been shut down since, and a folder be another one.
        let stands = self.ground.looks(|on| {
            let places = BTreeSet::from([(by.clone(), place.to_owned())]);
            let judge = Judge::of(
                on,
                seen.paths(),
                (as_it_stands, std::slice::from_ref(&record)),
                places,
            );
            judge.stands(seen.state(), from, at, ways)?;
            for (one, line) in &began.lines {
                if judge.line(&by, place, one)? != *line {
                    return Err(Why::Moving);
                }
            }
            match judge.root(&by, place).as_ref() == self.roots.get(from) {
                true => Ok(()),
                false => Err(Why::Moved),
            }
        });
        stands.unwrap_or(Err(Why::Failed))?;
        let folder = owner.union.of.folder;
        let sees = |one: &str| {
            folder.is_none_or(|id| StandsNow::of(&record).still_sees(seen.state(), id, one))
        };
        if !needs(ways).all(sees) {
            return Err(Why::Moving);
        }
        Ok(record)
    }
}

impl Desk for Table<'_> {
    fn stands(&mut self, from: &str, doc: &str, at: &Path) -> Result<(), Why> {
        self.last = None;
        let began = self.began(from, doc, at);
        let record = self.record(from, at, &began)?;
        let (state, private) = {
            let now = held(self.ground.session);
            (now.state.clone(), now.paths.private())
        };
        if let Some(key) = Of::key_in(doc, &whose(&record)) {
            return match StandsNow::of(&record)
                .store()
                .owned(&state, &private, key)?
            {
                Some(_) => {
                    self.last = None;
                    Ok(())
                }
                None => Err(Why::Moving),
            };
        }
        let kept = (doc.parse::<DocId>().ok()).and_then(|id| state.docs.get(&id));
        let still = |kept: &Kept| {
            let may = |one: &str| StandsNow::of(&record).reaches(&state, kept, one);
            !state.held_away(kept) && needs(began.ways).all(may)
        };
        let goes = match kept {
            Some(kept) if self.only_comes(from) => {
                !state.held_away(kept) && StandsNow::of(&record).goes_on_with(&state, kept)
            }
            Some(kept) => still(kept),
            None => (self.lands(from, &began))
                .is_some_and(|one| StandsNow::of(&record).brings_to(&state, one)),
        };
        if !goes {
            return Err(Why::Moving);
        }
        self.last = Some((from.to_owned(), at.to_owned()));
        Ok(())
    }

    fn named(&self, doc: &str) -> Option<String> {
        let id = doc.parse::<DocId>().ok()?;
        let now = held(self.ground.session);
        now.state.docs.get(&id).map(|kept| kept.file.clone())
    }

    fn bring(&mut self, doc: &str, was: &str, words: &str) -> Result<(), Why> {
        let (from, at) = self.last.take().ok_or(Why::Failed)?;
        let began = self.began(&from, doc, &at);
        let record = self.record(&from, &at, &began)?;
        let id = doc.parse::<DocId>().map_err(|_| Why::Failed)?;
        let will = docs::settled(words);
        let session = self.ground.session;
        if !held(session).state.docs.contains_key(&id) {
            let lands = self.lands(&from, &began).ok_or(Why::Moving)?;
            born(session, &record, (id, &from), lands, &will)?;
            self.born = true;
            return Ok(());
        }
        // One that only comes in is tied to nothing by its file, neither at first nor later.
        let only_comes = self.only_comes(&from);
        if only_comes && ties(was) != ties(&will) {
            return Err(Why::Barred);
        }
        let may: May<'_> = match only_comes {
            true => &|state, record, kept| StandsNow::of(record).goes_on_with(state, kept),
            false => &|state, record, kept| StandsNow::of(record).reaches(state, kept, "mirror.in"),
        };
        let stirred = brought(session, &record, id, (&from, may), was, &will)?;
        (self.ground.wrote)(stirred);
        Ok(())
    }
}

#[cfg(test)]
#[path = "turn_test.rs"]
pub(super) mod tests;
