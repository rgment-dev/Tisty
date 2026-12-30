//! What a document and its file say when neither goes over the other: the person sees both and chooses. Nothing of it is
//! kept but their answer, which says yes to those very words alone.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use tisty_core::api::syncing::mirror::{
    Act, Answer as Told, Book, Due, Foreseen, Side, Sides, Thing, Why, foresee, sides, unsigned,
    would,
};
use tisty_core::model::DocId;
use tisty_plugin::calls::reviews::ReviewsOpen;
use tisty_plugin::calls::{Fault, Refused};
use tisty_plugin::record::Installed;
use tisty_plugin::watching::MIRROR;

use super::here::{Ground, named};
use super::list::{self, Looked};
use crate::answers::agent_changes::veiled_text;
use crate::plugin_capture::only;
use crate::plugin_mirroring::takes_in;
use crate::plugin_next::live;
use crate::plugin_next::reviews::deciding::{Looked as Compared, looked as compared};
use crate::plugin_placed::standing::on_this_computer;
use crate::{Answer, Refusal, Session};

const NAMED: &str = "o-";

/// Whether it is for the person to say which of the two stays.
pub fn waits(seen: &Foreseen) -> bool {
    let why = matches!(
        seen.act,
        Act::Wait(Why::Both | Why::Stranger | Why::Older | Why::Emptied)
    );
    why && seen.part.is_none() && seen.here.is_some() && seen.there.is_some()
}

/// What names it, the same while it waits. The id of a document inside Tisty is told to no plugin, so none makes it up.
pub fn name(from: &str, doc: &str, at: &Path) -> String {
    let at = at.to_string_lossy();
    let said = [from, doc, &at].join("\n");
    format!(
        "{NAMED}{}",
        &tisty_plugin::package::sha256(said.as_bytes())[..32]
    )
}

/// Which side a choice keeps.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Keep {
    Doc,
    File,
}

impl From<Keep> for Side {
    fn from(keep: Keep) -> Self {
        match keep {
            Keep::Doc => Self::Doc,
            Keep::File => Self::File,
        }
    }
}

/// Whether a side can be kept, and why not where it is not that the mirror goes only the other way.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Kept {
    may: bool,
    why: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct ClashShown {
    review: String,
    /// The name of the plugin whose mirror it is.
    by: String,
    title: String,
    /// What the person calls the folder, and the file in it.
    place: String,
    file: String,
    why: &'static str,
    /// The prints of what they see, which the answer hands back.
    here: String,
    there: String,
    /// What the document says as what goes, and the file as what comes.
    looked: Compared,
    /// A line that carries a secret is covered in what is shown.
    veiled: bool,
    doc: Kept,
    /// What else a yes to the document lets go, said as the mirrors say it.
    warns: Vec<String>,
    /// What bringing the file in would do.
    #[serde(rename = "outside")]
    file_kept: Kept,
}

/// One that waits in a document, for the notice that tells it there.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct ClashTold {
    review: String,
    by: String,
    file: String,
}

/// The words the person had in front, each by its print: the window sends none back.
#[derive(Debug, Clone, Deserialize)]
pub struct Seen {
    pub here: String,
    pub there: String,
}

/// What to write down of a choice.
struct Chosen {
    at: PathBuf,
    told: Told,
    /// The plugin whose mirror it is, when it knew that there was something to choose.
    tells: Option<String>,
}

/// All that every mirror would do now, looked at once.
struct Table<'a> {
    looked: &'a Looked,
    ground: &'a Ground<'a>,
    book: &'a Book,
    records: &'a [Installed],
    things: Vec<Thing<'a>>,
    seen: Vec<Foreseen>,
}

impl<'a> Table<'a> {
    fn of(
        (looked, ground, book): (&'a Looked, &'a Ground<'a>, &'a Book),
        records: &'a [Installed],
        due: &'a [Due],
    ) -> Self {
        let things: Vec<_> = due.iter().map(Due::thing).collect();
        let mut seen = foresee(&looked.home(), book, &things);
        // What comes after has no document to go with any more.
        seen.truncate(things.len());
        Self {
            looked,
            ground,
            book,
            records,
            things,
            seen,
        }
    }

    fn waiting(&self) -> impl Iterator<Item = (usize, &Foreseen, String)> {
        let all = self.seen.iter().enumerate();
        all.filter(|(_, seen)| waits(seen)).map(|(nth, seen)| {
            let name = name(self.things[nth].from, &seen.doc, &seen.at);
            (nth, seen, name)
        })
    }

    fn find(&self, review: &str) -> Answer<(usize, &Foreseen)> {
        let mut all = self.waiting();
        let one = all.find(|(_, _, name)| name == review);
        one.map(|(nth, seen, _)| (nth, seen))
            .ok_or_else(|| Refusal::of("clashGone"))
    }

