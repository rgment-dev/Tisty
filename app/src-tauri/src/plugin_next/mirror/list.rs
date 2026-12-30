//! What a plugin is told of its mirrors: each thing with its files, how they stand and why, in the person's words.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use serde_json::json;
use tisty_core::State;
use tisty_core::api::syncing::linked::path_key;
use tisty_core::api::syncing::mirror::{Act, Book, Foreseen, Laid, Of, Ways, Why, foresee};
use tisty_core::api::syncing::mirror::{Thing as Kept, unsigned};
use tisty_core::event::{DeviceId, Whose};
use tisty_core::model::DocId;
use tisty_plugin::calls::mirror::{
    MirrorCard, MirrorEnd, MirrorList, MirrorMay, MirrorState, MirrorWay,
};
use tisty_plugin::calls::things::Thing;
use tisty_plugin::calls::{Fault, Listed, Refused};
use tisty_plugin::record::Installed;

use super::here::{Ground, named};
use crate::plugin_bridge::{doc_named, folders_up};
use crate::plugin_placed::standing::on_this_computer;
use crate::plugin_synced::whose;
use crate::{Session, held};

/// How many go in one page.
const A_PAGE: usize = 200;

const IN: Ways = Ways {
    out: false,
    back: true,
};

/// What a call of the mirrors looks at, taken in one breath: nothing on the disk is read with the session held.
pub struct Looked {
    pub state: Arc<State>,
    pub paths: tisty_core::Paths,
    pub here: DeviceId,
    pub lang: &'static str,
    community: bool,
}

impl Looked {
    pub fn of(session: &Mutex<Session>) -> Self {
        let now = held(session);
        Self {
            state: Arc::clone(&now.state),
            paths: now.paths.clone(),
            here: now.config.device_id.clone(),
            lang: crate::native::lang(now.locale.as_deref()),
            community: crate::answers::plugins::community_on(&now),
        }
    }

    pub fn home(&self) -> PathBuf {
        self.paths.mirrors()
    }

    pub fn book(&self) -> Result<Book, Refused> {
        Book::open(&self.home(), &self.here.0).map_err(|_| Refused::Failed)
    }

    /// Every plugin the person wants on, since two of them may name one file. The one that asks counts as it is let in
    /// now.
    pub fn records(&self, record: &Installed) -> Vec<Installed> {
        let mut all = crate::plugin_open::all_wanted(&self.paths.plugins(), self.community);
        all.retain(|one| one.id != record.id);
        all.push(record.clone());
        all
    }
}

pub fn list(
    session: &Mutex<Session>,
    record: &Installed,
    asked: MirrorList,
) -> Result<Listed<MirrorCard>, Fault> {
    let looked = Looked::of(session);
    let records = looked.records(record);
    let cards = on_this_computer(|on| {
        let ground = Ground::of(on, &looked.paths, &records, named(&looked.state));
        cards(&looked, &ground, record, &looked.book()?)
    });
    page(&looked.state, cards.ok_or(Refused::Failed)??, asked)
}

fn page(
    state: &State,
    mut cards: Vec<MirrorCard>,
    asked: MirrorList,
) -> Result<Listed<MirrorCard>, Fault> {
    // The files nobody keeps come with what brings a file that has no document.
    if asked.unjoined.0 == Some(true) {
        return Err(Refused::Unfit.into());
    }
    if let Some(one) = &asked.mirror.0 {
        cards.retain(|card| card.mirror == one.as_str());
        if cards.is_empty() {
            return Err(Refused::Missing.into());
        }
    }
    if let Some(of) = &asked.of.0 {
        cards.retain(|card| {
            card.of
                .as_ref()
                .is_some_and(|one| one == of || inside(state, one, of))
        });
    }
    let from = match &asked.after.0 {
        Some(after) => {
            let at = cards
                .iter()
                .position(|card| place_of(card) == after.as_str());
            at.ok_or_else(|| Fault::invalid("after"))? + 1
        }
        None => 0,
    };
    let more = cards.len() > from + A_PAGE;
    let items: Vec<_> = cards.into_iter().skip(from).take(A_PAGE).collect();
    let next = items.last().filter(|_| more).map(place_of);
    Ok(Listed { items, next })
}

