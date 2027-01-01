use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::Mutex;

use serde::Serialize;
use serde_json::{Value, json};
use tisty_core::Paths;
use tisty_core::api::documents::docs::{self, print_of_text};
use tisty_core::api::documents::history::{self, Side as LineSide, named};
use tisty_core::api::documents::policy;
use tisty_core::api::links::brainstorm;
use tisty_core::api::mcp::agent::{from_a_plugin, veiled_text, veils_in};
use tisty_core::api::sharing::veiled::{Hides, Seal, VeilKey, holds_a_mark, unnumbered, veiled};
use tisty_core::api::syncing::agents;
use tisty_core::api::syncing::mirror::{Row, unsigned};
use tisty_core::model::{DocId, Kept};
use tisty_core::witness::{self, Fact, channel};
use tisty_markdown::front;
use tisty_plugin::bridge::{holds, holds_whole, unlocks};
use tisty_plugin::calls::docs::LONGEST_BODY;
use tisty_plugin::calls::history::{
    Compared, Difference, HistoryCompare, HistoryGet, HistoryKeep, HistoryList, HistoryRestore,
    KeepWhen, LineChange, VersionCard,
};
use tisty_plugin::calls::things::{MadeBy, Maker, Outcome, Settled, Thing, ThingRead};
use tisty_plugin::calls::{Fault, Listed, Refused, read};
use tisty_plugin::placed::Places;
use tisty_plugin::record::Installed;

use self::filed::{Coming, Filed};
use self::outside::{Named, Outside, Wants};
use super::mirror::here::{Ground, named as mirror_places};
use super::mirror::list::Looked as Mirrors;
use super::{Asked, reached, reviews};
use crate::answers::earlier;
use crate::answers::laying::held_alone;
use crate::answers::papers::still_coming;
use crate::plugin_bridge::lacks;
use crate::plugin_bridge::words::kinds as kinds_in;
use crate::plugin_docs::{Ideas, open_to_change, refused, stays_as_it_is};
use crate::plugins::asking::agents::resolve::bolted;
use crate::plugins::asking::changed::{Looked, asked_whole};
use crate::plugins::door::reach::doc_reached;
use crate::plugins::kept::approved::Approved;
use crate::plugins::kept::found::caught_up;
use crate::plugins::kept::found::doc_named;
use crate::plugins::kept::hands::hand_named;
use crate::plugins::kept::placed;
use crate::plugins::kept::placed::standing::{on_this_computer, same};
use crate::plugins::kept::synced::whose;
use crate::plugins::kept::undo::as_seen;
use crate::plugins::kept::why::{failed, told};
use crate::to_window::wrote_in;
use crate::viewing::Stirred;
use crate::{Session, held};

mod filed;
mod outside;

pub(super) const READ: &str = "history.read";
const KEEP: &str = "history.keep";
const RESTORE: &str = "history.restore";
const DOCS: &str = "docs.read";
const PRIVATE: &str = "docs.private";

const A_PAGE: usize = 50;
const NAMED_IN_A_MARK: usize = 40;

pub fn answer(asked: &Asked<'_>) -> Result<Value, Fault> {
    use tauri::Manager;
    let session = asked.app.state::<Mutex<Session>>();
    let past = Past {
        session: &session,
        record: asked.record,
        stopped: asked.stopped,
        for_once: &|| placed::for_once(asked.app, asked.label, &asked.record.id),
    };
    caught_up(&session)?;
    past.answered(asked.door.name, asked.args)
}

struct Past<'a> {
    session: &'a Mutex<Session>,
    record: &'a Installed,
    stopped: &'a dyn Fn() -> bool,
    for_once: &'a dyn Fn() -> Places,
}

/// What a document said by that print, as the plugin may ask for it to compare, with what that is: the document while it
/// still says so, or the version that did.
pub(super) fn named_then(
    session: &Mutex<Session>,
    record: &Installed,
    (file, print): (&str, &str),
) -> Option<(Thing, String)> {
    let past = Past {
        session,
        record,
        stopped: &|| false,
        for_once: &Places::default,
    };
    if let Ok(doc) = past.doc(file, DOCS) {
        let now = past.says(&doc).ok()?;
        if print_of_text(&now) == print {
            return Some((thing(file, None).ok()?, now));
        }
    }
    if !holds(record, READ) {
        return None;
    }
    let doc = past.doc(file, READ).ok()?;
    let now = past.says(&doc).ok()?;
    let version = doc.called(print, &now)?.version;
    let then = past.past(&doc, &version, &now).ok()?;
    Some((thing(file, Some(&version)).ok()?, then))
}

