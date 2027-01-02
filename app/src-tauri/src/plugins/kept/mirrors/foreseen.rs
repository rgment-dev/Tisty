//! What setting a mirror would do on this computer, before anyone says yes to it.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use tisty_core::State;
use tisty_core::api::syncing::mirror::{
    Act, Book, Due, Foreseen, Grant, Laid, Lands, Of, Piece, Spot, Union, Ways, Why,
    named as mirror_of, unsigned,
};
use tisty_core::event::Whose;
use tisty_plugin::calls::mirror::{MirrorChange, MirrorDoes};
use tisty_plugin::calls::{Fault, Refused};

use crate::plugins::kept::mirrors::allowed::settable;
use crate::plugins::kept::mirrors::here::Ground;
use crate::plugins::kept::mirrors::list::{Looked, thing, to};
use crate::plugins::kept::mirrors::{DOCS, Mirrored};

/// How many changes one answer tells, and how many files the person is shown by name.
pub(crate) const MOST_TOLD: usize = 200;

pub(crate) type Landing = Vec<Option<Lands>>;

pub type Asked = Vec<(String, Union)>;

/// One change, and whether its file was there with no mirror keeping it and the plugin may not know of those: that is
/// told only once the person said yes.
pub struct Told {
    pub change: MirrorChange,
    pub(crate) hushed: bool,
}

/// Where each of their places leads on this computer, for those that lead somewhere.
pub(crate) fn roots(ground: &Ground<'_>, by: &Whose, all: &Asked) -> BTreeMap<String, PathBuf> {
    let to = all.iter().flat_map(|(_, union)| &union.to);
    to.filter_map(|one| Some((one.place.clone(), ground.root(by, &one.place)?)))
        .collect()
}

/// The places of a mirror with no yes of the person in force on this computer, when its plugin setting it again as it is
/// would have them asked.
pub fn unagreed(
    looked: &Looked,
    ground: &Ground<'_>,
    plugin: &dyn Mirrored,
    book: &Book,
    (key, print, union): (&str, &str, &Union),
) -> BTreeSet<String> {
    let (state, by) = (&looked.state, plugin.whose());
    let name = mirror_of(&by, key);
    let grant = book.granted(&name, print);
    let all = vec![(key.to_owned(), union.clone())];
    let roots = roots(ground, &by, &all);
    let lands = book.lands_of(&name).filter(|_| union.only_comes());
    let lands = lands.filter(|one| plugin.brings_to(state, *one));
    let agreed = |(place, root): (&String, &PathBuf)| {
        let chosen = |one: &Grant| one.lands.is_none() || lands.is_some();
        grant.is_some_and(|one| one.reaches(place, root) && chosen(one))
    };
    let lacks: BTreeSet<String> = (roots.iter().filter(|one| !agreed(*one)))
        .map(|(place, _)| place.clone())
        .collect();
    if lacks.is_empty() || !settable(looked, plugin, union) {
        return BTreeSet::new();
    }
    let prints = BTreeMap::from([(name.clone(), print.to_owned())]);
    let names = [name.clone()];
    let then = granted(book.clone(), &prints, &names, (&all, &roots, &vec![lands]));
    let laid = ground.laid(state, &looked.here, &then);
    let mine = BTreeMap::from([(name, union)]);
    let reads = plugin.holds(DOCS);
    let told = |place: &str| ground.reads_all(&by, place);
    let gives = |union: &Union, place: &str| ground.gives(&by, place, union.ways);
    let asks = refused(&laid, &mine, (reads, &told), &gives).is_ok();
    match asks && !(reads && shares(&laid, &mine)) {
        true => lacks,
        false => BTreeSet::new(),
    }
}

pub(crate) fn prints(state: &State, names: &[String]) -> BTreeMap<String, String> {
    let all = state.mirrors().map(|one| (one.name(), one.print()));
    all.filter(|(name, _)| names.contains(name)).collect()
}

/// Whether the yes was for where each of its places leads now. One the person left out of this computer leads nowhere.
pub(crate) fn reaches_all(
    grant: &Grant,
    union: &Union,
    roots: &BTreeMap<String, PathBuf>,
    left_out: &dyn Fn(&str) -> bool,
) -> bool {
    union.to.iter().all(|one| match roots.get(&one.place) {
        Some(root) => grant.reaches(&one.place, root),
        None => left_out(&one.place),
    })
}

