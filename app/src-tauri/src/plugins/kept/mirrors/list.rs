//! What a plugin is told of its mirrors: each thing with its files, how they stand and why, in the person's words.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use serde_json::json;
use tisty_core::State;
use tisty_core::api::sharing::veiled::VeilKey;
use tisty_core::api::syncing::mirror::{
    self, Act, Against, Book, Foreseen, Laid, Of, Pause, Piece, Side, Spot, Union, Ways, Why,
    foresee,
};
use tisty_core::api::syncing::mirror::{Thing as Kept, named as mirror_of, unsigned};
use tisty_core::event::{DeviceId, Whose};
use tisty_core::model::{DocId, FolderId};
use tisty_plugin::calls::mirror::{
    MirrorCard, MirrorEnd, MirrorList, MirrorMay, MirrorPaused, MirrorState, MirrorWay, MirrorWhy,
    PartAgainst, PausedBy,
};
use tisty_plugin::calls::things::Thing;
use tisty_plugin::calls::{Fault, Listed, Refused};
use tisty_plugin::record::Installed;

use crate::plugins::kept::found::{doc_named, folders_up};
use crate::plugins::kept::mirrors::asked::part_of;
use crate::plugins::kept::mirrors::clashes;
use crate::plugins::kept::mirrors::foreseen;
use crate::plugins::kept::mirrors::here::{Ground, named};
use crate::plugins::kept::mirrors::keys;
use crate::plugins::kept::mirrors::whys::key_of;
use crate::plugins::kept::mirrors::{DOCS, Mirrored};
use crate::plugins::kept::placed::standing::on_this_computer;
use crate::{Session, held};

/// How many go in one page.
const A_PAGE: usize = 200;

/// What a call of the mirrors looks at, taken in one breath: nothing on the disk is read with the session held.
pub struct Looked {
    pub state: Arc<State>,
    pub paths: tisty_core::Paths,
    pub here: DeviceId,
    pub lang: &'static str,
    machine: Option<String>,
    community: bool,
}

impl Looked {
    pub fn of(session: &Mutex<Session>) -> Self {
        Self::now(&held(session))
    }

    pub fn now(now: &Session) -> Self {
        Self {
            state: Arc::clone(&now.state),
            paths: now.paths.clone(),
            here: now.config.device_id.clone(),
            lang: crate::native::lang(now.locale.as_deref()),
            machine: tisty_core::machine::here(),
            community: crate::plugins::kept::community::community_on(now),
        }
    }

    pub fn machine(&self) -> Option<&str> {
        self.machine.as_deref()
    }

    pub fn home(&self) -> PathBuf {
        self.paths.mirrors()
    }

    pub fn book(&self) -> Result<Book, Refused> {
        // By the machine and not by the name in the settings, which goes along when they are copied to another one.
        let machine = self.machine().ok_or(Refused::Failed)?;
        Book::open(&self.home(), machine).map_err(|_| Refused::Failed)
    }

    pub fn wanted(&self) -> Vec<Installed> {
        crate::plugins::kept::wanted::all_wanted(&self.paths.plugins(), self.community)
    }

    /// Every other plugin the person wants on, since two of them may name one file. That one goes by its pass.
    pub fn others(&self, id: &str) -> Vec<Installed> {
        let mut all = self.wanted();
        all.retain(|one| one.id != id);
        all
    }

    /// What the person calls a thing, or the name its plugin gave it.
    pub fn titled(&self, doc: &str) -> Option<String> {
        match doc.parse::<DocId>() {
            Ok(id) => self.state.docs.get(&id)?.title.clone(),
            Err(_) => Of::key_of(doc).map(str::to_owned),
        }
    }
}

pub fn list(
    session: &Mutex<Session>,
    plugin: &dyn Mirrored,
    asked: MirrorList,
) -> Result<Listed<MirrorCard>, Fault> {
    let looked = Looked::of(session);
    page(&looked.state, plugin, told(&looked, plugin)?, asked)
}

/// What waits in the mirrors of a plugin for the person to choose. It costs nothing where it keeps none.
pub fn torn(session: &Mutex<Session>, plugin: &dyn Mirrored) -> Result<Vec<Torn>, Fault> {
    let looked = Looked::of(session);
    let mine = plugin.whose();
    let mirrors = ["mirror.out", "mirror.in"]
        .iter()
        .any(|one| plugin.holds(one));
    let any = mirrors && looked.state.mirrors().any(|set| *set.whose == mine);
    // A computer nobody can tell from another keeps no book, so no file of a mirror is on it.
    match any && looked.machine().is_some() {
        true => as_told(&looked, known(&looked, plugin)?.1),
        false => Ok(Vec::new()),
    }
}

/// The same ones, each with its print made with the key of this computer.
pub(super) fn as_told(looked: &Looked, mut torn: Vec<Torn>) -> Result<Vec<Torn>, Fault> {
    if !torn.is_empty() {
        let key = VeilKey::here(&looked.paths.private()).map_err(|_| Refused::Failed)?;
        for one in &mut torn {
            one.print = key.print(&format!("{}\0clash", one.review), one.print.as_bytes());
        }
    }
    Ok(torn)
}