/// Its plugin is gone: what it named stays, and the rest it had kept goes with it.
pub fn left(paths: &Paths, id: &str) {
    told_of(named::disowned(&paths.docs(), paths.data(), id));
}

/// What it may do changed: nothing more is kept for it on each change of a document it no longer keeps versions of.
pub fn heard(session: &Mutex<Session>, record: &Installed) {
    let (paths, reached) = {
        let now = held(session);
        let all = match holds(record, KEEP) {
            true => named::asked_each(now.paths.data(), &record.id),
            false => Vec::new(),
        };
        let reaches = |id: &String| {
            doc_named(&now.state, id).is_some_and(|kept| reached(&now, record, kept, KEEP))
        };
        let reached: BTreeSet<String> = all.into_iter().filter(reaches).collect();
        (now.paths.clone(), reached)
    };
    let still = |id: &str| reached.contains(id);
    told_of(named::stopped(
        &paths.docs(),
        paths.data(),
        &record.id,
        still,
    ));
}

fn told_of(done: tisty_core::Result<()>) {
    if let Err(why) = done {
        witness::warn(
            channel::STORE,
            "what a plugin had kept in the history could not be settled",
            &[("why", Fact::Why(why.to_string()))],
        );
    }
}

/// Whether it hung from something kept apart, or out of the plugin's reach: a version may be from then and not say so.
fn strayed(now: &Session, record: &Installed, kept: &Kept, permission: &str) -> bool {
    let state = &now.state;
    kept.hung_from.iter().any(|id| {
        let Some(up) = state.docs.get(id) else {
            return true;
        };
        let was_a_diary =
            state.policies.books.contains(id) && policy::class_unread(state, up) != policy::DIARY;
        was_a_diary || kept.page_of != Some(*id) && !reached(now, record, up, permission)
    })
}

pub(super) struct Doc {
    file: String,
    title: Option<String>,
    paths: Paths,
    strayed: bool,
    /// Whether it may read what it says now.
    reads: bool,
    /// Whether it may read it now or as it was. Without it, it is told nothing that depends on what it says.
    knows: bool,
    names: Names,
}

/// How a plugin names what a document said: by its print, or by what is left in sight of it when something is covered.
/// Named by its print then, a plugin that knows the rest would try one secret after another.
struct Names {
    key: VeilKey,
    of: String,
}

/// Words as a plugin is told of them.
pub(super) struct Called {
    pub version: String,
    /// What it weighs, with what is covered as short as its mark.
    weighs: u64,
    pub hides: bool,
}

impl Doc {
    pub(super) fn of(
        now: &Session,
        record: &Installed,
        kept: &Kept,
        permission: &str,
    ) -> Result<Self, Fault> {
        let reads = doc_reached(&now.state, record, kept);
        Ok(Self {
            file: kept.file.clone(),
            title: kept.title.clone(),
            paths: now.paths.clone(),
            strayed: strayed(now, record, kept, permission),
            reads,
            knows: reads || reached(now, record, kept, READ),
            names: Names {
                key: VeilKey::here(&now.paths.private()).map_err(|_| Refused::Failed)?,
                of: format!("{}\0{}", record.id, kept.file),
            },
        })
    }

    /// What a version is called, or `None` when it is not kept or was of something the plugin may not read.
    pub(super) fn called(&self, print: &str, now: &str) -> Option<Called> {
        seen(self, print, now).map(|then| self.names.call(&then))
    }

    /// What it says now is called so, kept or not.
    pub(super) fn called_now(&self, now: &str) -> Called {
        self.names.call(now)
    }
}

