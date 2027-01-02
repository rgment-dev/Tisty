//! A file born in a folder that a union keeps both ways. The document made of it is one of the union's from then on, so
//! it is made only when it would go to that very file, as it is.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use tisty_markdown::front::{self, Put};

use super::book::one_name;
use super::came::{Coming, held, is_gone};
use super::filed;
use super::form::{blank, fenced};
use super::round::{covered, let_in, said};
use super::union::{Due, Held, Here, ID, Laid, Set, Target, Union, Unset, routed, signed, words};
use super::{Astray, Book, Endings, Finish, Form, Lands, Of, Part, Row, Taken, Thing, Ways, Why};
use super::{born_of, settling};
use crate::docs::BODY_AT_MOST;
use crate::event::DeviceId;
use crate::linked::{escapes, on_disk, printed};
use crate::model::{DocId, FolderId, Kept};
use crate::selecting::{Pattern, Selection, Sight};

/// Until there is a document nothing can go out.
const BACK: Ways = Ways {
    out: false,
    back: true,
};

/// Whether a file can say all that its document has to be: a folder to be in, and fields with one thing to say.
pub(super) fn fits(union: &Union) -> Result<(), Unset> {
    let of = &union.of;
    if of.folder.is_none() {
        return Err(Unset::Everything);
    }
    let others = [
        ("docs", !of.docs.is_empty()),
        ("parent", of.parent.is_some()),
        ("kinds", !of.kinds.is_empty()),
        ("tags", !of.tags.is_empty()),
        ("computers", !of.computers.is_empty()),
        ("marked", of.marked.is_some()),
        ("made_here", of.made_here),
        ("beside", !of.beside.is_empty()),
    ];
    if let Some((one, _)) = others.into_iter().find(|(_, asked)| *asked) {
        return Err(Unset::Part(one.to_owned()));
    }
    if union.shaped.is_some() {
        return Err(Unset::Shaped);
    }
    let [target] = union.to.as_slice() else {
        return Err(Unset::Targets);
    };
    let pattern = Pattern::read(&target.at).map_err(|_| Unset::At(Astray::Pattern))?;
    if pattern.names().any(|one| one == ID) {
        return Err(Unset::At(Astray::Without(ID.to_owned())));
    }
    if target.form.taken == Taken::Always(Part::Whole) {
        return Ok(());
    }
    let parts = pattern.names().map(|one| (one.to_owned(), "a".to_owned()));
    let filled = of.fields.filled(&parts.collect());
    filled
        .map(|_| ())
        .map_err(|one| Unset::Part(one.to_owned()))
}

/// Every new file of the unions that keep a folder both ways, once all their documents have their file.
pub(super) fn due(here: &Here<'_>, book: &Book, laid: &mut Laid) {
    for set in here.state.mirrors() {
        let union = set.union.as_ref();
        let Some(union) = union.filter(|one| one.bears()) else {
            continue;
        };
        let (Some(folder), Some(target)) = (union.of.folder, union.to.first()) else {
            continue;
        };
        let mirror = set.name();
        let from = signed(&mirror, &target.place);
        // One that could not be looked at says why already.
        let Some(root) = laid.looked.get(&from).cloned() else {
            continue;
        };
        let Ok(pattern) = Pattern::read(&target.at) else {
            continue;
        };
        let Some(grant) = book.granted(&mirror, &set.print()) else {
            continue;
        };
        let bearing = Bearing {
            here,
            book,
            set: &set,
            union,
            asks: grant.asks(union).0,
            target,
            pattern,
            folder,
            mirror,
            from,
            root,
        };
        bearing.lay(laid);
    }
    // What one union could not take, another one did.
    let born: BTreeSet<String> = laid.due.iter().map(|one| one_name(&one.at)).collect();
    let taken = |at: &PathBuf| born.contains(&one_name(at));
    laid.held
        .retain(|one| one.why != Why::Astray || !one.at.as_ref().is_some_and(taken));
}

/// One folder outside whose new files are born in one of Tisty.
struct Bearing<'a> {
    here: &'a Here<'a>,
    book: &'a Book,
    set: &'a Set<'a>,
    union: &'a Union,
    asks: Ways,
    target: &'a Target,
    pattern: Pattern,
    folder: FolderId,
    mirror: String,
    from: String,
    root: PathBuf,
}

enum Fresh {
    New(Newborn),
    /// Some computer made a document of it once, and the person took it away.
    Removed,
    /// Its document was said to be of it by another computer, and is still to arrive here.
    Arriving(Newborn),
    /// Its name is not for this union, or it has its document.
    Not,
}

/// A file that is no document yet, with what its name says of it.
struct Newborn {
    id: DocId,
    at: PathBuf,
    form: Form,
    /// What its document says before any word of the file.
    opens: String,
    /// The document that had its name before is still here, and is in another file or in none.
    alike: bool,
}