// It ends in a mark, or it would come back trimmed.
fn place_of(card: &MirrorCard) -> String {
    // Several may have no document any more, and then each is told by its files.
    let files = || card.ends.iter().map(|one| json!(one.to)).collect();
    let of = card.of.as_ref().map_or_else(files, |of| json!(of));
    let of = of.to_string();
    let print = tisty_plugin::package::sha256(of.as_bytes());
    format!("{}/{}.", card.mirror, &print[..16])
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
    root: Option<PathBuf>,
    act: Act,
}

pub fn cards(
    looked: &Looked,
    ground: &Ground<'_>,
    record: &Installed,
    book: &Book,
) -> Result<Vec<MirrorCard>, Refused> {
    let state = &looked.state;
    let laid = ground.laid(state, &looked.here, book);
    let things: Vec<Kept<'_>> = laid.due.iter().map(|one| one.thing()).collect();
    let seen = foresee(&looked.home(), book, &things);
    let mine = whose(record);
    let all = gathered(&laid, &seen, book, &mine, ground);
    let teller = Teller {
        looked,
        ground,
        record,
        mine: &mine,
        rivals: rivals(&laid),
    };
    let mut cards = Vec::new();
    for set in state.mirrors().filter(|set| *set.whose == mine) {
        let Some(union) = &set.union else {
            cards.push(teller.empty(set.key, MirrorWay::Both, Act::Wait(Why::Unread)));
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
        let of_it = all.range((set.key.to_owned(), None)..);
        let of_it: Vec<_> = of_it.take_while(|((key, _), _)| key == set.key).collect();
        let before = cards.len();
        for ((_, doc), ends) in of_it {
            cards.extend(teller.card(set.key, doc.as_deref(), way, ends));
        }
        if cards.len() == before {
            let act = whole.map_or(Act::Rest, |one| Act::Wait(one.why));
            cards.push(teller.empty(set.key, way, act));
        }
    }
    Ok(cards)
}

type Gathered = BTreeMap<(String, Option<String>), Vec<End>>;

fn gathered(
    laid: &Laid,
    seen: &[Foreseen],
    book: &Book,
    mine: &Whose,
    ground: &Ground<'_>,
) -> Gathered {
    let mut all = Gathered::new();
    let mut put = |from: &str, doc: Option<&str>, at: Option<&Path>, act: Act| {
        let Some((by, key, place)) = unsigned(from).filter(|(by, _, _)| by == mine) else {
            return;
        };
        let end = End {
            place: place.to_owned(),
            at: at.map(Path::to_owned),
            root: ground.root(&by, place),
            act,
        };
        let ends = all.entry((key.to_owned(), doc.map(str::to_owned)));
        ends.or_default().push(end);
    };
    let (now, left) = seen.split_at(laid.due.len());
    for (due, seen) in laid.due.iter().zip(now) {
        put(due.from(), Some(&seen.doc), Some(&seen.at), seen.act);
    }
    let mut told = BTreeSet::new();
    for one in left {
        if let Some(row) = book.row(&one.at) {
            told.insert(path_key(&one.at));
            put(
                &row.from,
                Some(&one.doc),
                Some(&one.at),
                Act::Wait(Why::Behind),
            );
        }
    }
    for row in laid.left(book) {
        if !told.contains(&path_key(&row.at)) {
            put(
                &row.from,
                Some(&row.doc),
                Some(&row.at),
                Act::Wait(Why::Behind),
            );
        }
    }
    for one in &laid.held {
        let doc = one.doc.as_ref().map(Of::to_string);
        if let Some(place) = &one.place {
            let from = format!("{}/{place}", one.mirror);
            put(&from, doc.as_deref(), None, Act::Wait(one.why));
        } else if doc.is_some() {
            // It is of all its places at once.
            put(
                &format!("{}/", one.mirror),
                doc.as_deref(),
                None,
                Act::Wait(one.why),
            );
        }
    }
    all
}

/// The things that go to each file, whoever's the mirror is.
fn rivals(laid: &Laid) -> BTreeMap<String, BTreeSet<String>> {
    let mut all: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for one in &laid.due {
        let docs = all.entry(path_key(one.at())).or_default();
        docs.insert(one.id.to_string());
    }
    all
}

struct Teller<'a> {
    looked: &'a Looked,
    ground: &'a Ground<'a>,
    record: &'a Installed,
    mine: &'a Whose,
    rivals: BTreeMap<String, BTreeSet<String>>,
}

