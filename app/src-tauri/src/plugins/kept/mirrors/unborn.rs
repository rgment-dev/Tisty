//! A file outside with no document yet: where it would be one, whether it can, and the pause of the person that leaves it
//! out, by the document it would be.

use std::path::Path;
use std::sync::Mutex;

use serde::Serialize;
use tisty_core::api::documents::docs;
use tisty_core::api::syncing::mirror::{Book, Due, Laid, Lands, Of, Pause, Thing, Why, unsigned};
use tisty_core::model::DocId;

use crate::answers::agent_changes::veiled_text;
use crate::plugins::kept::mirrors::Mirrored;
use crate::plugins::kept::mirrors::clashes::Table;
use crate::plugins::kept::mirrors::here::{Ground, named};
use crate::plugins::kept::mirrors::list::Looked;
use crate::plugins::kept::mirrors::taking::takes_new;
use crate::plugins::kept::placed::standing::on_this_computer;
use crate::{Answer, Refusal, Session};

/// The document that a yes makes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(super) struct Becomes {
    #[serde(skip)]
    pub(crate) title: String,
    /// The folder of Tisty it goes to, or nothing when it goes to none.
    folder: Option<String>,
    /// What names its file, for the person to leave it out.
    leaves: Leaves,
}

/// What the person pauses of one document: all its files in one place of a mirror.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(super) struct Leaves {
    plugin: String,
    mirror: String,
    doc: String,
    place: String,
}

impl Table<'_> {
    fn lands(&self, one: &Thing<'_>) -> Option<Lands> {
        let (by, key, _) = unsigned(one.from)?;
        let mut sets = self.looked.state.mirrors();
        let set = sets.find(|set| *set.whose == by && set.key == key)?;
        let grant = self.book.granted(&set.name(), &set.print());
        set.union?.lands(grant.and_then(|one| one.lands))
    }

    /// What the round would answer to those words.
    pub(super) fn takes_new(&self, one: &Thing<'_>, brings: Option<&str>) -> Result<(), Why> {
        let words = brings.ok_or(Why::Unfit)?;
        let lands = self.lands(one).ok_or(Why::Unagreed)?;
        let judged = unsigned(one.from).and_then(|(by, _, _)| self.ground.judged(&by));
        let (paths, state) = (&self.looked.paths, &self.looked.state);
        takes_new(paths, state, judged.ok_or(Why::Off)?, lands, words)
    }

    pub(super) fn becomes(&self, one: &Thing<'_>, will: &[u8]) -> Option<Becomes> {
        let lands = self
            .lands(one)
            .filter(|_| one.comes.is_some_and(|one| one.new))?;
        let folder = lands
            .folder
            .and_then(|id| self.looked.state.folders.get(&id));
        Some(Becomes {
            title: veiled_text(&docs::titled(&String::from_utf8_lossy(will))),
            folder: folder.map(|one| one.name.clone()),
            leaves: self.leaves(one)?,
        })
    }

    pub(super) fn leaves(&self, one: &Thing<'_>) -> Option<Leaves> {
        let (by, key, place) = unsigned(one.from)?;
        let kept = one.doc.parse().ok();
        let kept = kept.and_then(|id| self.looked.state.docs.get(&id));
        Some(Leaves {
            plugin: by.plugin,
            mirror: key.to_owned(),
            doc: kept.map_or_else(|| one.doc.to_owned(), |kept| kept.file.clone()),
            place: place.to_owned(),
        })
    }
}

/// What of a mirror: all of it, or one document or one place alone.
#[derive(Debug, serde::Deserialize)]
pub struct Part {
    pub(crate) mirror: String,
    pub(crate) doc: Option<String>,
    pub(crate) place: Option<String>,
}

/// What to pause, when they name a document that is not here in one place of a mirror of that plugin.
pub(crate) fn left(looked: &Looked, plugin: &dyn Mirrored, what: &Part) -> Option<Pause> {
    let doc = what.doc.as_deref()?.parse::<DocId>().ok()?;
    let by = plugin.whose();
    let mut sets = looked.state.mirrors();
    let set = sets.find(|set| *set.whose == by && set.key == what.mirror)?;
    let place = what.place.clone()?;
    (!looked.state.docs.contains_key(&doc)).then(|| Pause {
        mirror: set.name(),
        doc: Some(doc.to_string()),
        place: Some(place),
    })
}

/// The file it is of, while it is there and has no document. One that stopped being fit for a document is held instead.
pub(crate) fn found<'a>(laid: &'a Laid, one: &Pause) -> Option<&'a Path> {
    let is = |mirror: &str, doc: &str, place: Option<&str>| {
        one.mirror == mirror && one.doc.as_deref() == Some(doc) && one.place.as_deref() == place
    };
    let new = laid.due.iter().filter(|due| due.is_new());
    let mut new = new.filter(|due| is(&due.mirror, due.thing().doc, Some(&due.place)));
    let mut held = laid.held.iter().filter(|held| {
        let doc = held.doc.as_ref().map(Of::to_string);
        doc.is_some_and(|doc| is(&held.mirror, &doc, held.place.as_deref()))
    });
    new.next()
        .map(Due::at)
        .or_else(|| held.find_map(|held| held.at.as_deref()))
}

/// The file in its folder, as the person knows it by.
pub(crate) fn called(ground: &Ground<'_>, plugin: &dyn Mirrored, place: &str, at: &Path) -> String {
    let root = ground.root(&plugin.whose(), place);
    let file = root.and_then(|root| at.strip_prefix(root).ok());
    file.unwrap_or(Path::new(at.file_name().unwrap_or_default()))
        .to_string_lossy()
        .replace('\\', "/")
}

/// Leaves it out, or lets it be asked again. Whether no other pause holds it still.
pub(crate) fn leave(
    session: &Mutex<Session>,
    plugin: &dyn Mirrored,
    (one, paused): (Pause, bool),
) -> Answer<bool> {
    let gone = || Refusal::of("gone");
    let failed = || Refusal::of("unwritable");
    let looked = Looked::of(session);
    let machine = looked.machine().ok_or_else(failed)?;
    let book = looked.book().map_err(|_| failed())?;
    let at = on_this_computer(|on| {
        let ground = Ground::asked_by(on, &looked.paths, (plugin, &[]), named(&looked.state));
        let laid = ground.laid(&looked.state, &looked.here, &book);
        found(&laid, &one).map(Path::to_owned)
    });
    let at = at.ok_or_else(failed)?.ok_or_else(gone)?;
    Book::change(&looked.home(), machine, |book| {
        book.pause(one.clone(), paused);
        book.unanswer(at.as_path());
        !paused && book.stands_still(&one)
    })
    .map(|held| !held)
    .map_err(|_| failed())
}