impl Bearing<'_> {
    fn lay(&self, laid: &mut Laid) {
        let (here, whose) = (self.here, self.set.whose);
        let waits = |why| held(&self.mirror, Some(&self.target.place), why);
        let plain = match (here.places)(whose, &self.target.place, BACK) {
            Ok(place) => place.plain,
            Err(why) => return laid.held.push(waits(why)),
        };
        let inside = self.pattern.folder();
        let within = match inside.is_empty() {
            true => self.root.clone(),
            false => self.root.join(inside),
        };
        if !plain {
            let open = laid.open.entry(self.root.clone()).or_default();
            open.push(within.clone());
        }
        let lands = Lands {
            folder: Some(self.folder),
        };
        if !((here.sees)(whose, self.folder, BACK) && here.outside.takes(whose, lands)) {
            return laid.held.push(waits(Why::Unagreed));
        }
        // One that does not open now may be the document of any of these files.
        let unseen = |one: &Held| {
            let unread = matches!(one.why, Why::Away | Why::Moving | Why::Failed);
            one.mirror == self.mirror && one.doc.is_some() && one.at.is_none() && unread
        };
        if laid.held.iter().any(unseen) || (self.root.is_dir() && is_gone(&within)) {
            return;
        }
        let texts = match here
            .outside
            .texts(whose, &self.target.place, &self.root, inside)
        {
            Ok(texts) => texts,
            Err(why) => return laid.held.push(waits(why)),
        };
        if texts.more {
            laid.held.push(waits(Why::TooBig));
        }
        let going = laid.due.iter().map(Due::at);
        // One that is astray for a union may be what another one asks for.
        let waiting = laid.held.iter().filter(|one| one.why != Why::Astray);
        let going = going.chain(waiting.filter_map(|one| one.at.as_deref()));
        let going: BTreeSet<String> = going.map(one_name).collect();
        let known = self.book.rows().map(|row| (one_name(&row.at), row));
        let known: BTreeMap<String, &Row> = known.collect();
        let mut new = texts.files;
        new.retain(|at| !going.contains(&one_name(at)));
        let (had, new): (Vec<_>, Vec<_>) =
            (new.into_iter()).partition(|at| known.contains_key(&one_name(at)));
        let had = had.iter().filter_map(|at| known.get(&one_name(at)));
        let had = had.filter(|row| {
            let doc = row.doc.parse();
            row.from == self.from && doc.is_ok_and(|doc| self.removed(doc))
        });
        let let_go = had.count() + self.bear(new, plain, laid);
        if let_go > 0 {
            laid.let_go.insert(self.mirror.clone(), let_go);
        }
    }

    /// Lays the ones that can be born, and says how many are not as the person took their document away.
    fn bear(&self, new: Vec<PathBuf>, plain: bool, laid: &mut Laid) -> usize {
        if new.is_empty() {
            return 0;
        }
        let away = self.away();
        // These say already why they have no file, which may be any of the new ones.
        let lost = laid.held.iter().filter(|one| one.mirror == self.mirror);
        let lost: BTreeSet<DocId> = lost
            .filter(|one| one.at.is_none())
            .filter_map(|one| one.doc.as_ref()?.to_string().parse().ok())
            .collect();
        let mut let_go = 0;
        for at in new {
            if let Some(thrown) = away.get(&one_name(&at)) {
                let_go += usize::from(*thrown);
                continue;
            }
            match self.fresh(&at, &lost) {
                Fresh::New(one) => match self.one(one, plain) {
                    Ok(due) => laid.due.push(due),
                    Err(held) => laid.held.push(*held),
                },
                Fresh::Removed => let_go += 1,
                Fresh::Arriving(one) => {
                    // Its words may be for another union that has the same folder.
                    let why = match self.told(&one, plain) {
                        Some(Err(Why::Astray)) => Why::Astray,
                        _ => Why::Arriving,
                    };
                    laid.held.push(self.waits(one.id, one.at, why));
                }
                Fresh::Not => {}
            }
        }
        let_go
    }

    /// The person took that document away, for good or not.
    fn removed(&self, id: DocId) -> bool {
        let state = self.here.state;
        state.trash.contains_key(&id) || state.is_erased(id)
    }

    fn sight(&self) -> Sight<'_, '_> {
        let here = self.here;
        Sight {
            state: here.state,
            root: here.root,
            cache: here.cache,
            computer: here.computer,
            plugin: &self.set.whose.plugin,
            reaches: &|_| true,
        }
    }

    /// Whether that document may be of this union, and whoever set it may not take it, so nothing says it has no file.
    fn unreached(&self, kept: &Kept) -> bool {
        let whose = self.set.whose;
        let reaches = |ways| (self.here.reaches)(whose, kept, ways).then_some(());
        let taken = (self.union.ways).let_go(|ways| reaches(ways).ok_or(Why::Unagreed));
        taken.is_err() && self.union.of.near(&self.sight(), kept)
    }

    /// The files of the documents the person put away, which a computer that never wrote them does not know, each with
    /// whether its document was thrown away and not only archived.
    fn away(&self) -> BTreeMap<String, bool> {
        let (here, of) = (self.here, &self.union.of);
        let (state, sight) = (here.state, self.sight());
        let archived = state.docs.values().filter(|one| state.held_away(one));
        let archived = archived.map(|one| (one, false));
        let thrown = state.trash.values().map(|one| (&one.kept, true));
        let all = thrown.chain(archived);
        let all = all.filter(|(one, _)| of.near(&sight, one));
        let files = all.filter_map(|(one, thrown)| {
            let body = words(here.root, &one.file).ok()?;
            let parts = of.parts(state, one, &body)?;
            let to = routed(self.target, &Of::Doc(one.id), &body, &parts).ok()?;
            Some((one_name(&self.root.join(to)), thrown))
        });
        files.collect()
    }

    fn waits(&self, id: DocId, at: PathBuf, why: Why) -> Held {
        Held {
            doc: Some(id.into()),
            at: Some(at),
            ..held(&self.mirror, Some(&self.target.place), why)
        }
    }

    fn fresh(&self, at: &Path, lost: &BTreeSet<DocId>) -> Fresh {
        self.newborn(at, lost).unwrap_or(Fresh::Not)
    }

    fn newborn(&self, at: &Path, lost: &BTreeSet<DocId>) -> Option<Fresh> {
        let inside = filed::inside(&self.root, at)?;
        let parts = self.pattern.caught(&inside)?.into_iter();
        let parts = parts.map(|(name, value)| (name.to_owned(), value.to_owned()));
        let parts: BTreeMap<String, String> = parts.collect();
        (self.here.lets)(self.set.whose, &self.target.place, at, BACK).ok()?;
        let state = self.here.state;
        let went = filed::went(state, self.set.whose, &self.from, &inside);
        let (id, mut been) = self.unused(&inside);
        been.extend(went);
        if been.iter().any(|id| self.removed(*id)) {
            return Some(Fresh::Removed);
        }
        let out = |id: &DocId| self.book.is_released(&self.from, &id.to_string());
        if been.iter().any(out) {
            return None;
        }
        let kept = |id: &DocId| state.docs.get(id);
        let arriving = been.iter().copied().find(|id| kept(id).is_none());
        let shut = |id: &DocId| {
            let away = |one| state.held_away(one) || self.unreached(one);
            lost.contains(id) || kept(id).is_some_and(away)
        };
        if arriving.is_none() && been.iter().any(shut) {
            return None;
        }
        let form = self.target.form.of(Path::new(&inside));
        let opens = opens(&self.union.of, &form, &parts, at)?;
        let one = Newborn {
            id: arriving.unwrap_or(id),
            at: at.to_owned(),
            form,
            opens,
            alike: !been.is_empty(),
        };
        Some(match arriving {
            Some(_) => Fresh::Arriving(one),
            None => Fresh::New(one),
        })
    }

    /// The first name that no document made here of that file took, and those that did on any computer.
    fn unused(&self, inside: &str) -> (DocId, Vec<DocId>) {
        let state = self.here.state;
        let known = |id: &DocId| state.docs.contains_key(id) || self.removed(*id);
        let mut been = Vec::new();
        let mut again: Option<usize> = None;
        loop {
            let key = again.map(|nth| nth.to_string());
            let born =
                |computer: &DeviceId| born_of(&self.from, &computer.0, inside, key.as_deref());
            let id = born(self.here.computer);
            let all = state.devices.iter().map(born).chain([id]);
            let before = been.len();
            been.extend(all.filter(known));
            if been.len() == before {
                return (id, been);
            }
            again = Some(again.unwrap_or_default() + 1);
        }
    }

    fn one(&self, one: Newborn, plain: bool) -> Result<Due, Box<Held>> {
        let waits = |why| Box::new(self.waits(one.id, one.at.clone(), why));
        let seal = self.here.outside;
        let Some(seal) = seal.seal(format!("{}\0{}", self.from, one_name(&one.at))) else {
            return Err(waits(Why::Failed));
        };
        // With no print it brings nothing: whoever looks at it later says why, or that somebody is at it.
        let print = match self.told(&one, plain) {
            None => String::new(),
            Some(Ok(print)) => print,
            Some(Err(_)) if settling(&one.at) => String::new(),
            Some(Err(why)) => return Err(waits(why)),
        };
        let doc = one.id.to_string();
        Ok(Due {
            mirror: self.mirror.clone(),
            from: self.from.clone(),
            place: self.target.place.clone(),
            id: one.id.into(),
            words: one.opens.into(),
            root: self.root.clone(),
            at: one.at,
            form: one.form,
            ways: BACK,
            short: Ways::default(),
            asks: Ways {
                back: self.asks.back || one.alike,
                ..self.asks
            },
            others: false,
            elsewhere: false,
            first: false,
            born: Finish::default(),
            plain,
            paused: self.book.paused(&self.mirror, &doc, &self.target.place),
            partly: false,
            keys: self.here.keys.clone(),
            earlier: self.here.earlier.clone(),
            part: None,
            lines: Vec::new(),
            comes: Some(Coming {
                seal,
                new: true,
                alike: one.alike,
                goes_back: Some(print),
            }),
            shaped: None,
            doc,
        })
    }

    /// What `goes_back` says, or nothing of a file that is not to be opened.
    fn told(&self, one: &Newborn, plain: bool) -> Option<Result<String, Why>> {
        let shut = escapes(&self.root, &one.at) || crate::holes::a_hole(&one.at);
        (!shut).then(|| self.goes_back(one, plain))
    }

    /// The print of the file, once its document is known to go to this very file and to
    /// leave it as it is.
    fn goes_back(&self, one: &Newborn, plain: bool) -> Result<String, Why> {
        let now = on_disk(&one.at).map_err(|why| said(&why))?;
        let now = now.ok_or(Why::Moving)?;
        let print = printed(&now);
        let renamed = self
            .book
            .rows()
            .any(|row| !row.came && row.from == self.from && row.file == print && is_gone(&row.at));
        if renamed {
            return Err(Why::Gone);
        }
        if std::str::from_utf8(&now).is_ok_and(blank) {
            return Err(Why::Emptied);
        }
        let (words, finish) = read(&one.form, &one.opens, &now)?;
        let parts = self.union.of.caught(&words).ok_or(Why::Astray)?;
        let to = routed(self.target, &Of::Doc(one.id), &words, &parts);
        let same = to.is_ok_and(|to| self.root.join(to) == one.at);
        if !(same && self.target.takes(&words)) {
            return Err(Why::Astray);
        }
        // Where every file is plain, the next round would write this one anew.
        match plain && (finish.bom || finish.endings != Endings::Lf) {
            true => Err(Why::Unfit),
            false => Ok(print),
        }
    }
}