fn told(looked: &Looked, plugin: &dyn Mirrored) -> Result<Vec<MirrorCard>, Fault> {
    Ok(known(looked, plugin)?.0)
}

pub(super) fn known(
    looked: &Looked,
    plugin: &dyn Mirrored,
) -> Result<(Vec<MirrorCard>, Vec<Torn>), Fault> {
    // Its mirrors may have been set on another computer, where it talked with an agent.
    plugin
        .store()
        .heard(&looked.paths.private(), &looked.state)?;
    let others = looked.others(plugin.id());
    let cards = on_this_computer(|on| {
        let ground = Ground::asked_by(on, &looked.paths, (plugin, &others), named(&looked.state));
        cards_and_torn(looked, &ground, plugin, &looked.book()?)
    });
    Ok(cards.ok_or(Refused::Failed)??)
}

fn page(
    state: &State,
    plugin: &dyn Mirrored,
    mut cards: Vec<MirrorCard>,
    asked: MirrorList,
) -> Result<Listed<MirrorCard>, Fault> {
    if let Some(one) = &asked.mirror.0 {
        cards.retain(|card| card.mirror == one.as_str());
        if cards.is_empty() {
            return Err(Refused::Missing.into());
        }
    }
    if let Some(of) = &asked.of.0 {
        if let Thing::Folder { folder } = of
            && !sees(state, plugin, folder.0)
        {
            cards.clear();
        }
        cards.retain(|card| {
            card.of
                .as_ref()
                .is_some_and(|one| one == of || inside(state, one, of))
        });
    }
    let from = match &asked.after.0 {
        Some(after) => {
            let mut at = places_of(&cards).into_iter();
            let at = at.position(|one| one == after.as_str());
            at.ok_or_else(|| Fault::invalid("after"))? + 1
        }
        None => 0,
    };
    let to = from + A_PAGE;
    let next = (cards.len() > to).then(|| places_of(&cards[..to]).pop());
    let items: Vec<_> = cards.into_iter().skip(from).take(A_PAGE).collect();
    Ok(Listed {
        items,
        next: next.flatten(),
    })
}

/// Where each one is in the whole list. Those that say the same are told apart by their turn.
fn places_of(cards: &[MirrorCard]) -> Vec<String> {
    let mut turns = BTreeMap::new();
    let place = |card| {
        let print = print_of(card);
        let turn: &mut usize = turns.entry(print.clone()).or_default();
        *turn += 1;
        // It ends in a mark, or it would come back trimmed.
        format!("{print}/{turn}.")
    };
    cards.iter().map(place).collect()
}

fn print_of(card: &MirrorCard) -> String {
    // Several may have no document any more, and then each is told by its files.
    let files = || card.ends.iter().map(|one| json!(one.to)).collect();
    let of = card.of.as_ref().map_or_else(files, |of| json!(of));
    let of = of.to_string();
    let print = tisty_plugin::package::sha256(of.as_bytes());
    format!("{}/{}", card.mirror, &print[..16])
}

fn sees(state: &State, plugin: &dyn Mirrored, folder: FolderId) -> bool {
    let any = ["mirror.out", "mirror.in"];
    any.iter()
        .any(|one| plugin.holds(one) && plugin.still_sees(state, folder, one))
}

fn inside(state: &State, one: &Thing, of: &Thing) -> bool {
    let (Thing::Doc { doc, .. }, Thing::Folder { folder }) = (one, of) else {
        return false;
    };
    doc_named(state, doc.as_str())
        .is_some_and(|kept| folders_up(state, kept.folder).contains(&folder.0.to_string()))
}

/// One file of one thing, before it is said to anybody.
struct End {
    place: String,
    at: Option<PathBuf>,
    part: Option<Piece>,
    root: Option<PathBuf>,
    /// Whether the plugin may know what the file says.
    reads: bool,
    stands: Stands,
    /// The ways that stand still while the other goes.
    short: Ways,
    /// What else holds the piece.
    against: Option<Against>,
    /// What names it to the person, when it waits for them to choose or to say yes.
    clash: Option<Named>,
    /// Whether that names another file of the same place, which is told of in this one.
    of_another: bool,
    /// The way it goes with their yes.
    asks: Option<MirrorWay>,
    /// What else goes to the same file.
    rivals: Vec<String>,
}

impl End {
    /// What names it to the plugin: a file of something it may not know of is not told, unless it is new.
    fn review(&self, known: bool) -> Option<String> {
        let clash = self.clash.as_ref().filter(|one| one.new || known)?;
        Some(clash.review.clone())
    }
}

/// What waits for the person, by what names it to them.
struct Named {
    review: String,
    /// Its file has no document yet.
    new: bool,
    /// Names what both sides say, when the person is to choose one of them.
    torn: Option<String>,
    /// The print of what the file says then, when all of it is of the document.
    there: Option<String>,
}

/// A file that says something else than what is in Tisty, for the person to choose, as its plugin may be told of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Torn {
    pub review: String,
    pub mirror: String,
    pub place: String,
    /// The document, or none for what the plugin keeps itself.
    pub doc: Option<DocId>,
    pub of: Thing,
    pub title: Option<String>,
    /// When the last of the two changed, as far as this computer knows.
    pub at: jiff::Timestamp,
    pub print: String,
    /// Where the file is and the print of what it says, never to be told; none when only a piece of it clashes.
    pub file: Option<(PathBuf, String)>,
}