impl Teller<'_> {
    fn says(&self, key: &str) -> String {
        tisty_core::i18n::t(self.looked.lang, &format!("core.mirror.{key}")).to_owned()
    }

    fn empty(&self, mirror: &str, way: MirrorWay, act: Act) -> MirrorCard {
        let (state, key) = match act {
            Act::Rest => (MirrorState::InStep, "nothing"),
            act => stands(act),
        };
        MirrorCard {
            mirror: mirror.to_owned(),
            of: None,
            way,
            state,
            said: self.says(key),
            may: may(state),
            review: None,
            ends: Vec::new(),
            new: false,
        }
    }

    fn card(
        &self,
        mirror: &str,
        doc: Option<&str>,
        way: MirrorWay,
        ends: &[End],
    ) -> Option<MirrorCard> {
        let of = match doc {
            // A document that is gone may have left its file, and one the plugin does not reach is not told of.
            Some(doc) if !self.gone(doc) => Some(self.thing(doc)?),
            _ => None,
        };
        let stands = ends.iter().map(|one| self.stands(one));
        let (state, key) = stands.max_by_key(|(state, _)| weight(*state))?;
        let ends = ends.iter().filter_map(|one| self.end(one, doc)).collect();
        Some(MirrorCard {
            mirror: mirror.to_owned(),
            of,
            way,
            state,
            said: self.says(key),
            may: may(state),
            review: None,
            ends,
            new: false,
        })
    }

    fn reads(&self, place: &str) -> bool {
        self.ground.may(self.mine, place, IN)
    }

    fn gone(&self, doc: &str) -> bool {
        let id = doc.parse::<DocId>();
        id.is_ok_and(|id| !self.looked.state.docs.contains_key(&id))
    }

    /// What a file says is only for who may bring it: told that it changed, or that it already said the same, a
    /// plugin that only writes there could guess at it.
    fn stands(&self, one: &End) -> (MirrorState, &'static str) {
        let told = stands(one.act);
        let of_the_file = matches!(
            one.act,
            Act::Note
                | Act::Wait(
                    Why::Stranger
                        | Why::Older
                        | Why::Both
                        | Why::OnlyOut
                        | Why::Gone
                        | Why::Emptied
                        | Why::Secret
                        | Why::Unfit
                        | Why::TooBig
                        | Why::Linked
                        | Why::Away
                )
        );
        match one.at.is_some() && of_the_file && !self.reads(&one.place) {
            true => (MirrorState::Waiting, "waits"),
            false => told,
        }
    }

    fn end(&self, one: &End, doc: Option<&str>) -> Option<MirrorEnd> {
        let (state, key) = self.stands(one);
        let inside = one.at.as_ref().zip(one.root.as_ref());
        let inside = inside.and_then(|(at, root)| at.strip_prefix(root).ok());
        let mut to = json!({ "place": one.place });
        if let Some(file) = inside {
            to["file"] = file.to_string_lossy().replace('\\', "/").into();
        }
        let at = one.at.as_ref();
        // A folder the place led to before is not looked at any more.
        let read = at.filter(|_| inside.is_some() && self.reads(&one.place));
        let changed = read.and_then(|at| {
            let told = std::fs::metadata(at).ok()?.modified().ok()?;
            jiff::Timestamp::try_from(told).ok()
        });
        let others = at.and_then(|at| self.rivals.get(&path_key(at)));
        let rivals = others.into_iter().flatten();
        Some(MirrorEnd {
            to: serde_json::from_value(to).ok()?,
            part: None,
            state,
            against: None,
            rivals: rivals
                .filter(|other| Some(other.as_str()) != doc)
                .filter_map(|other| self.thing(other))
                .collect(),
            changed_at: changed.map(|at| at.to_string()),
            said: self.says(key),
        })
    }

    fn thing(&self, doc: &str) -> Option<Thing> {
        if let Some(key) = Of::key_of(doc, self.mine) {
            return serde_json::from_value(json!({ "own": key })).ok();
        }
        let id: DocId = doc.parse().ok()?;
        let kept = self.looked.state.docs.get(&id)?;
        super::seen_by(&self.looked.state, self.record, kept)
            .then(|| serde_json::from_value(json!({ "doc": kept.file })).ok())
            .flatten()
    }
}