/// The header of a document whose file has none, with what the selection asks for and what the path says.
fn opens(
    of: &Selection,
    form: &Form,
    parts: &BTreeMap<String, String>,
    at: &Path,
) -> Option<String> {
    if form.part == Part::Whole {
        return Some(String::new());
    }
    let mut all = of.fields.filled(parts).ok()?;
    let taken: BTreeSet<&str> = of.fields.names().collect();
    for (name, value) in parts {
        let there = all.iter().any(|(key, _)| key.eq_ignore_ascii_case(name));
        if !there && !taken.contains(name.as_str()) {
            all.push((name, value.clone()));
        }
    }
    let header = all.into_iter().fold(String::new(), |text, (key, value)| {
        let same = |one: &str| one.eq_ignore_ascii_case(key);
        front::with_put(&text, same, key, Some(&Put::Words(value)))
    });
    if form.part == Part::Body {
        return Some(header);
    }
    let ending = at
        .extension()
        .map(|one| one.to_string_lossy().to_lowercase());
    let language = ending.unwrap_or_else(|| "text".to_owned());
    let space = if header.is_empty() { "" } else { "\n" };
    Some(format!("{header}{space}{}", fenced("", &language)))
}

fn read(form: &Form, opens: &str, now: &[u8]) -> Result<(String, Finish), Why> {
    let (words, finish) = form.brought(opens, now).map_err(|_| Why::Unfit)?;
    match words.len() as u64 > BODY_AT_MOST {
        true => Err(Why::TooBig),
        false => Ok((words, finish)),
    }
}

/// What its document is to say, while the file is still the one that was told to go back as it is, and how many of its
/// passwords it has under a mark: with some, the file is not written.
pub(super) fn brings(
    one: &Thing,
    goes_back: &str,
    now: &[u8],
) -> Result<(String, Finish, usize), Why> {
    if printed(now) != goes_back {
        return Err(Why::Moving);
    }
    let says = match covered(now) {
        true => one
            .comes_whole(now, one.hides(), Why::Marked)
            .map(|()| None)?,
        false => let_in(one, now, one.hides())?,
    };
    let (says, hid) = says.unwrap_or_else(|| (now.to_vec(), 0));
    let (words, finish) = read(one.form, one.words, &says)?;
    Ok((words, finish, hid))
}

#[cfg(test)]
#[path = "born_test.rs"]
mod tests;