pub type Stands = (MirrorState, MirrorWhy);

/// The same, by the key of its words.
type Worded = (MirrorState, &'static str);

fn worded((state, why): Stands) -> Worded {
    (state, key_of(why))
}

#[cfg(test)]
pub fn cards(
    looked: &Looked,
    ground: &Ground<'_>,
    plugin: &dyn Mirrored,
    book: &Book,
) -> Result<Vec<MirrorCard>, Refused> {
    cards_and_torn(looked, ground, plugin, book).map(|(cards, _)| cards)
}

pub(super) fn cards_and_torn(
    looked: &Looked,
    ground: &Ground<'_>,
    plugin: &dyn Mirrored,
    book: &Book,
) -> Result<(Vec<MirrorCard>, Vec<Torn>), Refused> {
    let state = &looked.state;
    let laid = ground.laid(state, &looked.here, book);
    let things: Vec<Kept<'_>> = laid.due.iter().map(|one| one.thing()).collect();
    let seen = foresee(&looked.home(), book, &things);
    let mine = plugin.whose();
    // What a document says names its files, so how they stand would tell it to who may not read documents.
    let names = plugin.holds(DOCS);
    let rivals = match names {
        true => Rivals::of(&laid),
        false => Rivals::default(),
    };
    let mut all = gathered(&laid, &seen, book, &rivals, &mine, (ground, names));
    if !names {
        let own = own_alone(state, &mine);
        if !own.is_empty() {
            all.retain(|(key, _), _| !own.contains(key));
            all.extend(by_themselves(looked, ground, (book, &laid), &mine, &own));
        }
        for ends in all.values_mut() {
            // Only one is told of each place, so it is the one that asks for more.
            let order = |one: &End| Reverse(weight(one.stands.0));
            ends.sort_by(|a, b| (&a.place, &a.part, order(a)).cmp(&(&b.place, &b.part, order(b))));
            ends.dedup_by(|gone, stays| {
                let same = (&gone.place, &gone.part) == (&stays.place, &stays.part);
                if same && stays.clash.is_none() {
                    stays.clash = gone.clash.take();
                    stays.of_another = stays.clash.is_some();
                }
                same
            });
        }
    }
    if !names {
        // Which ways one file may go comes from its name too, so here it is by the place.
        for ((key, _), ends) in &mut all {
            let union = state
                .mirrors()
                .find(|one| *one.whose == mine && one.key == key.as_str());
            let Some(union) = union.and_then(|one| one.union) else {
                continue;
            };
            for end in ends {
                end.short = ground.short(&mine, &end.place, union.ways);
            }
        }
    }
    let teller = Teller {
        looked,
        book,
        plugin,
    };
    let (mut cards, mut torn) = (Vec::new(), Vec::new());
    for set in state.mirrors().filter(|set| *set.whose == mine) {
        let Some(union) = &set.union else {
            let told = worded(stands(Act::Wait(Why::Unread)));
            cards.push(teller.empty(set.key, MirrorWay::Both, told));
            continue;
        };
        let way = match (union.ways.out, union.ways.back) {
            (true, false) => MirrorWay::Out,
            (false, true) => MirrorWay::In,
            _ => MirrorWay::Both,
        };
        let whole = laid
            .held
            .iter()
            .find(|one| one.mirror == set.name() && one.place.is_none() && one.doc.is_none());
        let lacks = laid.held.iter().any(|one| {
            let whole = one.doc.is_none() && one.at.is_none();
            one.mirror == set.name() && whole && one.why == Why::Unagreed
        });
        let again = lacks.then(|| {
            let it = (set.key, &*set.print(), union);
            foreseen::unagreed(looked, ground, plugin, book, it)
        });
        let again: Vec<End> = (again.iter().flatten())
            .map(|place| lone(place, stands(Act::Wait(Why::Unagreed))))
            .collect();
        // The person says where its places are before they are asked for its yes.
        let empty = |told: Worded| {
            let asked = whole.is_none_or(|one| matches!(one.why, Why::Unagreed | Why::NotHere));
            let lacking = asked.then(|| unplaced(ground, &mine, (book, &set.name()), union));
            let lacking = lacking.unwrap_or_default();
            let ends = if lacking.is_empty() { &again } else { &lacking };
            let card = teller.card(set.key, None, (way, false, !again.is_empty()), ends);
            card.unwrap_or_else(|| teller.empty(set.key, way, told))
        };
        if !names && crate::plugins::kept::mirrors::allowed::chosen_by_words(union) {
            let told = whole.map_or(unknown(names), |one| stands(Act::Wait(one.why)));
            cards.push(empty(worded(told)));
            continue;
        }
        let of_it = all.range((set.key.to_owned(), None)..);
        let of_it: Vec<_> = of_it.take_while(|((key, _), _)| key == set.key).collect();
        let before = cards.len();
        for ((_, doc), ends) in of_it {
            let asks = doc.is_none() && !again.is_empty();
            let how = (way, union.only_comes(), asks);
            cards.extend(teller.card(set.key, doc.as_deref(), how, ends));
            torn.extend((doc.iter()).flat_map(|doc| teller.torn(set.key, doc, ends)));
        }
        if cards.len() == before {
            let nothing = (MirrorState::InStep, "nothing");
            let told = whole.map_or(nothing, |one| worded(stands(Act::Wait(one.why))));
            cards.push(empty(told));
        }
    }
    Ok((cards, torn))
}

/// The places of a mirror that the person has yet to choose on this computer, or to choose again, and those they said do
/// not go on it.
fn unplaced(
    ground: &Ground<'_>,
    mine: &Whose,
    (book, mirror): (&Book, &str),
    union: &Union,
) -> Vec<End> {
    let places: BTreeSet<&str> = union.to.iter().map(|one| one.place.as_str()).collect();
    let end = |place: &str| {
        let why = book.answered_here(mirror, place, ground.lacks(mine, place)?);
        let stands = stands(Act::Wait(why));
        (why == Why::NotHere || stands.0 == MirrorState::Unplaced).then(|| lone(place, stands))
    };
    let all = places.len();
    let lacking: Vec<End> = places.into_iter().filter_map(end).collect();
    // One left out says nothing of a mirror that has where to go.
    let waits = |one: &End| one.stands.0 == MirrorState::Unplaced;
    match lacking.len() == all || lacking.iter().any(waits) {
        true => lacking,
        false => Vec::new(),
    }
}

/// A place of a mirror that is told of with none of its files.
fn lone(place: &str, stands: Stands) -> End {
    End {
        place: place.to_owned(),
        at: None,
        part: None,
        root: None,
        reads: false,
        stands,
        short: Ways::default(),
        against: None,
        clash: None,
        of_another: false,
        asks: None,
        rivals: Vec::new(),
    }
}

/// The mirrors of a plugin that keep nothing but what is its own, which it may know with no permission to read documents.
fn own_alone(state: &State, mine: &Whose) -> BTreeSet<String> {
    let its = state.mirrors().filter(|set| set.whose == mine);
    its.filter(|set| {
        set.union
            .as_ref()
            .is_some_and(crate::plugins::kept::mirrors::allowed::only_own)
    })
    .map(|set| set.key.to_owned())
    .collect()
}

/// How those stand by what is in their files alone, as if no document went there: told of one in any way, also by a
/// state of its own, the plugin could guess at titles by naming its files after them.
fn by_themselves(
    looked: &Looked,
    ground: &Ground<'_>,
    (book, laid): (&Book, &Laid),
    mine: &Whose,
    own: &BTreeSet<String>,
) -> Gathered {
    let (book, laid) = alone(looked, ground, (book, laid), mine);
    let things: Vec<Kept<'_>> = laid.due.iter().map(|one| one.thing()).collect();
    let seen = foresee(&looked.home(), &book, &things);
    let rivals = Rivals::of(&laid);
    let mut all = gathered(&laid, &seen, &book, &rivals, mine, (ground, true));
    all.retain(|(key, _), _| own.contains(key));
    all
}

/// What the plugin keeps itself and the book of it, with nothing that others send to the same files.
pub(super) fn alone(
    looked: &Looked,
    ground: &Ground<'_>,
    (book, laid): (&Book, &Laid),
    mine: &Whose,
) -> (Book, Laid) {
    let book = without_others(book, laid, mine);
    let mut laid = ground.laid(&looked.state, &looked.here, &book);
    // Also those of its other mirrors: what it keeps itself may go to one file twice, and that it may know.
    laid.due.retain(|one| is_own(&one.id, mine));
    (laid.held).retain(|one| one.doc.as_ref().is_none_or(|of| is_own(of, mine)));
    (book, laid)
}

fn is_own(of: &Of, mine: &Whose) -> bool {
    Of::key_in(&of.to_string(), mine).is_some()
}

/// The book with no word of what others left in a file, nor of a choice for them over what the plugin keeps.
fn without_others(book: &Book, laid: &Laid, mine: &Whose) -> Book {
    let of_others = |doc: &str| Of::key_in(doc, mine).is_none();
    let mut bare = book.of_only(|doc| !of_others(doc));
    let due = laid.due.iter();
    let due = due.map(|one| (Some(one.at()), one.part(), Some(&one.id)));
    let held = laid.held.iter();
    let held = held.map(|one| (one.at.as_deref(), one.part.as_ref(), one.doc.as_ref()));
    for (at, part, of) in due.chain(held) {
        let Some((at, of)) = at.zip(of).filter(|(_, of)| is_own(of, mine)) else {
            continue;
        };
        let doc = of.to_string();
        let spot = || Spot::of(at, part, &doc);
        if book.chosen(spot(), []).is_some_and(of_others) {
            bare.choose(spot(), &doc, []);
        }
    }
    bare
}

type Gathered = BTreeMap<(String, Option<String>), Vec<End>>;

/// What goes to each file, whoever's the mirror is: which piece of it, or none for all of it, and which thing.
#[derive(Default)]
struct Rivals(BTreeMap<String, Vec<(Option<String>, String)>>);

impl Rivals {
    fn of(laid: &Laid) -> Self {
        let due = laid.due.iter();
        let due = due.map(|one| (one.at(), one.part(), one.id.to_string()));
        let held = laid.held.iter().filter(|one| one.why == Why::Two);
        let held = held.filter_map(|one| {
            let doc = one.doc.as_ref()?.to_string();
            Some((one.at.as_deref()?, one.part.as_ref(), doc))
        });
        let mut all = Self::default();
        for (at, part, doc) in due.chain(held) {
            let piece = part.map(|_| Spot::of(at, part, &doc).name());
            let there = all.0.entry(Spot::from(at).name()).or_default();
            there.push((piece, doc));
        }
        all
    }

    /// Those that want the same words of that file: the same piece, or all of it.
    fn at(&self, at: &Path, part: Option<&Piece>, doc: &str) -> BTreeSet<&str> {
        let piece = part.map(|_| Spot::of(at, part, doc).name());
        let there = self.0.get(&Spot::from(at).name());
        let there = there.into_iter().flatten();
        let same =
            |one: &&(Option<String>, String)| piece.is_none() || one.0.is_none() || one.0 == piece;
        there.filter(same).map(|(_, doc)| doc.as_str()).collect()
    }
}

fn gathered(
    laid: &Laid,
    seen: &[Foreseen],
    book: &Book,
    rivals: &Rivals,
    mine: &Whose,
    (ground, names): (&Ground<'_>, bool),
) -> Gathered {
    let may_read = |by: &Whose, place: &str, at: &Path| names && ground.reads(by, place, at);
    let by_person = |from: &str, doc: Option<&str>| {
        let (mirror, place) = from.rsplit_once('/').unwrap_or((from, ""));
        book.paused_by_person(&Pause {
            mirror: mirror.to_owned(),
            doc: doc.map(str::to_owned),
            place: Some(place.to_owned()),
        })
    };
    let mut all = Gathered::new();
    type What<'a> = (
        &'a str,
        Option<&'a str>,
        Option<&'a Path>,
        Option<&'a Piece>,
    );
    type Held = (Option<Against>, Option<Named>, Option<MirrorWay>);
    let mut put = |(from, doc, at, part): What<'_>, told: Stands, short: Ways, held: Held| {
        let Some((by, key, place)) = unsigned(from).filter(|(by, _, _)| by == mine) else {
            return;
        };
        let end = End {
            place: place.to_owned(),
            at: at.map(Path::to_owned),
            part: part.cloned(),
            root: ground.root(&by, place),
            reads: at.is_some_and(|at| may_read(&by, place, at)),
            stands: match told {
                (state, MirrorWhy::Paused) if !by_person(from, doc) => {
                    (state, MirrorWhy::PausedByIt)
                }
                told => told,
            },
            short,
            against: held.0,
            clash: held.1,
            of_another: false,
            asks: held.2,
            rivals: (at.into_iter())
                .flat_map(|at| rivals.at(at, part, doc.unwrap_or_default()))
                .filter(|other| Some(*other) != doc)
                .map(str::to_owned)
                .collect(),
        };
        let ends = all.entry((key.to_owned(), doc.map(str::to_owned)));
        ends.or_default().push(end);
    };
    let reads = |from: &str, at: &Path| {
        let whose = unsigned(from).filter(|(by, _, _)| by == mine);
        whose.is_some_and(|(by, _, place)| may_read(&by, place, at))
    };
    // Which document has a file may come from what was in it before, so here it is by the names and the person's word.
    let unseen = |paused: bool, (at, part): (Option<&Path>, Option<&Piece>), doc: &str| {
        let shared = at.is_some_and(|at| {
            let all = rivals.at(at, part, doc);
            all.len() > 1 && book.chosen(Spot::of(at, part, doc), all) != Some(doc)
        });
        match (shared, paused) {
            (true, _) => stands(Act::Wait(Why::Two)),
            (_, true) => stands(Act::Wait(Why::Paused)),
            _ => unknown(names),
        }
    };
    let (now, left) = seen.split_at(laid.due.len());
    for (due, seen) in laid.due.iter().zip(now) {
        let known = reads(due.from(), &seen.at);
        let told = match known {
            true => stands_there(seen),
            false => {
                let spot = (Some(seen.at.as_path()), seen.part.as_ref());
                unseen(due.thing().paused, spot, &seen.doc)
            }
        };
        let new = due.is_new();
        let torn = !new && clashes::waits(seen);
        let asks = mirror::waits(seen) || torn;
        let clash = (known && asks).then(|| Named {
            review: clashes::name(due.from(), seen),
            new,
            torn: torn.then(|| clashes::print_of(seen)),
            there: seen.there.clone().filter(|_| seen.part.is_none()),
        });
        let way = known.then(|| asked_way(ground, due.from(), seen)).flatten();
        let against = seen.against.filter(|_| known);
        let (doc, at) = (Some(seen.doc.as_str()), Some(seen.at.as_path()));
        let of = (due.from(), doc, at, seen.part.as_ref());
        put(of, told, due.short(), (against, clash, way));
    }
    let mut told = BTreeSet::new();
    let left = left.iter().filter_map(|one| book.row(one.spot()));
    for row in left.chain(laid.left(book)) {
        // That Tisty left it there tells what was in it before.
        if reads(&row.from, &row.at) && told.insert(row.spot().key()) {
            let behind = stands(Act::Wait(Why::Behind));
            let of = (
                row.from.as_str(),
                Some(row.doc.as_str()),
                Some(row.at.as_path()),
                row.part.as_ref().map(|part| &part.piece),
            );
            put(of, behind, Ways::default(), (None, None, None));
        }
    }
    // Only of a document whose file Tisty left is it known that it was put away.
    let read_somewhere = |mirror: &str, doc: Option<&str>| {
        let of_it = |from: &str| from.rsplit_once('/').is_some_and(|(of, _)| of == mirror);
        let mut left = book.rows().filter(|row| doc == Some(row.doc.as_str()));
        left.any(|row| of_it(&row.from) && reads(&row.from, &row.at))
    };
    for one in &laid.held {
        let doc = one.doc.as_ref().map(|doc| doc.to_string());
        if one.why == Why::Archived && !read_somewhere(&one.mirror, doc.as_deref()) {
            continue;
        }
        if let Some(place) = &one.place {
            let from = format!("{}/{place}", one.mirror);
            let two = one.why == Why::Two && !one.at.as_ref().is_some_and(|at| reads(&from, at));
            let told = match &doc {
                Some(doc) if two || !names => {
                    let paused = book.paused(&one.mirror, doc, place);
                    unseen(paused, (one.at.as_deref(), one.part.as_ref()), doc)
                }
                _ => stands(Act::Wait(one.why)),
            };
            let (doc, at) = (doc.as_deref(), one.at.as_deref());
            let of = (from.as_str(), doc, at, one.part.as_ref());
            put(of, told, Ways::default(), (None, None, None));
        } else if doc.is_some() {
            // It is of all its places at once.
            let from = format!("{}/", one.mirror);
            let of = (from.as_str(), doc.as_deref(), None, None);
            put(
                of,
                stands(Act::Wait(one.why)),
                Ways::default(),
                (None, None, None),
            );
        }
    }
    all
}