/// The yes to each as it reads now, and to each of its places where it leads now.
pub(crate) fn granted(
    mut book: Book,
    prints: &BTreeMap<String, String>,
    names: &[String],
    (all, roots, lands): (&Asked, &BTreeMap<String, PathBuf>, &Landing),
) -> Book {
    for ((name, (_, union)), lands) in names.iter().zip(all).zip(lands) {
        let Some(print) = prints.get(name) else {
            continue;
        };
        // One said yes to already keeps what the person loosened in it, unless it leads elsewhere now.
        let had = book.granted(name, print).cloned();
        let had = had
            .filter(|grant| reaches_all(grant, union, roots, &|place| book.left_out(name, place)));
        let asking = match &had {
            Some(one) => one.asking,
            None => book.stricter(name, union),
        };
        let to = union.to.iter().map(|one| &one.place);
        let grant = Grant {
            said: print.clone(),
            hands: had.map(|one| one.hands).unwrap_or_default(),
            roots: to
                .filter_map(|place| Some((place.clone(), roots.get(place)?.clone())))
                .collect(),
            lands: *lands,
            asking,
        };
        book.grant(name, Some(grant));
    }
    book
}

/// What keeps the whole of it from being set. Of a filter, one document that cannot go only waits: its title may be any.
pub(crate) fn refused(
    laid: &Laid,
    mine: &BTreeMap<String, &Union>,
    (names, reads): (bool, &dyn Fn(&str) -> bool),
    gives: &dyn Fn(&Union, &str) -> Result<(), Why>,
) -> Result<(), Fault> {
    // One that the document names would tell what it says.
    let told = |union: &Union, place: &str| {
        let mut to = union.to.iter().filter(|one| one.place == place);
        names || to.all(|one| !one.at.contains('{'))
    };
    for (name, union) in mine {
        let out = |place: &str| {
            let mut all = laid.held.iter().filter(|one| one.why == Why::NotHere);
            all.any(|one| one.mirror == *name && one.place.as_deref() == Some(place))
        };
        if !union.to.is_empty() && union.to.iter().all(|one| out(&one.place)) {
            return Err(Refused::Missing.into());
        }
        // Going one way alone is for what is taken back later, and never what they are asked for.
        if (union.to.iter()).any(|one| gives(union, &one.place) == Err(Why::Unagreed)) {
            return Err(Refused::Missing.into());
        }
    }
    for one in &laid.due {
        let union = mine
            .get(&one.mirror)
            .filter(|_| one.short() != Ways::default());
        if union.is_some_and(|union| names_each(union) && told(union, &one.place)) {
            return Err(Refused::Unfit.into());
        }
    }
    for one in &laid.held {
        let Some((union, place)) = mine.get(&one.mirror).zip(one.place.as_ref()) else {
            continue;
        };
        if one.why == Why::NotHere {
            continue;
        }
        // What there is under a name, or how much, is nobody's to find out by asking: the person sees it, and says.
        let looked = matches!(
            one.why,
            Why::NoPlace | Why::Shut | Why::Barred | Why::Linked | Why::TooBig | Why::Failed
        );
        if union.comes && looked && one.doc.is_none() && !reads(place) {
            continue;
        }
        let why = match (one.why, one.doc.as_ref()) {
            (Why::NoPlace | Why::Moved | Why::Shut | Why::Failed, None) => Refused::Barred,
            (Why::TooBig, None) => Refused::TooBig,
            (_, None) => Refused::Missing,
            (Why::Barred | Why::Unagreed | Why::Astray | Why::Connects, Some(_))
                if names_each(union) && told(union, place) =>
            {
                Refused::Unfit
            }
            _ => continue,
        };
        return Err(why.into());
    }
    Ok(())
}

/// Whether it says each thing it takes by its name.
pub(super) fn names_each(union: &Union) -> bool {
    !(union.of.docs.is_empty() && union.own.is_empty())
}

/// Whether some other mirror already takes a document to one of its files, or to the same piece of it. By the names
/// alone, whatever is there.
pub(crate) fn shares(laid: &Laid, mine: &BTreeMap<String, &Union>) -> bool {
    let (its, others): (Vec<&Due>, Vec<&Due>) =
        (laid.due.iter()).partition(|one| mine.contains_key(&one.mirror));
    let file = |one: &Due| Spot::from(one.at()).name();
    let (mut any, mut whole, mut spots) = (BTreeSet::new(), BTreeSet::new(), BTreeSet::new());
    for one in others {
        any.insert(file(one));
        match one.part() {
            Some(_) => spots.insert(one.thing().spot().name()),
            None => whole.insert(file(one)),
        };
    }
    its.into_iter().any(|one| match one.part() {
        Some(_) => whole.contains(&file(one)) || spots.contains(&one.thing().spot().name()),
        None => any.contains(&file(one)),
    })
}

