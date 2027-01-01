//! What a document and its file say when neither goes over the other: the person sees both and chooses. Nothing of it is
//! kept but their answer, which says yes to those very words alone.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use tisty_core::api::syncing::mirror::{
    Act, Answer as Told, Book, Due, Foreseen, Piece, Side, Sides, Spot, Thing, Why, foresee, sides,
    unsigned, would,
};
use tisty_core::model::DocId;
use tisty_plugin::calls::mirror::MirrorCard;
use tisty_plugin::calls::reviews::ReviewsOpen;
use tisty_plugin::calls::{Fault, Refused};
use tisty_plugin::record::Installed;
use tisty_plugin::watching::MIRROR;

use super::here::{Ground, named};
use super::keys;
use super::list::{self, Looked};
use super::naming::{self, ShownScript};
use super::yeses::YesShown;
use crate::answers::agent_changes::veiled_text;
use crate::plugin_next::live;
use crate::plugins::door::mirrors::as_it_stands;
use crate::plugins::kept::compared::{Looked as Compared, looked as compared};
use crate::plugins::kept::from_window::only;
use crate::plugins::kept::mirrors::Mirrored;
use crate::plugins::kept::mirrors::taking::{takes_in, ties};
use crate::plugins::kept::placed::standing::on_this_computer;
use crate::plugins::running::setup::main_or_its_own;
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
pub fn name(from: &str, seen: &Foreseen) -> String {
    named_by(from, &seen.doc, &seen.at, seen.part.as_ref())
}

/// Names what both sides say now, for Tisty alone: a plugin is told it as `list::as_told` makes it.
pub fn print_of(seen: &Foreseen) -> String {
    let side = |print: &Option<String>| print.clone().unwrap_or_default();
    let said = [side(&seen.here), side(&seen.there)].join("\n");
    tisty_plugin::package::sha256(said.as_bytes())[..32].to_owned()
}

pub fn named_by(from: &str, doc: &str, at: &Path, part: Option<&Piece>) -> String {
    let mut said = [from, doc, &at.to_string_lossy()].join("\n");
    if let Some(part) = part {
        said.push_str(&format!("\n{part:?}"));
    }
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
    pub(super) may: bool,
    pub(super) why: Option<String>,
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
    pub(super) review: String,
    pub(super) by: String,
    pub(super) file: String,
    /// What the person is asked there.
    pub(super) asks: Asks,
    /// Of the passwords that came in covered, how many.
    pub(super) covered: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Asks {
    /// To keep one of two that say something else.
    Choose,
    /// To let the document go out.
    Out,
    /// To bring in what the file says.
    In,
    /// Whether its passwords may leave with it.
    Keys,
    /// How those of the file come in.
    KeysIn,
    /// Nothing waits: they came in covered, and the person may say something else.
    Covered,
}

/// What the window shows of one that waits: the two sides, or what a yes would do.
#[derive(Debug, Serialize)]
#[serde(untagged)]
pub enum Shown {
    Clash(Box<ClashShown>),
    Yes(Box<YesShown>),
    /// Its passwords are asked about in the main window, where no other answers.
    Keys {
        review: String,
        asks: Asks,
    },
}

/// The words the person had in front, each by its print: the window sends none back.
#[derive(Debug, Clone, Deserialize)]
pub struct Seen {
    pub here: String,
    pub there: String,
}

/// What to write down of a choice.
pub(super) struct Chosen {
    pub(super) told: Vec<(Spotted, Told)>,
    /// The plugin whose mirror it is, when it knew that there was something to choose.
    pub(super) tells: Option<String>,
}

/// A file, or the piece of it, that an answer is for.
pub(super) struct Spotted {
    pub(super) at: PathBuf,
    pub(super) part: Option<Piece>,
    pub(super) doc: String,
}

impl Spotted {
    pub(super) fn of(seen: &Foreseen) -> Self {
        Self {
            at: seen.at.clone(),
            part: seen.part.clone(),
            doc: seen.doc.clone(),
        }
    }

    pub(super) fn spot(&self) -> Spot<'_> {
        Spot::of(&self.at, self.part.as_ref(), &self.doc)
    }
}

/// All that every mirror would do now, looked at once.
pub(super) struct Table<'a> {
    pub(super) looked: &'a Looked,
    pub(super) ground: &'a Ground<'a>,
    pub(super) book: &'a Book,
    records: &'a [Installed],
    due: &'a [Due],
    pub(super) things: Vec<Thing<'a>>,
    pub(super) seen: Vec<Foreseen>,
}