/// Which way it goes with a yes, when that is all it lacks: that of a password is asked for apart from any other.
fn asked_way(ground: &Ground<'_>, from: &str, seen: &Foreseen) -> Option<MirrorWay> {
    let comes = match keys::waits(seen) {
        true => ground.keys().told_nothing(&clashes::name(from, seen)),
        false => seen.keeps? == Side::File,
    };
    Some(if comes { MirrorWay::In } else { MirrorWay::Out })
}

struct Teller<'a> {
    looked: &'a Looked,
    book: &'a Book,
    plugin: &'a dyn Mirrored,
}

impl Teller<'_> {
    fn says(&self, key: &str) -> String {
        says(self.looked.lang, key)
    }

    fn empty(&self, mirror: &str, way: MirrorWay, (state, key): Worded) -> MirrorCard {
        MirrorCard {
            mirror: mirror.to_owned(),
            of: None,
            way,
            state,
            said: self.says(key),
            may: may((state, key), false, false),
            paused: self.paused(mirror, None),
            review: None,
            ends: Vec::new(),
        }
    }

    fn card(
        &self,
        mirror: &str,
        doc: Option<&str>,
        (way, comes, asks): (MirrorWay, bool, bool),
        ends: &[End],
    ) -> Option<MirrorCard> {
        let of = match doc {
            // A document that is gone may have left its file, and one the plugin does not reach is not told of.
            Some(doc) if !self.gone(doc) => match self.thing(doc) {
                None if comes => None,
                of => Some(of?),
            },
            _ => None,
        };
        // One at a time: once the person chose in one of its files, the next one is named.
        let review = ends.iter().find_map(|one| one.review(of.is_some()));
        let stands = ends.iter().map(|one| one.stands);
        let (state, key) = worded(stands.max_by_key(|(state, _)| weight(*state))?);
        let ends = ends.iter();
        let ends = ends.filter_map(|one| self.end(one, of.is_some())).collect();
        Some(MirrorCard {
            mirror: mirror.to_owned(),
            of,
            way,
            state,
            said: self.says(key),
            may: may((state, key), review.is_some(), asks),
            paused: self.paused(mirror, doc),
            review,
            ends,
        })
    }

    /// Each of its files is one apart, as the person chooses in each.
    fn torn(&self, mirror: &str, doc: &str, ends: &[End]) -> Vec<Torn> {
        let id = doc.parse::<DocId>().ok();
        let Some(of) = Some(doc)
            .filter(|doc| !self.gone(doc))
            .and_then(|doc| self.thing(doc))
        else {
            return Vec::new();
        };
        let state = &self.looked.state;
        let wrote = match id {
            Some(id) => state.docs.get(&id).and_then(|one| one.wrote),
            None => Of::key_of(doc).and_then(|key| self.plugin.store().wrote(state, key)),
        };
        let of_each = ends.iter().filter_map(|one| {
            let clash = one.clash.as_ref()?;
            let changed = one.at.as_deref().and_then(changed_at);
            Some(Torn {
                review: clash.review.clone(),
                mirror: mirror.to_owned(),
                place: one.place.clone(),
                doc: id,
                of: of.clone(),
                title: self.looked.titled(doc),
                at: wrote.max(changed).unwrap_or_default(),
                print: clash.torn.clone()?,
                file: one.at.clone().zip(clash.there.clone()),
            })
        });
        of_each.collect()
    }

    /// Those of the whole mirror, and with a document those of it too.
    fn paused(&self, mirror: &str, doc: Option<&str>) -> Vec<MirrorPaused> {
        let mirror = mirror_of(&self.plugin.whose(), mirror);
        let all = self.book.pauses_of(&mirror);
        let its = all.filter(|(one, _)| one.doc.is_none() || one.doc.as_deref() == doc);
        its.filter_map(|(one, person)| {
            // One that cannot be named would read as all the mirror keeps.
            let of = match &one.doc {
                Some(doc) => Some(self.thing(doc)?),
                None => None,
            };
            Some(MirrorPaused {
                of,
                place: one.place.clone(),
                by: match person {
                    true => PausedBy::Person,
                    false => PausedBy::Plugin,
                },
            })
        })
        .collect()
    }

    fn gone(&self, doc: &str) -> bool {
        let looked = self.looked;
        match doc.parse::<DocId>() {
            Ok(id) => !looked.state.docs.contains_key(&id),
            Err(_) => Of::key_in(doc, &self.plugin.whose()).is_some_and(|key| {
                let private = looked.paths.private();
                matches!(
                    self.plugin.store().owned(&looked.state, &private, key),
                    Ok(None)
                )
            }),
        }
    }

    fn end(&self, one: &End, of_known: bool) -> Option<MirrorEnd> {
        let (state, why) = one.stands;
        let key = key_of(why);
        let (at, root) = (one.at.as_deref(), one.root.as_deref());
        let inside = at
            .zip(root)
            .and_then(|(at, root)| at.strip_prefix(root).ok());
        // A folder the place led to before is not looked at any more.
        let read = at.filter(|_| inside.is_some() && one.reads);
        let changed = read.and_then(changed_at);
        let part = one.part.as_ref();
        Some(MirrorEnd {
            to: to(self.plugin, &one.place, root, at)?,
            part: part.and_then(part_of),
            state,
            why,
            review: one.review(of_known).filter(|_| !one.of_another),
            asks: one.asks,
            stopped: match (one.short.out, one.short.back) {
                (true, _) => Some(MirrorWay::Out),
                (_, true) => Some(MirrorWay::In),
                _ => None,
            },
            against: one.against.map(against),
            rivals: (one.rivals.iter())
                .filter_map(|other| self.thing(other))
                .collect(),
            changed_at: changed.map(|at| at.to_string()),
            said: match (one.short.out, one.short.back) {
                (true, _) if key != "notOut" => {
                    format!("{} {}", self.says(key), self.says("outOff"))
                }
                (_, true) if key != "notBack" => {
                    format!("{} {}", self.says(key), self.says("backOff"))
                }
                _ => self.says(key),
            },
        })
    }

    fn thing(&self, doc: &str) -> Option<Thing> {
        thing(&self.looked.state, self.plugin, doc)
    }
}