fn stands(act: Act) -> (MirrorState, &'static str) {
    use MirrorState as State;
    let why = match act {
        Act::Rest | Act::Note => return (State::InStep, "inStep"),
        Act::Write | Act::Bring | Act::Weave | Act::Leave => return (State::ToWrite, "toWrite"),
        Act::Wait(why) => why,
    };
    match why {
        Why::Moving => (State::ToWrite, "toWrite"),
        Why::Paused => (State::Paused, "paused"),
        Why::Archived => (State::Paused, "archived"),
        Why::Others => (State::Waiting, "others"),
        Why::Elsewhere => (State::Waiting, "elsewhere"),
        Why::First => (State::Waiting, "first"),
        Why::Asks => (State::Waiting, "asks"),
        Why::Unagreed => (State::Waiting, "unagreed"),
        Why::OnlyBack => (State::Waiting, "onlyBack"),
        Why::OnlyOut => (State::ChangedOutside, "outside"),
        Why::Older => (State::ChangedOutside, "older"),
        Why::Stranger => (State::ChangedOutside, "stranger"),
        Why::Both => (State::ChangedBoth, "both"),
        Why::Gone => (State::Missing, "gone"),
        Why::Blank | Why::Emptied => (State::Blank, "blank"),
        Why::Two => (State::Shared, "two"),
        Why::Behind => (State::Behind, "behind"),
        Why::NoPlace => (State::NoPlace, "noPlace"),
        Why::Away => (State::NoPlace, "away"),
        Why::Unchosen | Why::NotHere => (State::Unplaced, "unplaced"),
        Why::Moved => (State::Unplaced, "moved"),
        Why::Shut => (State::Cannot, "shut"),
        Why::Secret | Why::Covered => (State::Cannot, "secret"),
        Why::Astray => (State::Cannot, "astray"),
        Why::Barred => (State::Cannot, "barred"),
        Why::Linked | Why::TooBig | Why::Unfit | Why::Unread | Why::Failed => {
            (State::Cannot, "cannot")
        }
    }
}

/// Which one is told of a thing with several files.
fn weight(state: MirrorState) -> usize {
    use MirrorState as State;
    match state {
        State::InStep | State::Unjoined => 0,
        State::Paused => 1,
        State::ToWrite => 2,
        State::Behind => 3,
        State::Unplaced => 4,
        State::NoPlace => 5,
        State::Waiting => 6,
        State::Blank => 7,
        State::Missing => 8,
        State::ChangedOutside => 9,
        State::ChangedBoth => 10,
        State::Shared => 11,
        State::Cannot => 12,
    }
}

fn may(state: MirrorState) -> Vec<MirrorMay> {
    let first = match state {
        MirrorState::ToWrite => Some(MirrorMay::Run),
        MirrorState::Unplaced => Some(MirrorMay::Place),
        _ => None,
    };
    let always = [MirrorMay::Pause, MirrorMay::Drop];
    first.into_iter().chain(always).collect()
}

#[cfg(test)]
#[path = "list_test.rs"]
mod tests;
