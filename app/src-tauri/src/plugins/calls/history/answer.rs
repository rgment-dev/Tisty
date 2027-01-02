use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use serde::Serialize;
use serde_json::{Value, json};
use tisty_core::api::documents::docs::{self, print_of_text};
use tisty_core::api::documents::history::{self, named};
use tisty_core::api::documents::policy;
use tisty_core::api::sharing::veiled::{Hides, Seal, veiled};
use tisty_core::api::syncing::agents;
use tisty_core::api::syncing::mirror::{Row, Thing as Laid, read_as, unsigned};
use tisty_core::model::DocId;
use tisty_plugin::bridge::LOCKED;
use tisty_plugin::calls::docs::LONGEST_BODY;
use tisty_plugin::calls::history::{
    Compared, HistoryCompare, HistoryGet, HistoryKeep, HistoryList, HistoryRestore, KeepWhen,
    VersionCard,
};
use tisty_plugin::calls::things::{MadeBy, Outcome, Settled, Thing, ThingRead};
use tisty_plugin::calls::{Fault, Listed, Refused, read};
use tisty_plugin::manifest::Root;
use tisty_plugin::placed::Places;

use super::compared::{Side, Told, differences};
use super::filed::{Coming, Filed};
use super::outside::{self, Named, Outside, Wants};
use super::{A_PAGE, DOCS, KEEP, READ, RESTORE};
use crate::answers::earlier;
use crate::answers::laying::held_alone;
use crate::plugins::Pass;
use crate::plugins::asking::agents::resolve::bolted;
use crate::plugins::asking::called::Called;
use crate::plugins::asking::changed::{Looked, asked_whole};
use crate::plugins::asking::reviews;
use crate::plugins::asking::versions::{Versions, said_then, thing};
use crate::plugins::asking::writing::{Ideas, opens_to_change, refused, stays_as_it_is};
use crate::plugins::kept::found::{caught_up, doc_named};
use crate::plugins::kept::hands;
use crate::plugins::kept::mirrors::here::{Ground, named as mirror_places};
use crate::plugins::kept::mirrors::list::Looked as Mirrors;
use crate::plugins::kept::mirrors::{clashes, comparing};
use crate::plugins::kept::placed;
use crate::plugins::kept::placed::standing::{on_this_computer, same};
use crate::plugins::kept::undo::as_seen;
use crate::plugins::kept::why::{failed, told};
use crate::viewing::Stirred;
use crate::{Session, held};

const NAMED_IN_A_MARK: usize = 40;

pub fn answer(asked: &Called<'_>) -> Result<Value, Fault> {
    use tauri::Manager;
    let session = asked.app.state::<Mutex<Session>>();
    let past = Past {
        session: &session,
        pass: asked.pass,
        stopped: asked.stopped,
        for_once: &|| placed::for_once(asked.app, asked.label, asked.pass.id()),
    };
    caught_up(&session)?;
    past.answered(asked.door.name, asked.args)
}

pub(super) struct Past<'a> {
    pub session: &'a Mutex<Session>,
    pub pass: &'a Pass,
    pub stopped: &'a dyn Fn() -> bool,
    pub for_once: &'a dyn Fn() -> Places,
}

fn named_in(of: &Thing) -> Result<(&str, Option<&str>), Fault> {
    match of {
        Thing::Doc {
            doc,
            entry: None,
            version,
        } => Ok((doc.as_str(), version.as_ref().map(|one| one.as_str()))),
        _ => Err(Refused::Unfit.into()),
    }
}

fn of_a_version(of: &Thing) -> Result<(&str, &str), Fault> {
    match named_in(of)? {
        (doc, Some(version)) => Ok((doc, version)),
        (_, None) => Err(Fault::invalid("of")),
    }
}