fn changed_at(at: &Path) -> Option<jiff::Timestamp> {
    let told = std::fs::metadata(at).ok()?.modified().ok()?;
    jiff::Timestamp::try_from(told).ok()
}

pub fn says(lang: &str, key: &str) -> String {
    tisty_core::i18n::t(lang, &format!("core.mirror.{key}")).to_owned()
}

fn against(one: Against) -> PartAgainst {
    match one {
        Against::Foreign => PartAgainst::Foreign,
        Against::Repeated => PartAgainst::Repeated,
        Against::Covered => PartAgainst::Covered,
        Against::Covers => PartAgainst::Covers,
    }
}

/// A thing as a plugin names it, or nothing when it does not reach it or another one keeps it.
pub fn thing(state: &State, plugin: &dyn Mirrored, doc: &str) -> Option<Thing> {
    if let Some(key) = Of::key_in(doc, &plugin.whose()) {
        return serde_json::from_value(json!({ "own": key })).ok();
    }
    let id: DocId = doc.parse().ok()?;
    let kept = state.docs.get(&id)?;
    plugin
        .knows_of(state, kept)
        .then(|| serde_json::from_value(json!({ "doc": kept.file })).ok())
        .flatten()
}

/// A file as a plugin names it: by its place, never by where it is. Its name may say a title or any field of the
/// document, so who may not read documents is told the place alone.
pub fn to(
    plugin: &dyn Mirrored,
    place: &str,
    root: Option<&Path>,
    at: Option<&Path>,
) -> Option<Thing> {
    let mut to = json!({ "place": place });
    let at = at.filter(|_| plugin.holds(DOCS));
    let inside = at
        .zip(root)
        .and_then(|(at, root)| at.strip_prefix(root).ok());
    if let Some(file) = inside {
        to["file"] = file.to_string_lossy().replace('\\', "/").into();
    }
    serde_json::from_value(to).ok()
}