    fn by(&self, nth: usize) -> String {
        let id = unsigned(self.things[nth].from).map(|(by, _, _)| by);
        let record = (self.records.iter())
            .find(|one| id.as_ref() == Some(&crate::plugin_synced::whose(one)));
        record.map_or_else(
            || id.map(|by| by.plugin).unwrap_or_default(),
            |record| record.name.clone(),
        )
    }

    /// The folder as the person calls it, and the file in it.
    fn place(&self, nth: usize) -> (String, String) {
        let one = &self.things[nth];
        let called = unsigned(one.from).and_then(|(by, _, place)| self.ground.called(&by, place));
        let (title, root) = called.unwrap_or_default();
        let file = one.at.strip_prefix(&root).unwrap_or(&one.at);
        (title, file.to_string_lossy().replace('\\', "/"))
    }

    fn kept(&self, nth: usize, seen: &Foreseen, both: &Sides, keep: Keep) -> Kept {
        let one = &self.things[nth];
        let open = match keep {
            Keep::Doc => one.ways.out,
            Keep::File => one.ways.back,
        };
        if !open {
            return Kept {
                may: false,
                why: None,
            };
        }
        let home = self.looked.home();
        let told = match would(&home, self.book, &self.things, (nth, seen), keep.into()) {
            Act::Bring => self
                .takes_in(one, both)
                .map_or_else(Act::Wait, |()| Act::Bring),
            told => told,
        };
        let shut = matches!(told, Act::Wait(_));
        Kept {
            may: !shut,
            why: shut.then(|| self.says(told)),
        }
    }

    fn says(&self, act: Act) -> String {
        list::says(self.looked.lang, list::standing_of(act))
    }

    /// Asked now, or the choice would be of something the round never does.
    fn takes_in(&self, one: &Thing<'_>, both: &Sides) -> Result<(), Why> {
        let kept = one.doc.parse::<DocId>().ok();
        let kept = kept.and_then(|id| self.looked.state.docs.get(&id));
        let (kept, will) = kept.zip(both.brings.as_deref()).ok_or(Why::Unfit)?;
        let (paths, state) = (&self.looked.paths, &self.looked.state);
        takes_in(paths, state, kept, (one.words, will))
    }

    fn sides(&self, nth: usize, seen: &Foreseen) -> Answer<Sides> {
        sides(self.book, &self.things[nth], seen).ok_or_else(|| Refusal::of("reviewChanged"))
    }

    /// What would have waited for its own yes, were it not that the person chooses here.
    fn warns(&self, nth: usize, both: &Sides) -> Vec<String> {
        let one = &self.things[nth];
        let all = [
            (both.runs, Why::Runs),
            (one.others, Why::Others),
            (one.elsewhere, Why::Elsewhere),
        ];
        let all = all.into_iter().filter(|(so, _)| *so);
        all.map(|(_, why)| self.says(Act::Wait(why))).collect()
    }

    fn shown(&self, review: &str, bared: bool) -> Answer<ClashShown> {
        let (nth, seen) = self.find(review)?;
        let both = self.sides(nth, seen)?;
        let doc = self.kept(nth, seen, &both, Keep::Doc);
        let said = |words: &[u8]| String::from_utf8_lossy(words).into_owned();
        let looked = compared(&said(&both.here), &said(&both.there), bared);
        let (place, file) = self.place(nth);
        let title = (self.looked.state.docs.values())
            .find(|one| one.id.to_string() == seen.doc)
            .and_then(|one| one.title.clone());
        Ok(ClashShown {
            review: review.to_owned(),
            by: self.by(nth),
            title: veiled_text(&title.unwrap_or_default()),
            place,
            file,
            why: match seen.act {
                Act::Wait(Why::Stranger) => "stranger",
                Act::Wait(Why::Older) => "older",
                Act::Wait(Why::Emptied) => "emptied",
                _ => "both",
            },
            here: seen.here.clone().unwrap_or_default(),
            there: seen.there.clone().unwrap_or_default(),
            veiled: looked.veiled(),
            looked,
            warns: match doc.may {
                true => self.warns(nth, &both),
                false => Vec::new(),
            },
            doc,
            file_kept: self.kept(nth, seen, &both, Keep::File),
        })
    }

    /// What to write down in the book, only while both sides still say what the person saw.
    fn answered(&self, review: &str, keep: Keep, saw: &Seen) -> Answer<Chosen> {
        let (nth, seen) = self.find(review)?;
        let same = |print: &Option<String>, saw: &str| print.as_deref() == Some(saw);
        if !same(&seen.here, &saw.here) || !same(&seen.there, &saw.there) {
            return Err(Refusal::of("reviewChanged"));
        }
        if !self.kept(nth, seen, &self.sides(nth, seen)?, keep).may {
            return Err(Refusal::of("clashNotThat"));
        }
        let told = Told {
            keep: keep.into(),
            here: saw.here.clone(),
            there: Some(saw.there.clone()),
            anew: false,
        };
        let of = unsigned(self.things[nth].from);
        let knows = of.filter(|(by, _, place)| self.ground.reads(by, place));
        Ok(Chosen {
            at: seen.at.clone(),
            told,
            tells: knows.map(|(by, _, _)| by.plugin),
        })
    }