impl Past<'_> {
    pub fn answered(&self, name: &str, args: &Value) -> Result<Value, Fault> {
        match name {
            KEEP => said(&self.kept(&read(args)?)?),
            "history.list" => said(&self.listed(&read(args)?)?),
            "history.get" => said(&self.got(&read(args)?)?),
            "history.compare" => said(&self.compared(&read(args)?)?),
            RESTORE => said(&self.shown(&read(args)?)?),
            _ => Err(Refused::Unknown.into()),
        }
    }

    fn versions(&self) -> Versions<'_> {
        Versions {
            session: self.session,
            pass: self.pass,
            stopped: self.stopped,
        }
    }

    fn going(&self) -> Result<(), Fault> {
        self.versions().going()
    }

    fn kept(&self, asked: &HistoryKeep) -> Result<Settled, Fault> {
        if let Some(named) = outside::named(&asked.of) {
            // Tisty keeps one each time it writes over it, and nobody asks for the rest.
            if asked.when.0.unwrap_or(KeepWhen::Now) != KeepWhen::Now {
                return Err(Refused::Unfit.into());
            }
            let name = asked.name.0.as_ref().map(|name| name.as_str());
            if !self.pass.holds_whole(KEEP) {
                return Err(self.pass.lacks(KEEP).into());
            }
            let kept = |file: &Filed<'_>| file.keep(named.version, name);
            return Ok(done(self.outside(&named, Wants::Copies(KEEP), kept)?, None));
        }
        let (id, version) = named_in(&asked.of)?;
        let name = asked.name.0.as_ref().map(|name| as_seen(name.as_str()));
        if name.as_ref().is_some_and(|name| name.trim().is_empty()) {
            return Err(Fault::invalid("name"));
        }
        let name = name.as_deref();
        let each = match asked.when.0.unwrap_or(KeepWhen::Now) {
            KeepWhen::Now => None,
            _ if name.is_some() => return Err(Fault::invalid("name")),
            _ if version.is_some() => return Err(Fault::invalid("of")),
            when => Some(when == KeepWhen::Always),
        };
        let doc = self.versions().doc(id, KEEP)?;
        // Whether a version is there says what the document said, to who guesses it.
        if version.is_some() && !doc.knows {
            return Err(self.pass.lacks(READ).into());
        }
        let now = self.versions().says(&doc)?;
        let of = match version {
            Some(version) => Some(self.versions().version(&doc, version, &now)?),
            None => None,
        };
        let (data, by) = (doc.paths.data(), self.pass.id());
        let (session, alone) = held_alone(self.session).map_err(refused)?;
        self.going()?;
        let made = match each {
            Some(on) => {
                named::keep_each(&alone, data, &doc.file, by, on).map_err(failed)?;
                thing(&doc.file, None)?
            }
            None => {
                let ask = named::Asked {
                    by,
                    name,
                    version: of.as_ref().map(|(print, _)| print.as_str()),
                    at: jiff::Timestamp::now(),
                    room: named::ONE_WEIGHS_AT_MOST.saturating_sub(named::weighs(data, by)),
                    blind: !doc.knows,
                };
                match named::keep(&alone, data, &doc.file, &ask).map_err(failed)? {
                    named::Kept::As(print) => {
                        let kept = || said_then(data, &doc.file, &print);
                        let version = match doc.knows {
                            true => Some(doc.names.call(&kept().ok_or(Refused::Failed)?).version),
                            false => None,
                        };
                        thing(&doc.file, version.as_deref())?
                    }
                    named::Kept::NotHere => return Err(Refused::Missing.into()),
                    named::Kept::Full => return Err(Refused::Full.into()),
                }
            }
        };
        drop(session);
        Ok(done(made, None))
    }

    fn outside<T>(
        &self,
        named: &Named<'_>,
        wants: Wants,
        look: impl FnOnce(&Filed<'_>) -> Result<T, Fault>,
    ) -> Result<T, Fault> {
        self.going()?;
        self.places(|outside| outside.on(named, wants, look))
    }

    fn places<T>(&self, does: impl FnOnce(&Outside<'_>) -> Result<T, Fault>) -> Result<T, Fault> {
        let reaches = |permission: &str, file: &str| {
            let now = held(self.session);
            let reads = |kept| self.pass.reaches_doc(&now.state, kept, permission);
            if let Some(kept) = now.state.docs.values().find(|kept| kept.file == file) {
                return Some(reads(kept));
            }
            let mut trash = now.state.trash.values().map(|one| &one.kept);
            let kept = trash.find(|kept| kept.file == file)?;
            // A page is of the type of the one it hangs from, which may be in the trash too.
            let up = |id| {
                let thrown = now.state.trash.get(&id).map(|one| &one.kept);
                now.state.docs.get(&id).or(thrown).is_some_and(reads)
            };
            let open = self.pass.holds(LOCKED) || !bolted(&now.state, kept);
            Some(open && reads(kept) && kept.page_of.is_none_or(up))
        };
        let keeps = |place: &str, at: &Path| {
            let looked = Mirrors::of(self.session);
            let id = |one: &Laid<'_>| one.doc.parse::<DocId>().ok();
            let docs = mirrored(&looked, self.pass, (place, at), id).unwrap_or_default();
            let docs = docs.into_iter();
            docs.filter_map(|doc| Some(looked.state.docs.get(&doc)?.file.clone()))
                .collect()
        };
        let (private, mirrors) = {
            let now = held(self.session);
            (now.paths.private(), now.paths.mirrors())
        };
        does(&Outside {
            private: &private,
            mirrors: &mirrors,
            pass: self.pass,
            for_once: self.for_once,
            stopped: self.stopped,
            reaches: &reaches,
            keeps: &keeps,
        })
    }

    fn returning(&self, named: &Named<'_>, over: Option<&str>) -> Result<(Coming, Settled), Fault> {
        let version = named.version.ok_or_else(|| Fault::invalid("of"))?;
        self.going()?;
        let coming = self.places(|outside| outside.returning(named, version, over))?;
        let mut said = json!({ "place": named.place });
        if let Some(file) = named.file {
            said["file"] = json!(file);
        }
        let file = serde_json::from_value(said).map_err(|_| Refused::Failed)?;
        let settled = done(file, Some(coming.print.clone()));
        Ok((coming, settled))
    }

    fn listed(&self, asked: &HistoryList) -> Result<Listed<VersionCard>, Fault> {
        if let Some(named) = outside::named(&asked.of) {
            if named.version.is_some() {
                return Err(Fault::invalid("of"));
            }
            let after = asked.after.0.as_ref().map(|after| after.as_str());
            let all = self.outside(&named, Wants::Copies(READ), |file| file.listed(after))?;
            self.going()?;
            return Ok(all);
        }
        let (id, None) = named_in(&asked.of)? else {
            return Err(Fault::invalid("of"));
        };
        let after = match &asked.after.0 {
            Some(said) => Some(Mark::read(said.as_str()).ok_or_else(|| Fault::invalid("after"))?),
            None => None,
        };
        let doc = self.versions().doc(id, READ)?;
        let now = self.versions().says(&doc)?;
        let (log, of) =
            crate::answers::tasks::unheld_log(self.session, |now| earlier::asked(now, &doc.file))
                .map_err(told)?;
        let rows = earlier::listed(&of, &log, &doc.file, jiff::Timestamp::now()).map_err(told)?;
        let rows: BTreeMap<&str, &history::Row> =
            rows.iter().map(|one| (one.print.as_str(), one)).collect();
        let (me, says) = (self.pass.id(), doc.called_now(&now).version);
        let state = Arc::clone(&held(self.session).state);
        // Those that read the same once covered are told as one, and nothing of it tells how many or which they are.
        let mut all: BTreeMap<String, Grouped> = BTreeMap::new();
        for one in named::all(doc.paths.data(), &doc.file).map_err(failed)? {
            self.going()?;
            let Some(called) = doc.called(&one.print, &now) else {
                continue;
            };
            let own = one.keeps.iter().find(|keep| keep.by == *me).cloned();
            let by = rows.get(one.print.as_str()).filter(|_| !called.hides);
            let at = match called.hides {
                true => one.last(),
                false => one.at,
            };
            all.entry(called.version)
                .or_insert_with(|| Grouped {
                    at,
                    weighs: called.weighs,
                    by: by.map(|row| {
                        let wrote = (row.device.as_ref(), row.via.as_deref());
                        hands::wrote(&state, me, row.worded.as_ref(), wrote)
                    }),
                    own: None,
                })
                .joined(at, own);
        }
        let mut left: Vec<(String, Mark, Grouped)> = all
            .into_iter()
            .filter(|(version, one)| *version != says || one.own.is_some())
            .map(|(version, one)| {
                let mark = Mark::of(one.at, &version);
                (version, mark, one)
            })
            .filter(|(_, mark, _)| after.as_ref().is_none_or(|after| after.before(mark)))
            .collect();
        left.sort_by(|(_, a, _), (_, b, _)| {
            b.at.cmp(&a.at).then_with(|| a.version.cmp(&b.version))
        });
        let more = left.len() > A_PAGE;
        left.truncate(A_PAGE);
        let next = left
            .last()
            .filter(|_| more)
            .map(|(_, mark, _)| mark.to_string());
        let items = left.into_iter().map(|(version, _, one)| {
            Ok(VersionCard {
                of: thing(&doc.file, Some(&version))?,
                name: one.own.and_then(|keep| keep.name),
                at: one.at.to_string(),
                bytes: one.weighs,
                first: false,
                by: one.by,
            })
        });
        Ok(Listed {
            items: items.collect::<Result<_, Fault>>()?,
            next,
        })
    }

    fn got(&self, asked: &HistoryGet) -> Result<ThingRead, Fault> {
        if let Some(named) = outside::named(&asked.of) {
            let version = named.version.ok_or_else(|| Fault::invalid("of"))?;
            let from = from_in(asked.after.0.as_ref().map(|after| after.as_str()))?;
            let told = self.outside(&named, Wants::Copies(READ), |file| file.then(version))?;
            let (text, next) = part(&told.covered, from);
            return Ok(ThingRead {
                of: asked.of.clone(),
                text,
                veiled: told.veiled,
                print: told.print,
                next,
            });
        }
        let (id, version) = of_a_version(&asked.of)?;
        let from = from_in(asked.after.0.as_ref().map(|after| after.as_str()))?;
        let doc = self.versions().doc(id, READ)?;
        let then = self
            .versions()
            .past(&doc, version, &self.versions().says(&doc)?)?;
        let covered = veiled(&then, Hides::Known, &doc.names.key.seal(&doc.names.of));
        let (text, next) = part(&covered.text, from);
        Ok(ThingRead {
            of: thing(&doc.file, Some(version))?,
            text,
            print: version.to_owned(),
            veiled: u32::try_from(covered.found.len()).unwrap_or(u32::MAX),
            next,
        })
    }

    fn side(&self, of: &Thing) -> Result<Side, Fault> {
        if let Thing::Text { text } = of {
            return Ok(Side::Loose(text.as_str().to_owned()));
        }
        if let Thing::Review { review } = of
            && clashes::names(review.as_str())
        {
            let reads = |file: &str| self.versions().doc(file, DOCS).is_ok();
            let with = (&reads as &dyn Fn(&str) -> bool, self.stopped);
            let says = comparing::waiting(self.session, self.pass, review.as_str(), with)?;
            return Ok(Side::Brought(says));
        }
        if let Thing::Review { review } = of {
            let words = reviews::words(&held(self.session), self.pass, review.as_str())?;
            // It may be the plugin's own, so it is told apart from what is kept as a guess would be.
            let shown = veiled(&words, Hides::Known, &Seal::new([0; 32], ""));
            return Ok(Side::File(Told {
                covered: shown.text,
                veiled: u32::try_from(shown.found.len()).unwrap_or(u32::MAX),
                print: String::new(),
            }));
        }
        if let Some(named) = outside::named(of) {
            return Ok(Side::File(self.outside_now_or_then(&named)?.0));
        }
        let (id, version) = named_in(of)?;
        let needs = version.map_or(DOCS, |_| READ);
        if version.is_some() {
            self.pass.needs(READ)?;
        }
        let doc = self.versions().doc(id, needs)?;
        let now = self.versions().says(&doc)?;
        Ok(Side::Kept(match version {
            Some(version) => self.versions().past(&doc, version, &now)?,
            None => now,
        }))
    }

    /// What a file says now or said, and where it is.
    fn outside_now_or_then(&self, named: &Named<'_>) -> Result<(Told, PathBuf), Fault> {
        let wants = match named.version {
            Some(_) => Wants::Copies(READ),
            None => Wants::Now,
        };
        self.outside(named, wants, |file| {
            let told = match named.version {
                Some(version) => file.then(version),
                None => file.now(),
            };
            Ok((told?, file.at.to_owned()))
        })
    }

    /// A file next to the document that a mirror of the plugin keeps in it, without what the mirror puts there.
    fn file_of(&self, named: &Named<'_>, doc: &Thing) -> Result<(Side, Side), Fault> {
        let kept = self.side(doc)?;
        let (told, at) = self.outside_now_or_then(named)?;
        let (Side::Kept(words), Ok((file, _))) = (&kept, named_in(doc)) else {
            return Ok((Side::File(told), kept));
        };
        let looked = Mirrors::of(self.session);
        let id = doc_named(&looked.state, file).map(|kept| kept.id.to_string());
        let brought = |one: &Laid<'_>| {
            let its = id.as_deref() == Some(one.doc);
            its.then(|| read_as(one, Some(words), &told.covered))?
        };
        let all = mirrored(&looked, self.pass, (named.place, &at), brought);
        let side = match all.and_then(|all| all.into_iter().next()) {
            Some(says) => Side::Brought(says),
            None => Side::File(told),
        };
        Ok((side, kept))
    }

    fn compared(&self, asked: &HistoryCompare) -> Result<Compared, Fault> {
        let from = from_in(asked.after.0.as_ref().map(|after| after.as_str()))?;
        let (was, now) = match (outside::named(&asked.was), outside::named(&asked.now)) {
            (Some(named), None) => self.file_of(&named, &asked.now)?,
            (None, Some(named)) => {
                let (now, was) = self.file_of(&named, &asked.was)?;
                (was, now)
            }
            _ => (self.side(&asked.was)?, self.side(&asked.now)?),
        };
        self.going()?;
        differences(was, now, from)
    }

    fn shown(&self, asked: &HistoryRestore) -> Result<Shown, Fault> {
        if let Some(named) = outside::named(&asked.of) {
            let (coming, said) = self.returning(&named, None)?;
            if coming.was.as_ref() == Some(&coming.will) {
                return Ok(Shown::Settled { said });
            }
            let sides = (coming.was.as_deref(), Some(coming.will.as_slice()));
            let looked = asked_whole(&coming.over(), RESTORES, &coming.at, None, sides);
            return Ok(Shown::Asks {
                looked: looked.with_veils(),
                for_assistants: false,
            });
        }
        let (id, version) = of_a_version(&asked.of)?;
        let doc = self.versions().doc(id, RESTORE)?;
        let now = self.versions().says(&doc)?;
        let then = self.versions().past(&doc, version, &now)?;
        let print = doc.reads.then(|| print_of_text(&now));
        let mut session = held(self.session);
        let coming = match earlier::returning(&mut session, &doc.file, &then) {
            Err(why) if why.code == "versionSame" => {
                let said = done(thing(&doc.file, None)?, print);
                return Ok(Shown::Settled { said });
            }
            coming => coming.map_err(refused)?,
        };
        self.may_change(&session, &doc.file, &coming)?;
        let for_assistants = agents::claimed(&coming.will);
        drop(session);
        self.going()?;
        let sides = (Some(coming.now.as_bytes()), Some(coming.will.as_bytes()));
        let over = print_of_text(&coming.now);
        let looked = asked_whole(&over, RETURNS, Path::new(""), doc.title, sides);
        Ok(Shown::Asks {
            looked,
            for_assistants,
        })
    }

    // As docs.update judges it, but for the folder of assistants, which opens to whoever the person let into that very one.
    fn may_change(
        &self,
        now: &Session,
        file: &str,
        coming: &earlier::Returning,
    ) -> Result<(), Fault> {
        let kept = doc_named(&now.state, file).ok_or(Refused::Missing)?;
        let lets = || self.pass.holds_root(RESTORE, Root::Agents);
        let opened = opens_to_change(now, &lets, kept)?;
        let class = policy::class_held(&now.paths.docs(), &now.state, kept);
        let sides = (coming.now.as_str(), coming.will.as_str());
        stays_as_it_is(opened, class, sides, Ideas::AsTheyAre)
    }

    /// `over` names what the document said when the person was shown the change, and nothing is written over anything else.
    pub fn restored(&self, asked: &HistoryRestore, over: &str) -> Result<Restored, Fault> {
        if let Some(named) = outside::named(&asked.of) {
            let (_, settled) = self.returning(&named, Some(over))?;
            return Ok((settled, None));
        }
        self.pass.needs(RESTORE)?;
        let (id, version) = of_a_version(&asked.of)?;
        let doc = self.versions().doc(id, RESTORE)?;
        let (_, then) = self
            .versions()
            .version(&doc, version, &self.versions().says(&doc)?)?;
        self.going()?;
        let mut session = held(self.session);
        let coming = earlier::returning(&mut session, &doc.file, &then).map_err(refused)?;
        self.may_change(&session, &doc.file, &coming)?;
        if print_of_text(&coming.now) != over {
            return Err(Refused::Changed.into());
        }
        let was = coming.now.clone();
        earlier::returned(&mut session, &doc.file, coming, |writer| writer.always())
            .map_err(refused)?;
        let whole = docs::read(&doc.paths.docs(), &doc.file).map_err(failed)?;
        let print = doc.reads.then(|| print_of_text(&whole));
        let settled = done(thing(&doc.file, None)?, print);
        Ok((settled, Some(Stirred::of(&doc.file, &was, &whole))))
    }
}