/// The word for how a file stands.
pub fn standing_of(act: Act) -> &'static str {
    key_of(stands(act).1)
}

/// The same for what may be only a piece of it: over the words of somebody else the person is not asked to choose.
pub fn word_of(act: Act, part: Option<&Piece>) -> &'static str {
    key_of(why_of(act, part))
}

fn why_of(act: Act, part: Option<&Piece>) -> MirrorWhy {
    match (act, part) {
        (Act::Wait(Why::Stranger), Some(_)) => MirrorWhy::StrangerPiece,
        _ => stands(act).1,
    }
}

/// The same words whatever the file says, and whether there is one or not: told apart in any way, also by what comes
/// later, a plugin that only writes there could guess at it. It is told what it lacks, which it knows of itself.
fn unknown(docs: bool) -> Stands {
    let lacks = match docs {
        true => MirrorWhy::NoFiles,
        false => MirrorWhy::NoDocs,
    };
    (MirrorState::Unknown, lacks)
}

/// A folder that is there and lost all it had is not one that is away.
pub fn stands_there(seen: &Foreseen) -> Stands {
    match seen.act {
        Act::Wait(Why::NoPlace) if seen.lost => (MirrorState::Missing, MirrorWhy::Emptied),
        act => (stands(act).0, why_of(act, seen.part.as_ref())),
    }
}