    fn told(&self, doc: &str) -> Vec<ClashTold> {
        let docs = &self.looked.state.docs;
        let id = docs.values().find(|one| one.file == doc);
        let id = id.map(|one| one.id.to_string());
        self.waiting()
            .filter(|(_, seen, _)| Some(&seen.doc) == id.as_ref())
            .map(|(nth, _, review)| ClashTold {
                review,
                by: self.by(nth),
                file: self.place(nth).1,
            })
            .collect()
    }
}

/// `wanted` are all the plugins the person wants on, whoever's the mirror is.
fn on_table<T>(
    session: &Mutex<Session>,
    wanted: impl FnOnce(&Looked) -> Vec<Installed>,
    look: impl FnOnce(&Table<'_>) -> Answer<T>,
) -> Answer<T> {
    // A store nobody can read now is no reason to stop: what was read last still tells which two they are.
    let _ = crate::session::caught_up(session);
    let looked = Looked::of(session);
    let failed = || Refusal::of("clashUnread");
    let book = looked.book().map_err(|_| failed())?;
    let records = wanted(&looked);
    let told = on_this_computer(|on| {
        let ground = Ground::of(on, &looked.paths, &records, named(&looked.state));
        let laid = ground.laid(&looked.state, &looked.here, &book);
        look(&Table::of((&looked, &ground, &book), &records, &laid.due))
    });
    told.ok_or_else(failed)?
}

/// Whether the plugin may have it opened: only what its own list of mirrors told it of.
pub fn may_open(
    session: &Mutex<Session>,
    record: &Installed,
    asked: &ReviewsOpen,
) -> Result<String, Fault> {
    // It is told no print of it, so it cannot have seen one.
    if asked.print.0.is_some() {
        return Err(Fault::invalid("print"));
    }
    let review = asked.review.as_str();
    let cards = list::all(session, record)?;
    let told = cards
        .iter()
        .any(|one| one.review.as_deref() == Some(review));
    match told {
        true => Ok(review.to_owned()),
        false => Err(Refused::Missing.into()),
    }
}

#[tauri::command(async)]
pub fn clash_shown(
    window: tauri::WebviewWindow,
    session: tauri::State<'_, Mutex<Session>>,
    review: String,
    bared: bool,
) -> Answer<ClashShown> {
    only(&window, "main")?;
    on_table(&session, Looked::wanted, |table| {
        table.shown(&review, bared)
    })
}

#[tauri::command(async)]
pub fn clash_settle(
    window: tauri::WebviewWindow,
    session: tauri::State<'_, Mutex<Session>>,
    review: String,
    keep: Keep,
    seen: Seen,
) -> Answer<()> {
    use tauri::Manager;
    only(&window, "main")?;
    let tells = settled(&session, Looked::wanted, (&review, keep, &seen))?;
    let app = window.app_handle();
    if let Some(plugin) = tells {
        live::moved(app, MIRROR, Some(&plugin));
    }
    crate::plugin_mirroring::noted(app);
    Ok(())
}

/// Written down alone: the next round looks at both again and does it.
fn settled(
    session: &Mutex<Session>,
    wanted: impl FnOnce(&Looked) -> Vec<Installed>,
    (review, keep, saw): (&str, Keep, &Seen),
) -> Answer<Option<String>> {
    let chosen = on_table(session, wanted, |table| table.answered(review, keep, saw))?;
    let looked = Looked::of(session);
    let failed = || Refusal::of("clashUnread");
    let machine = looked.machine().ok_or_else(failed)?;
    Book::change(&looked.home(), machine, |book| {
        book.answer(&chosen.at, chosen.told);
    })
    .map_err(|_| failed())?;
    Ok(chosen.tells)
}

/// What waits so in one document. It costs nothing where no mirror is kept.
#[tauri::command(async)]
pub fn clashes_told(
    window: tauri::WebviewWindow,
    session: tauri::State<'_, Mutex<Session>>,
    doc: String,
) -> Answer<Vec<ClashTold>> {
    only(&window, "main")?;
    if crate::held(&session).state.mirrors().next().is_none() {
        return Ok(Vec::new());
    }
    on_table(&session, Looked::wanted, |table| Ok(table.told(&doc)))
}

#[cfg(test)]
#[path = "clashes_test.rs"]
mod tests;
