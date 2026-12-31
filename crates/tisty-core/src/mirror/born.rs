//! A file born in a folder that a union keeps both ways. The document made of it is one of the union's from then on, so
//! it is made only when it would go to that very file, as it is.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use tisty_markdown::front::{self, Put};

use super::book::one_name;
use super::came::{Coming, held, is_gone};
use super::form::{blank, fenced};
use super::round::{covered, said};
use super::union::{Due, Held, Here, ID, Laid, Set, Target, Union, Unset, routed, signed};
use super::{Astray, Book, Endings, Finish, Form, Lands, Of, Part, Taken, Thing, Ways, Why};
use super::{born_of, settling};
use crate::docs::{BODY_AT_MOST, print_of_text};
use crate::event::DeviceId;
use crate::linked::{escapes, on_disk, printed};
use crate::model::{DocId, FolderId};
use crate::selecting::{Pattern, Selection};
use crate::veiled::{Hides, Seal, veiled};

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
        let Some(union) = union.filter(|one| one.comes && !one.only_comes()) else {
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
        let bearing = Bearing {
            here,
            book,
            set: &set,
            union,
            target,
            pattern,
            folder,
            mirror,
            from,
            root,
        };
        bearing.lay(laid);
    }
}

/// One folder outside whose new files are born in one of Tisty.
struct Bearing<'a> {
    here: &'a Here<'a>,
    book: &'a Book,
    set: &'a Set<'a>,
    union: &'a Union,
    target: &'a Target,
    pattern: Pattern,
    folder: FolderId,
    mirror: String,
    from: String,
    root: PathBuf,
}

/// A file that is no document yet, with what its name says of it.
struct Fresh {
    id: DocId,
    at: PathBuf,
    inside: String,
    form: Form,
    /// What its document says before any word of the file.
    opens: String,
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
        let texts = match here.outside.texts(&self.root, inside) {
            Ok(texts) => texts,
            Err(why) => return laid.held.push(waits(why)),
        };
        if texts.more {
            laid.held.push(waits(Why::TooBig));
        }
        let going = laid.due.iter().map(Due::at);
        let going = going.chain(laid.held.iter().filter_map(|one| one.at.as_deref()));
        let known = self.book.rows().map(|row| row.at.as_path());
        let taken: BTreeSet<String> = going.chain(known).map(one_name).collect();
        for at in texts.files {
            if taken.contains(&one_name(&at)) {
                continue;
            }
            match self.fresh(at).and_then(|one| self.one(one, plain)) {
                Some(Ok(due)) => laid.due.push(due),
                Some(Err(held)) => laid.held.push(held),
                None => {}
            }
        }
    }

    /// Nothing for one whose name is not for this union, or whose document there was once.
    fn fresh(&self, at: PathBuf) -> Option<Fresh> {
        let steps = at.strip_prefix(&self.root).ok()?.iter();
        let steps: Option<Vec<&str>> = steps.map(|step| step.to_str()).collect();
        let inside = steps?.join("/");
        let parts = self.pattern.caught(&inside)?.into_iter();
        let parts = parts.map(|(name, value)| (name.to_owned(), value.to_owned()));
        let parts: BTreeMap<String, String> = parts.collect();
        (self.here.lets)(self.set.whose, &self.target.place, &at, BACK).ok()?;
        let state = self.here.state;
        let id = self.born(self.here.computer, &inside);
        let been = state.docs.contains_key(&id) || state.trash.contains_key(&id);
        if been || state.is_erased(id) {
            return None;
        }
        let form = self.target.form.of(Path::new(&inside));
        let opens = opens(&self.union.of, &form, &parts, &at)?;
        Some(Fresh {
            id,
            at,
            inside,
            form,
            opens,
        })
    }

    fn born(&self, computer: &DeviceId, inside: &str) -> DocId {
        born_of(&self.from, &computer.0, inside, None)
    }

    fn one(&self, one: Fresh, plain: bool) -> Option<Result<Due, Held>> {
        let waits = |why| Held {
            doc: Some(one.id.into()),
            at: Some(one.at.clone()),
            ..held(&self.mirror, Some(&self.target.place), why)
        };
        let seal = self.here.outside;
        let Some(seal) = seal.seal(format!("{}\0{}", self.from, one_name(&one.at))) else {
            return Some(Err(waits(Why::Failed)));
        };
        let shut = escapes(&self.root, &one.at) || crate::holes::a_hole(&one.at);
        // With no print it brings nothing: whoever looks at it later says why, or that somebody is at it.
        let print = match (!shut).then(|| self.goes_back(&one, plain)) {
            None => String::new(),
            Some(Ok((_, words))) if self.of_another_computer(&one.inside, &words) => return None,
            Some(Ok((print, _))) => print,
            Some(Err(_)) if settling(&one.at) => String::new(),
            Some(Err(why)) => return Some(Err(waits(why))),
        };
        let doc = one.id.to_string();
        Some(Ok(Due {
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
            asks: self.union.asks,
            others: false,
            elsewhere: false,
            first: false,
            born: Finish::default(),
            plain,
            paused: self.book.paused(&self.mirror, &doc, &self.target.place),
            partly: false,
            part: None,
            comes: Some(Coming {
                seal,
                new: true,
                goes_back: Some(print),
            }),
            shaped: None,
            doc,
        }))
    }

    /// The print of the file and the words of its document, once that document is known to go to this very file and to
    /// leave it as it is.
    fn goes_back(&self, one: &Fresh, plain: bool) -> Result<(String, String), Why> {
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
            false => Ok((print, words)),
        }
    }

    /// Whether another computer made a document of the same file with these very words, wherever it is now.
    fn of_another_computer(&self, inside: &str, words: &str) -> bool {
        let (state, print) = (self.here.state, print_of_text(words));
        let others = state
            .devices
            .iter()
            .filter(|one| *one != self.here.computer);
        let mut others = others.map(|one| self.born(one, inside));
        others.any(|id| {
            let thrown = || state.trash.get(&id).map(|one| &one.kept);
            let kept = state.docs.get(&id).or_else(thrown);
            kept.is_some_and(|kept| kept.print.as_deref() == Some(print.as_str()))
        })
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

/// What its document is to say, while the file is still the one that was told to go back as it is. A secret does not come
/// in under a mark: the mark would take its place in the file.
pub(super) fn brings(
    one: &Thing,
    seal: &Seal,
    goes_back: &str,
    now: &[u8],
) -> Result<(String, Finish), Why> {
    if printed(now) != goes_back {
        return Err(Why::Moving);
    }
    if covered(now) {
        return Err(Why::Covered);
    }
    let name = one.at.file_name().unwrap_or_default().to_string_lossy();
    let text = std::str::from_utf8(now).map_err(|_| Why::Unfit)?;
    let hides = veiled(text, Hides::of(&name), seal).text != text;
    if hides || crate::agent::secret_in(now).is_some() {
        return Err(Why::Secret);
    }
    read(one.form, one.words, now)
}

#[cfg(test)]
#[path = "born_test.rs"]
mod tests;