pub fn stands(act: Act) -> Stands {
    use {MirrorState as State, MirrorWhy as Said};
    let why = match act {
        Act::Rest | Act::Note => return (State::InStep, Said::InStep),
        Act::Write | Act::Bring | Act::Weave | Act::Leave => {
            return (State::ToWrite, Said::ToWrite);
        }
        Act::Wait(why) => why,
    };
    match why {
        Why::Moving => (State::ToWrite, Said::ToWrite),
        Why::Paused => (State::Paused, Said::Paused),
        Why::Archived => (State::Paused, Said::Archived),
        Why::Others => (State::Waiting, Said::Others),
        Why::Elsewhere => (State::Waiting, Said::Elsewhere),
        Why::First => (State::Waiting, Said::First),
        Why::Asks => (State::Waiting, Said::Asks),
        Why::Alike => (State::Waiting, Said::Alike),
        Why::Arriving => (State::ToWrite, Said::Arriving),
        Why::Runs => (State::Waiting, Said::Runs),
        Why::Unagreed => (State::Waiting, Said::Unagreed),
        Why::Unapproved => (State::Unapproved, Said::Unapproved),
        Why::Off => (State::Waiting, Said::Off),
        Why::OnlyBack => (State::Waiting, Said::OnlyBack),
        Why::OnlyOut => (State::ChangedOutside, Said::Outside),
        Why::NotOut => (State::Waiting, Said::NotOut),
        Why::NotBack => (State::ChangedOutside, Said::NotBack),
        Why::Older => (State::ChangedOutside, Said::Older),
        Why::Stranger => (State::ChangedOutside, Said::Stranger),
        Why::Both => (State::ChangedBoth, Said::Both),
        Why::Gone => (State::Missing, Said::Gone),
        Why::Blank | Why::Emptied => (State::Blank, Said::Blank),
        Why::Two => (State::Shared, Said::Two),
        Why::Behind => (State::Behind, Said::Behind),
        Why::NoPlace => (State::NoPlace, Said::NoPlace),
        Why::Away => (State::NoPlace, Said::Away),
        Why::Unchosen => (State::Unplaced, Said::Unplaced),
        Why::NotHere => (State::Paused, Said::NotHere),
        Why::Moved => (State::Unplaced, Said::Moved),
        Why::Shut => (State::Cannot, Said::Shut),
        Why::Secret => (State::Cannot, Said::Secret),
        Why::Covered => (State::Cannot, Said::Covered),
        Why::Keys => (State::Waiting, Said::Keys),
        Why::Marked => (State::Waiting, Said::Marked),
        Why::Showing => (State::Waiting, Said::Showing),
        Why::Astray => (State::Cannot, Said::Astray),
        Why::Repeated => (State::Cannot, Said::Repeated),
        Why::Connects => (State::Cannot, Said::Connects),
        Why::Barred => (State::Cannot, Said::Barred),
        Why::Linked | Why::TooBig | Why::Unfit | Why::Unshaped | Why::Unread | Why::Failed => {
            (State::Cannot, Said::Cannot)
        }
    }
}

/// Which one is told of a thing with several files.
pub fn weight(state: MirrorState) -> usize {
    use MirrorState as State;
    match state {
        State::InStep => 0,
        State::Paused => 1,
        State::ToWrite => 2,
        State::Unknown => 3,
        State::Behind => 4,
        State::Unplaced => 5,
        State::NoPlace => 6,
        State::Waiting | State::Unapproved => 7,
        State::Blank => 8,
        State::Missing => 9,
        State::ChangedOutside => 10,
        State::ChangedBoth => 11,
        State::Shared => 12,
        State::Cannot => 13,
    }
}

fn may((state, key): Worded, chooses: bool, asks: bool) -> Vec<MirrorMay> {
    let first = match state {
        MirrorState::Waiting if asks && key == "unagreed" => Some(MirrorMay::Set),
        MirrorState::ToWrite | MirrorState::Unknown => Some(MirrorMay::Run),
        MirrorState::Unplaced => Some(MirrorMay::Place),
        _ => chooses.then_some(MirrorMay::Review),
    };
    let always = [MirrorMay::Pause, MirrorMay::Drop];
    first.into_iter().chain(always).collect()
}

#[cfg(test)]
#[path = "list_test.rs"]
mod tests;