/// What is told to who may not read documents: that each waits in each place, the same whatever it says.
pub fn unnamed(
    looked: &Looked,
    ground: &Ground<'_>,
    plugin: &dyn Mirrored,
    laid: &Laid,
    mine: &BTreeMap<String, &Union>,
) -> (Vec<Told>, bool) {
    let due = laid.due.iter();
    let due = due.map(|one| {
        (
            &one.mirror,
            (!one.is_new()).then_some(&one.id),
            one.place.as_str(),
        )
    });
    let held = laid.held.iter().filter_map(|one| {
        let (doc, place) = one.doc.as_ref().zip(one.place.as_deref())?;
        Some((
            &one.mirror,
            Some(doc).filter(|doc| !unborn(looked, doc)),
            place,
        ))
    });
    let all: BTreeSet<(Option<&Of>, &str)> = (due.chain(held))
        .filter(|(mirror, _, _)| mine.contains_key(*mirror))
        .map(|(_, doc, place)| (doc, place))
        .collect();
    let all: Vec<_> = (all.into_iter())
        .filter_map(|(doc, place)| {
            // A file that is no document yet is told as one more in its place.
            let of = match doc {
                Some(doc) => Some(thing(&looked.state, plugin, &doc.to_string())?),
                None => None,
            };
            let hushed = of.is_none() && !ground.reads_all(&plugin.whose(), place);
            let change = MirrorChange {
                of,
                to: to(plugin, place, None, None)?,
                does: MirrorDoes::Wait,
            };
            Some(Told { change, hushed })
        })
        .collect();
    let more = all.len() > MOST_TOLD;
    (all.into_iter().take(MOST_TOLD).collect(), more)
}

/// What the plugin is told of it. What only a look at the file says is for who may read there: any other is told that it
/// waits, whatever is there, and never which ones Tisty had written.
pub fn changes(
    looked: &Looked,
    ground: &Ground<'_>,
    plugin: &dyn Mirrored,
    laid: &Laid,
    seen: &[Foreseen],
    (book, mine): (&Book, &BTreeMap<String, &Union>),
) -> (Vec<Told>, bool) {
    let by = plugin.whose();
    let mut all = BTreeMap::new();
    let mut put =
        |spot: (&str, &Path, Option<&Piece>), (place, came): (&str, bool), does, there| {
            let (doc, at, part) = spot;
            let reads = ground.reads(&by, place, at);
            let does = match reads {
                true => does,
                false => Some(MirrorDoes::Wait),
            };
            let root = ground.root(&by, place);
            // What came may be where the plugin sees nothing, and then only its file is told.
            let of = thing(&looked.state, plugin, doc);
            let of = of.map(Some).or_else(|| came.then_some(None));
            let unkept = there && book.row(Spot::of(at, part, doc)).is_none();
            let hushed = unkept && reads && !ground.reads_all(&by, place);
            if let Some(((does, of), to)) =
                does.zip(of)
                    .zip(to(plugin, place, root.as_deref(), Some(at)))
            {
                let key = (
                    doc.to_owned(),
                    place.to_owned(),
                    at.to_owned(),
                    part.cloned(),
                );
                all.insert(
                    key,
                    Told {
                        change: MirrorChange { of, to, does },
                        hushed,
                    },
                );
            }
        };
    let (now, left) = seen.split_at(laid.due.len());
    for (due, one) in laid.due.iter().zip(now) {
        if mine.contains_key(&due.mirror) {
            let spot = (one.doc.as_str(), one.at.as_path(), one.part.as_ref());
            let does = match does(one) {
                Some(MirrorDoes::Change) if due.is_new() => Some(MirrorDoes::Create),
                does => does,
            };
            put(spot, (&due.place, due.came()), does, one.there.is_some());
        }
    }
    for one in &laid.held {
        let known = one.at.as_deref().zip(one.place.as_deref());
        let known = known.zip(one.doc.as_ref());
        if let Some(((at, place), doc)) = known.filter(|_| mine.contains_key(&one.mirror)) {
            let new = unborn(looked, doc);
            let doc = doc.to_string();
            let spot = (doc.as_str(), at, one.part.as_ref());
            put(spot, (place, new), Some(MirrorDoes::Wait), new);
        }
    }
    for one in left {
        let from = book.row(one.spot()).and_then(|row| unsigned(&row.from));
        if let Some((_, _, place)) = from.filter(|(of, key, place)| {
            mine.contains_key(&mirror_of(of, key)) && ground.reads(of, place, &one.at)
        }) {
            let spot = (one.doc.as_str(), one.at.as_path(), one.part.as_ref());
            put(spot, (place, false), does(one), false);
        }
    }
    let more = all.len() > MOST_TOLD;
    (all.into_values().take(MOST_TOLD).collect(), more)
}

/// Whether there is no document of it yet, as with a new file that waits.
pub(super) fn unborn(looked: &Looked, one: &Of) -> bool {
    one.doc()
        .is_some_and(|id| !looked.state.docs.contains_key(&id))
}

pub(super) fn does(one: &Foreseen) -> Option<MirrorDoes> {
    Some(match one.act {
        Act::Rest => return None,
        Act::Write if one.there.is_none() => MirrorDoes::Create,
        Act::Write | Act::Bring | Act::Weave => MirrorDoes::Change,
        Act::Note => MirrorDoes::Adopt,
        Act::Leave => MirrorDoes::Remove,
        Act::Wait(_) => MirrorDoes::Wait,
    })
}