const RETURNS: &str = "returns";
const RESTORES: &str = "restores";

/// What was done, and the document it changed when it was one.
pub(super) type Restored = (Settled, Option<Stirred>);

/// What the window is given of a version to go back to. Nothing of it reaches the plugin.
#[derive(Debug, Serialize)]
#[serde(untagged)]
enum Shown {
    Asks {
        #[serde(flatten)]
        looked: Looked,
        /// An assistant reads it, and the yes lets it read these words too.
        #[serde(rename = "forAssistants", skip_serializing_if = "std::ops::Not::not")]
        for_assistants: bool,
    },
    Settled {
        said: Settled,
    },
}

fn said<T: Serialize>(value: &T) -> Result<Value, Fault> {
    Ok(tisty_plugin::calls::json(value)?)
}

fn done(made: Thing, print: Option<String>) -> Settled {
    Settled {
        answer: Outcome::Done,
        things: vec![made],
        print,
        review: None,
    }
}

/// What `take` makes of each that the mirrors of that plugin keep in that file now. One its mirror left there is no longer
/// kept.
fn mirrored<T>(
    looked: &Mirrors,
    pass: &Pass,
    (place, at): (&str, &Path),
    take: impl Fn(&Laid<'_>) -> Option<T>,
) -> Option<Vec<T>> {
    let (book, by) = (looked.book().ok()?, pass.whose());
    let its = |from: &str| unsigned(from).is_some_and(|(one, _, of)| one == by && of == place);
    let there = |row: &&Row| same(&row.at, at) && its(&row.from);
    let rows: Vec<&Row> = book.rows().filter(there).collect();
    if rows.is_empty() {
        return None;
    }
    on_this_computer(|on| {
        let ground = Ground::asked_by(on, &looked.paths, (pass, &[]), mirror_places(&looked.state));
        let laid = ground.laid(&looked.state, &looked.here, &book);
        let goes = |row: &Row| {
            let mut due = laid.due.iter().map(|one| one.thing());
            let its = |one: &Laid<'_>| one.doc == row.doc && one.from == row.from;
            take(&due.find(|one| its(one) && same(&one.at, &row.at))?)
        };
        rows.into_iter().filter_map(goes).collect()
    })
}

/// The versions of a document that a plugin is told of as one.
struct Grouped {
    at: jiff::Timestamp,
    weighs: u64,
    by: Option<MadeBy>,
    /// What it asked for of any of them, before all with a name.
    own: Option<named::Keep>,
}

impl Grouped {
    fn joined(&mut self, at: jiff::Timestamp, own: Option<named::Keep>) {
        self.at = self.at.max(at);
        let order = |keep: &named::Keep| (keep.name.is_some(), keep.at);
        self.own = self.own.take().into_iter().chain(own).max_by_key(order);
    }
}

/// Where a page ended, by when and which, so it holds though that version is gone by the next.
struct Mark {
    at: i128,
    version: String,
}

impl Mark {
    fn of(at: jiff::Timestamp, version: &str) -> Self {
        Self {
            at: at.as_nanosecond(),
            version: version.chars().take(NAMED_IN_A_MARK).collect(),
        }
    }

    fn read(said: &str) -> Option<Self> {
        let (at, version) = said.split_once('.')?;
        Some(Self {
            at: at.parse().ok()?,
            version: version.to_owned(),
        })
    }

    fn before(&self, one: &Self) -> bool {
        one.at < self.at || one.at == self.at && one.version > self.version
    }
}

impl std::fmt::Display for Mark {
    fn fmt(&self, to: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(to, "{}.{}", self.at, self.version)
    }
}

fn from_in(after: Option<&str>) -> Result<usize, Fault> {
    let digits = |said: &&str| said.bytes().all(|one| one.is_ascii_digit());
    match after {
        None => Ok(0),
        Some(said) => Some(said)
            .filter(digits)
            .and_then(|said| said.parse().ok())
            .ok_or_else(|| Fault::invalid("after")),
    }
}

fn part(whole: &str, from: usize) -> (String, Option<String>) {
    let mut left = whole.chars().skip(from);
    let text: String = left.by_ref().take(LONGEST_BODY).collect();
    let next = left.next().map(|_| (from + LONGEST_BODY).to_string());
    (text, next)
}

#[cfg(test)]
#[path = "answer_test.rs"]
pub(crate) mod tests;