impl Names {
    fn call(&self, text: &str) -> Called {
        let shown = veiled(text, Hides::Known, &self.key.seal(&self.of));
        let hides = !shown.found.is_empty();
        Called {
            version: match hides {
                true => self.key.print(&self.of, unnumbered(&shown.text).as_bytes()),
                false => print_of_text(text),
            },
            weighs: match hides {
                true => shown.text.len() as u64,
                false => text.len() as u64,
            },
            hides,
        }
    }
}

fn thing(file: &str, version: Option<&str>) -> Result<Thing, Fault> {
    let said = match version {
        Some(version) => json!({ "doc": file, "version": version }),
        None => json!({ "doc": file }),
    };
    serde_json::from_value(said).map_err(|_| Refused::Failed.into())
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

/// Whether a version says it is of a type its document no longer says: it was kept apart then.
fn apart(version: &str, now: &str) -> bool {
    let had = kinds_in(version);
    let has = kinds_in(now);
    front::diary(version) && !front::diary(now)
        || front::brainstorm(version) && !front::brainstorm(now)
        || brainstorm::ideas(version) > 0 && brainstorm::ideas(now) == 0
        || had.iter().any(|kind| !has.contains(kind))
}

impl Past<'_> {
    fn answered(&self, name: &str, args: &Value) -> Result<Value, Fault> {
        match name {
            KEEP => said(&self.kept(&read(args)?)?),
            "history.list" => said(&self.listed(&read(args)?)?),
            "history.get" => said(&self.got(&read(args)?)?),
            "history.compare" => said(&self.compared(&read(args)?)?),
            RESTORE => said(&self.shown(&read(args)?)?),
            _ => Err(Refused::Unknown.into()),
        }
    }

    fn going(&self) -> Result<(), Fault> {
        match (self.stopped)() {
            true => Err(Refused::Cancelled.into()),
            false => Ok(()),
        }
    }

    fn doc(&self, id: &str, permission: &str) -> Result<Doc, Fault> {
        let holds_any = |all: &[&str]| all.iter().any(|one| holds(self.record, one));
        if permission == DOCS && !holds_any(&[DOCS, PRIVATE]) {
            return Err(lacks::of(self.record, DOCS).into());
        }
        let now = held(self.session);
        let kept = doc_named(&now.state, id)
            .filter(|kept| reached(&now, self.record, kept, permission))
            .ok_or(Refused::Missing)?;
        Doc::of(&now, self.record, kept, permission)
    }

    fn says(&self, doc: &Doc) -> Result<String, Fault> {
        let coming = || still_coming(self.session, &doc.file);
        tisty_session::reading::doc(&doc.paths.docs(), &doc.file, coming).map_err(told)
    }

    /// The print of the version a plugin names so, and what it says.
    fn version(&self, doc: &Doc, version: &str, now: &str) -> Result<(String, String), Fault> {
        let is = |then: &String| doc.names.call(then).version == version;
        if let Some(then) = seen(doc, version, now).filter(is) {
            return Ok((version.to_owned(), then));
        }
        let mut all = named::all(doc.paths.data(), &doc.file).map_err(failed)?;
        all.sort_by_key(|one| std::cmp::Reverse(one.last()));
        for one in all {
            self.going()?;
            if let Some(then) = seen(doc, &one.print, now).filter(is) {
                return Ok((one.print, then));
            }
        }
        Err(Refused::Missing.into())
    }

    fn kept(&self, asked: &HistoryKeep) -> Result<Settled, Fault> {
        if let Some(named) = outside::named(&asked.of) {
            // Tisty keeps one each time it writes over it, and nobody asks for the rest.
            if asked.when.0.unwrap_or(KeepWhen::Now) != KeepWhen::Now {
                return Err(Refused::Unfit.into());
            }
            let name = asked.name.0.as_ref().map(|name| name.as_str());
            if !holds_whole(self.record, KEEP) {
                return Err(lacks::of(self.record, KEEP).into());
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
        let doc = self.doc(id, KEEP)?;
        // Whether a version is there says what the document said, to who guesses it.
        if version.is_some() && !doc.knows {
            return Err(lacks::of(self.record, READ).into());
        }
        let now = self.says(&doc)?;
        let of = match version {
            Some(version) => Some(self.version(&doc, version, &now)?),
            None => None,
        };
        let (data, by) = (doc.paths.data(), self.record.id.as_str());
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
            let reads = |kept| reached(&now, self.record, kept, permission);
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
            let open = unlocks(self.record) || !bolted(&now.state, kept);
            Some(open && reads(kept) && kept.page_of.is_none_or(up))
        };
        let keeps = |place: &str, at: &Path| {
            let looked = Mirrors::of(self.session);
            let docs = mirrored(&looked, self.record, place, at).unwrap_or_default();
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
            record: self.record,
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
        let doc = self.doc(id, READ)?;
        let now = self.says(&doc)?;
        let (log, of) =
            crate::answers::tasks::unheld_log(self.session, |now| earlier::asked(now, &doc.file))
                .map_err(told)?;
        let rows = earlier::listed(&of, &log, &doc.file, jiff::Timestamp::now()).map_err(told)?;
        let rows: BTreeMap<&str, &history::Row> =
            rows.iter().map(|one| (one.print.as_str(), one)).collect();
        let (me, says) = (&self.record.id, doc.called_now(&now).version);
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
                    by: by.map(|row| made_by(row)),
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

    /// The same, but for the one that says what the document says now: who may not read that is told of it only if it
    /// kept it and sees the history, as the list tells it.
    fn past(&self, doc: &Doc, version: &str, now: &str) -> Result<String, Fault> {
        let (_, then) = self.version(doc, version, now)?;
        if doc.reads || doc.names.call(now).version != version {
            return Ok(then);
        }
        let own = |one: &named::Listed| {
            one.keeps.iter().any(|keep| keep.by == self.record.id)
                && seen(doc, &one.print, now)
                    .is_some_and(|then| doc.names.call(&then).version == version)
        };
        let all = named::all(doc.paths.data(), &doc.file).map_err(failed)?;
        match doc.knows && all.iter().any(own) {
            true => Ok(then),
            false => Err(Refused::Missing.into()),
        }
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
        let doc = self.doc(id, READ)?;
        let then = self.past(&doc, version, &self.says(&doc)?)?;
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
        if let Thing::Review { review } = of {
            let words = reviews::words(&held(self.session), self.record, review.as_str())?;
            // It may be the plugin's own, so it is told apart from what is kept as a guess would be.
            let shown = veiled(&words, Hides::Known, &Seal::new([0; 32], ""));
            return Ok(Side::File(Told {
                covered: shown.text,
                veiled: u32::try_from(shown.found.len()).unwrap_or(u32::MAX),
                print: String::new(),
            }));
        }
        if let Some(named) = outside::named(of) {
            let told = match named.version {
                Some(version) => {
                    self.outside(&named, Wants::Copies(READ), |file| file.then(version))
                }
                None => self.outside(&named, Wants::Now, |file| file.now()),
            };
            return Ok(Side::File(told?));
        }
        let (id, version) = named_in(of)?;
        let needs = version.map_or(DOCS, |_| READ);
        if version.is_some() && !holds(self.record, READ) {
            return Err(lacks::of(self.record, READ).into());
        }
        let doc = self.doc(id, needs)?;
        let now = self.says(&doc)?;
        Ok(Side::Kept(match version {
            Some(version) => self.past(&doc, version, &now)?,
            None => now,
        }))
    }

    fn compared(&self, asked: &HistoryCompare) -> Result<Compared, Fault> {
        let from = from_in(asked.after.0.as_ref().map(|after| after.as_str()))?;
        let (was, now) = (self.side(&asked.was)?, self.side(&asked.now)?);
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
        let doc = self.doc(id, RESTORE)?;
        let now = self.says(&doc)?;
        let then = self.past(&doc, version, &now)?;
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
        let opened = open_to_change(now, Some((self.record, RESTORE)), kept)?;
        let class = policy::class_held(&now.paths.docs(), &now.state, kept);
        let sides = (coming.now.as_str(), coming.will.as_str());
        stays_as_it_is(opened, class, sides, Ideas::AsTheyAre)
    }

    /// `over` names what the document said when the person was shown the change, and nothing is written over anything else.
    fn restored(&self, asked: &HistoryRestore, over: &str) -> Result<Restored, Fault> {
        if let Some(named) = outside::named(&asked.of) {
            let (_, settled) = self.returning(&named, Some(over))?;
            return Ok((settled, None));
        }
        if !holds(self.record, RESTORE) {
            return Err(lacks::of(self.record, RESTORE).into());
        }
        let (id, version) = of_a_version(&asked.of)?;
        let doc = self.doc(id, RESTORE)?;
        let (_, then) = self.version(&doc, version, &self.says(&doc)?)?;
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
type Restored = (Settled, Option<Stirred>);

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

/// The documents the mirrors of that plugin keep in that file now. One its mirror left there is no longer kept.
fn mirrored(looked: &Mirrors, record: &Installed, place: &str, at: &Path) -> Option<Vec<DocId>> {
    let (book, by) = (looked.book().ok()?, whose(record));
    let its = |from: &str| unsigned(from).is_some_and(|(one, _, of)| one == by && of == place);
    let there = |row: &&Row| same(&row.at, at) && its(&row.from);
    let rows: Vec<&Row> = book.rows().filter(there).collect();
    if rows.is_empty() {
        return None;
    }
    let records = [record.clone()];
    on_this_computer(|on| {
        let ground = Ground::of(on, &looked.paths, &records, mirror_places(&looked.state));
        let laid = ground.laid(&looked.state, &looked.here, &book);
        let goes = |row: &&Row| {
            let mut due = laid.due.iter().map(|one| one.thing());
            due.any(|one| one.doc == row.doc && one.from == row.from && same(&one.at, &row.at))
        };
        let kept = rows.into_iter().filter(goes);
        kept.filter_map(|row| row.doc.parse().ok()).collect()
    })
}

fn seen(doc: &Doc, print: &str, now: &str) -> Option<String> {
    said_then(doc.paths.data(), &doc.file, print).filter(|then| !doc.strayed && !apart(then, now))
}

fn said_then(data: &Path, file: &str, print: &str) -> Option<String> {
    String::from_utf8(named::read(data, file, print)?).ok()
}

fn made_by(row: &history::Row) -> MadeBy {
    let kind = match row.via.as_deref() {
        Some(via) if from_a_plugin(via) => Maker::Plugin,
        Some(_) => Maker::Agent,
        None => Maker::Person,
    };
    MadeBy {
        kind,
        name: row.via.as_deref().map(hand_named),
    }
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

/// What is compared: something Tisty keeps, words the plugin brought, or a file outside or a proposal.
enum Side {
    Kept(String),
    Loose(String),
    File(Told),
}

/// What a file outside says, or said, with every password and key under a mark.
#[derive(Debug)]
struct Told {
    covered: String,
    /// How many marks it has.
    veiled: u32,
    /// Names what it says, and nobody works out from it what is covered.
    print: String,
}

/// Some covered words, with which of their lines are. The marks go by their place, so without their number one more of
/// them leaves the lines after it as they were.
fn without_numbers(text: &str) -> (String, BTreeMap<String, String>) {
    let marked = text.lines().filter(|line| holds_a_mark(line));
    let veils = marked.map(unnumbered).map(|one| (one.clone(), one));
    (unnumbered(text), veils.collect())
}

/// What a document says or said, with what it hides covered before it is told apart from anything: a line that moves for
/// what is under its mark would say whether it was guessed. Next to a file outside, it is covered as the file is.
fn as_covered(kept: &str, outside: bool) -> (String, BTreeMap<String, String>) {
    let first = match outside {
        true => veiled(kept, Hides::Known, &Seal::new([0; 32], "")).text,
        false => kept.to_owned(),
    };
    let (text, mut veils) = without_numbers(&first);
    let more = veils_in(&text).into_values();
    veils.extend(more.map(|one| (one.clone(), one)));
    (veiled_text(&text), veils)
}

fn differences(was: Side, now: Side, from: usize) -> Result<Compared, Fault> {
    let (was, now, veils) = match (was, now) {
        (Side::Loose(was), Side::Loose(now)) => (was, now, BTreeMap::new()),
        (was, now) => {
            let outside = [&was, &now].iter().any(|one| matches!(one, Side::File(_)));
            let side = |one| match one {
                Side::Kept(kept) => as_covered(&kept, outside),
                Side::File(told) => without_numbers(&told.covered),
                Side::Loose(text) => (unnumbered(&text), BTreeMap::new()),
            };
            let ((was, mut veils), (now, more)) = (side(was), side(now));
            veils.extend(more);
            (was, now, veils)
        }
    };
    let lines = history::by_lines(was.as_bytes(), now.as_bytes());
    let mut out = Compared {
        items: Vec::new(),
        endings: lines.untold,
        cut: lines.cut,
        veiled: 0,
        next: None,
    };
    let (mut at_was, mut at_now, mut room) = (0_u32, 0_u32, LONGEST_BODY);
    for (at, line) in lines.lines.iter().enumerate() {
        let change = match line.side {
            LineSide::Same => LineChange::Same,
            LineSide::Gone => LineChange::Removed,
            LineSide::Came => LineChange::Added,
        };
        let gap = lines.left_out.filter(|gap| gap.after == at);
        if let Some(gap) = gap {
            at_was += u32::try_from(gap.gone).unwrap_or(u32::MAX);
            at_now += u32::try_from(gap.came).unwrap_or(u32::MAX);
        }
        at_was += u32::from(change != LineChange::Added);
        at_now += u32::from(change != LineChange::Removed);
        if at < from {
            continue;
        }
        let veil = veils.get(&line.text);
        let text = veil.unwrap_or(&line.text);
        let long = text.chars().count() + 1;
        if long > LONGEST_BODY {
            return Err(Refused::TooBig.into());
        }
        if long > room {
            out.next = Some(at.to_string());
            break;
        }
        room -= long;
        out.veiled += u32::from(veil.is_some());
        let run = out.items.last_mut();
        match run.filter(|run| run.change == change && gap.is_none()) {
            Some(run) => {
                run.text.push('\n');
                run.text.push_str(text);
            }
            None => out.items.push(Difference {
                change,
                text: text.clone(),
                was: (change != LineChange::Added).then_some(at_was),
                now: (change != LineChange::Removed).then_some(at_now),
            }),
        }
    }
    Ok(out)
}

/// Whether it may ask to go back on that document, so Tisty may show its versions to the person.
fn returns(now: &Session, record: &Installed, doc: &str) -> bool {
    doc_named(&now.state, doc).is_some_and(|kept| reached(now, record, kept, RESTORE))
}

/// Told to the window alone, which opens the versions or not and says neither to the plugin.
#[tauri::command(async)]
pub fn plugin_history_returns(
    session: tauri::State<'_, Mutex<Session>>,
    approved: tauri::State<'_, Approved>,
    id: String,
    doc: String,
) -> bool {
    let known = approved.record(&id).filter(|_| caught_up(&session).is_ok());
    known.is_some_and(|record| returns(&held(&session), &record, &doc))
}

/// The person said yes to the version they were shown: it is judged again, and a document that moved refuses.
#[tauri::command]
pub async fn plugin_history_yes(
    window: tauri::WebviewWindow,
    approved: tauri::State<'_, Approved>,
    id: String,
    args: Value,
    over: String,
) -> crate::Answer<Settled> {
    use tauri::Manager;
    crate::plugins::kept::from_window::only(&window, "main")?;
    let app = window.app_handle().clone();
    let record = approved
        .record(&id)
        .ok_or_else(|| crate::Refusal::of("gone"))?;
    crate::elsewhere(move || {
        let _asked = crate::UNFINISHED.after();
        let session = app.state::<Mutex<Session>>();
        let past = Past {
            session: &session,
            record: &record,
            stopped: &|| app.state::<Approved>().record(&id).as_ref() != Some(&record),
            for_once: &Places::default,
        };
        let (settled, stirred) = caught_up(&session)
            .and_then(|()| past.restored(&read(&args)?, &over))
            .map_err(|fault| fault.why)?;
        if let Some(stirred) = stirred {
            wrote_in(&app, stirred);
        }
        Ok(settled)
    })
    .await?
    .map_err(|why| crate::Refusal::of(crate::plugin_bridge::undone(why)))
}

#[cfg(test)]
#[path = "history_test.rs"]
pub(crate) mod tests;