impl<'a> Table<'a> {
    pub(super) fn of(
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
            due,
            things,
            seen,
        }
    }

    /// The same as it would be with another book.
    pub(super) fn with<T>(&self, book: &Book, look: impl FnOnce(&Table<'_>) -> T) -> T {
        let looked = self.looked;
        let laid = self.ground.laid(&looked.state, &looked.here, book);
        look(&Table::of(
            (looked, self.ground, book),
            self.records,
            &laid.due,
        ))
    }

    fn waiting(&self) -> impl Iterator<Item = (usize, &Foreseen, String)> {
        let all = self.seen.iter().enumerate();
        all.filter(|(_, seen)| waits(seen)).map(|(nth, seen)| {
            let name = name(self.things[nth].from, seen);
            (nth, seen, name)
        })
    }

    fn find(&self, review: &str) -> Answer<(usize, &Foreseen)> {
        let mut all = self.waiting();
        let one = all.find(|(_, _, name)| name == review);
        one.map(|(nth, seen, _)| (nth, seen))
            .ok_or_else(|| Refusal::of("clashGone"))
    }

    pub(super) fn by(&self, nth: usize) -> String {
        let id = unsigned(self.things[nth].from).map(|(by, _, _)| by);
        let record = (self.records.iter())
            .find(|one| id.as_ref() == Some(&crate::plugins::kept::synced::whose(one)));
        record.map_or_else(
            || id.map(|by| by.plugin).unwrap_or_default(),
            |record| record.name.clone(),
        )
    }

    /// The scripts that what would go out calls.
    pub(super) fn scripts(&self, nth: usize) -> Vec<ShownScript> {
        let due = &self.due[nth];
        let judged = unsigned(due.from()).and_then(|(by, _, _)| self.ground.judged(&by));
        let home = self.looked.paths.plugins();
        let all = due.lines().iter().map(|(one, _)| one);
        judged.map_or_else(Vec::new, |judged| naming::shown(&home, judged, all))
    }

    /// The folder as the person calls it, and the file in it.
    pub(super) fn place(&self, nth: usize) -> (String, String) {
        let one = &self.things[nth];
        let called = unsigned(one.from).and_then(|(by, _, place)| self.ground.called(&by, place));
        let (title, root) = called.unwrap_or_default();
        let file = one.at.strip_prefix(&root).unwrap_or(&one.at);
        (title, file.to_string_lossy().replace('\\', "/"))
    }

    fn kept(&self, nth: usize, seen: &Foreseen, both: &Sides, keep: Keep) -> Kept {
        let one = &self.things[nth];
        let open = match keep {
            Keep::Doc => one.ways.out && keys::covered(self.book, one) == 0,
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
                .takes_in(one, both.brings.as_deref())
                .map_or_else(Act::Wait, |()| Act::Bring),
            told => told,
        };
        // Its passwords are asked about once it is chosen.
        let shut = matches!(told, Act::Wait(why) if !why.of_keys());
        Kept {
            may: !shut,
            why: shut.then(|| self.says(told)),
        }
    }

    pub(super) fn says(&self, act: Act) -> String {
        list::says(self.looked.lang, list::standing_of(act))
    }

    /// Asked now, or the choice would be of something the round never does.
    pub(super) fn takes_in(&self, one: &Thing<'_>, brings: Option<&str>) -> Result<(), Why> {
        if one.comes.is_some_and(|one| one.new) {
            return self.takes_new(one, brings);
        }
        let kept = one.doc.parse::<DocId>().ok();
        let kept = kept.and_then(|id| self.looked.state.docs.get(&id));
        let (kept, will) = kept.zip(brings).ok_or(Why::Unfit)?;
        if one.comes.is_some() && ties(one.words) != ties(will) {
            return Err(Why::Barred);
        }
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
        Ok(ClashShown {
            review: review.to_owned(),
            by: self.by(nth),
            title: self.title(&seen.doc),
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

    pub(super) fn title(&self, doc: &str) -> String {
        veiled_text(&self.looked.titled(doc).unwrap_or_default())
    }

    /// Who hears that it was decided: nobody who was not told that it waited.
    pub(super) fn tells(&self, nth: usize) -> Option<String> {
        let thing = &self.things[nth];
        let of = unsigned(thing.from);
        let knows = of.filter(|(by, _, place)| self.ground.reads(by, place, &thing.at));
        knows.map(|(by, _, _)| by.plugin)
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
        Ok(Chosen {
            told: vec![(Spotted::of(seen), told)],
            tells: self.tells(nth),
        })
    }

    pub(super) fn told(&self, doc: &str) -> Vec<ClashTold> {
        let docs = &self.looked.state.docs;
        let Some(id) = docs.values().find(|one| one.file == doc) else {
            return Vec::new();
        };
        let id = id.id.to_string();
        let torn = self.waiting().filter(|(_, seen, _)| seen.doc == id);
        let torn = torn.map(|(nth, _, review)| ClashTold {
            review,
            by: self.by(nth),
            file: self.place(nth).1,
            asks: Asks::Choose,
            covered: 0,
        });
        let its = torn.chain(self.yeses(&id));
        its.chain(self.keys_told(&id)).collect()
    }
}

/// `wanted` are all the plugins the person wants on, whoever's the mirror is.
pub(super) fn on_table<T>(
    session: &Mutex<Session>,
    wanted: impl FnOnce(&Looked) -> Vec<Installed>,
    look: impl FnOnce(&Table<'_>) -> Answer<T>,
) -> Answer<T> {
    // A store nobody can read now is no reason to stop: what was read last still tells which two they are.
    let _ = crate::session::caught_up(session);
    let looked = Looked::of(session);
    let records = wanted(&looked);
    laid_out(&looked, &records, look)
}

pub(super) fn laid_out<T>(
    looked: &Looked,
    records: &[Installed],
    look: impl FnOnce(&Table<'_>) -> Answer<T>,
) -> Answer<T> {
    let failed = || Refusal::of("clashUnread");
    let book = looked.book().map_err(|_| failed())?;
    let told = on_this_computer(|on| {
        let ground = Ground::of(
            on,
            &looked.paths,
            (as_it_stands, records),
            named(&looked.state),
        );
        let laid = ground.laid(&looked.state, &looked.here, &book);
        look(&Table::of((looked, &ground, &book), records, &laid.due))
    });
    told.ok_or_else(failed)?
}

/// Whether the plugin may have it opened: only what it was told of, in its list of mirrors or in that of what waits.
pub fn may_open(
    session: &Mutex<Session>,
    plugin: &dyn Mirrored,
    asked: &ReviewsOpen,
) -> Result<String, Fault> {
    let review = asked.review.as_str();
    let looked = Looked::of(session);
    let (cards, torn) = list::known(&looked, plugin)?;
    let torn = torn.into_iter().find(|one| one.review == review);
    let waits = |one: &MirrorCard| one.review.as_deref() == Some(review);
    if torn.is_none() && !cards.iter().any(waits) {
        return Err(Refused::Missing.into());
    }
    let Some(saw) = &asked.print.0 else {
        return Ok(review.to_owned());
    };
    // Only of a clash is it told a print: with one, what waits there now is another thing.
    let now = list::as_told(&looked, torn.into_iter().collect())?;
    match now.iter().any(|one| one.print == *saw) {
        true => Ok(review.to_owned()),
        false => Err(Refused::Changed.into()),
    }
}

/// Besides the main window, the one Tisty has for a plugin, and there what waits in a mirror of that plugin alone.
pub(super) fn may_answer(
    window: &tauri::WebviewWindow,
    session: &Mutex<Session>,
    review: &str,
) -> Answer<()> {
    only(window, "main")
        .or_else(|_| main_or_its_own(window, &whose_is(session, Looked::wanted, review)?))
}

/// The plugin that keeps the mirror it waits in.
pub(super) fn whose_is(
    session: &Mutex<Session>,
    wanted: impl FnOnce(&Looked) -> Vec<Installed>,
    review: &str,
) -> Answer<String> {
    on_table(session, wanted, |table| {
        let mut all = table.seen.iter().zip(&table.things);
        all.find(|(seen, one)| name(one.from, seen) == review)
            .and_then(|(_, one)| unsigned(one.from))
            .map(|(by, _, _)| by.plugin)
            .ok_or_else(|| Refusal::of("clashGone"))
    })
}

#[tauri::command(async)]
pub fn clash_shown(
    window: tauri::WebviewWindow,
    session: tauri::State<'_, Mutex<Session>>,
    review: String,
    bared: bool,
) -> Answer<Shown> {
    may_answer(&window, &session, &review)?;
    shown(&session, Looked::wanted, (&review, bared))
}

pub(crate) fn shown(
    session: &Mutex<Session>,
    wanted: impl FnOnce(&Looked) -> Vec<Installed>,
    (review, bared): (&str, bool),
) -> Answer<Shown> {
    on_table(session, wanted, |table| match table.asks(review) {
        _ if table.asks_of_keys(review) => Ok(Shown::Keys {
            review: review.to_owned(),
            asks: Asks::Keys,
        }),
        true => table
            .yes_shown(review, bared)
            .map(|one| Shown::Yes(Box::new(one))),
        false => table
            .shown(review, bared)
            .map(|one| Shown::Clash(Box::new(one))),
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
    may_answer(&window, &session, &review)?;
    let tells = settled(&session, Looked::wanted, (&review, keep, &seen))?;
    heard(window.app_handle(), tells);
    Ok(())
}

pub(super) fn heard(app: &tauri::AppHandle, tells: Option<String>) {
    if let Some(plugin) = tells {
        live::moved(app, MIRROR, Some(&plugin));
    }
    crate::plugins::kept::mirrors::waking::noted(app);
}

/// Written down alone: the next round looks at both again and does it.
fn settled(
    session: &Mutex<Session>,
    wanted: impl FnOnce(&Looked) -> Vec<Installed>,
    (review, keep, saw): (&str, Keep, &Seen),
) -> Answer<Option<String>> {
    let chosen = on_table(session, wanted, |table| table.answered(review, keep, saw))?;
    written(session, chosen)
}

/// All of it or none: what one yes lets go is of one document.
pub(super) fn written(session: &Mutex<Session>, chosen: Chosen) -> Answer<Option<String>> {
    noted_down(&Looked::of(session), chosen.told)?;
    Ok(chosen.tells)
}

pub(super) fn noted_down(looked: &Looked, all: Vec<(Spotted, Told)>) -> Answer<()> {
    let failed = || Refusal::of("clashUnread");
    let machine = looked.machine().ok_or_else(failed)?;
    Book::change(&looked.home(), machine, |book| {
        for (one, told) in all {
            book.answer(one.spot(), told);
        }
    })
    .map_err(|_| failed())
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
