use std::sync::Mutex;

use serde_json::Value;
use tisty_core::api::documents::entries::{self, At, By, Known, New, Placed, Unplaced};
use tisty_core::api::documents::{docs, policy};
use tisty_core::api::links::brainstorm;
use tisty_core::event::Idea;
use tisty_core::model::Kept;
use tisty_plugin::bridge::{ADD, Method, holds};
use tisty_plugin::calls::docs::{DocsAddEntry, DocsMoveEntry, EntryGoes, EntryMoved, EntryNow};
use tisty_plugin::calls::filing::{DocsRemoveEntries, EntryRead};
use tisty_plugin::calls::{Change as Put, Fault, read};
use tisty_plugin::record::Installed;

use super::entries::{Of, named, names_by_id, placed};
use super::{Asked, Hand, Ideas, Keeps, PERMISSION, Refused, Written, body, refused, shown_as};
use crate::answers::agent_rewrite;
use crate::answers::laying::held_alone;
use crate::plugin_bridge::{admitted, caught_up, doc_named, doc_within, json};
use crate::viewing::Stirred;
use crate::{Answer, Refusal, Session};

/// Which permission a call that only adds is judged by: the one to add where it reaches, or the one to write.
pub(super) fn opens(
    session: &Mutex<Session>,
    record: &Installed,
    method: Method,
    args: &Value,
) -> &'static str {
    let named = |key: &str| args.get(key).and_then(Value::as_str);
    let adds = matches!(method, Method::DocsAppend | Method::DocsAddEntry) && holds(record, ADD);
    if !adds {
        return PERMISSION;
    }
    let now = crate::held(session);
    let doc = named("id").or_else(|| named("doc"));
    let reached = match (doc, named("kind")) {
        (Some(doc), _) => {
            doc_named(&now.state, doc).is_some_and(|kept| doc_within(&now.state, record, kept, ADD))
        }
        (None, Some(kind)) => {
            let within = |one: &str| super::class_within(&now.state, record, kind, one);
            within(ADD) && !within(PERMISSION)
        }
        _ => false,
    };
    match reached {
        true => ADD,
        false => PERMISSION,
    }
}

pub(super) enum Into<'a> {
    Kind(&'a str),
    Doc(&'a str),
}

pub(super) enum Way<'a> {
    Heading(&'a str),
    Entry(&'a str),
}

/// One made for 1.0 that leaves out both is told the one it was told of.
pub(super) fn entry_asked(record: &Installed, args: &Value) -> Result<DocsAddEntry, Fault> {
    let left_out = |key: &str| args.get(key).is_none();
    read(args).map_err(|why| {
        let of_words = why == Fault::invalid("text") && left_out("text");
        match of_words && left_out("kind") && !record.speaks_next() {
            true => Fault::invalid("kind"),
            false => why,
        }
    })
}

fn unplaced(why: Unplaced) -> Fault {
    match why {
        Unplaced::Gone => Refused::Missing.into(),
        Unplaced::Nowhere => Fault::invalid("before"),
        Unplaced::Fixed | Unplaced::Breaks => Refused::Unfit.into(),
    }
}

/// Where it goes, by the id of the entry it goes before.
fn before(
    now: &Session,
    kept: Option<&Kept>,
    (was, by): (&str, By),
    said: Option<&str>,
) -> Result<Option<At>, Fault> {
    let Some(said) = said else {
        return Ok(None);
    };
    if !names_by_id(said) {
        return Err(Fault::invalid("before"));
    }
    let kept = kept.ok_or(Refused::Missing)?;
    let read = now.entries_as_they_are(kept, was, by);
    let found = read.found(said).ok_or(Refused::Missing)?;
    Ok(Some(found.at))
}

fn goes_before<const MOST: usize>(said: &Put<tisty_plugin::calls::Text<MOST>>) -> Option<&str> {
    match said {
        Put::Set(one) => Some(one.as_str()),
        Put::Keep | Put::Clear => None,
    }
}

fn entry_now(now: &Session, file: &str, whole: &str, by: By, at: At) -> Option<EntryNow> {
    let read = now.entries_as_they_are(doc_named(&now.state, file)?, whole, by);
    let one = read.of(at).or_else(|| read.of(At { piece: None, ..at }))?;
    Some(EntryNow {
        entry: one.id.clone(),
        print: one.print.clone(),
    })
}

/// The entry that is there since those words, or the one that says more when it went into one that was.
pub(super) fn came(now: &Session, file: &str, was: &str, whole: &str) -> Option<EntryNow> {
    let kept = doc_named(&now.state, file)?;
    let by = By::of(policy::class_unread(&now.state, kept), whole);
    let had = now.entries_as_they_are(kept, was, by);
    let has = now.entries_as_they_are(kept, whole, by);
    let fresh = |one: &&entries::Named| had.found(&one.id).is_none();
    let more = |one: &&entries::Named| {
        let before = had.found(&one.id);
        before.is_some_and(|before| before.print != one.print)
    };
    let told = has.named.iter().rev();
    let one = told
        .clone()
        .find(fresh)
        .or_else(|| told.clone().find(more))?;
    Some(EntryNow {
        entry: one.id.clone(),
        print: one.print.clone(),
    })
}

// What its first line says that is no colour, side or date is words of it, and goes with the others: a task takes no more.
fn whole_of(note: Idea) -> Idea {
    let parts = note.heading.split(" · ").map(str::trim);
    let (says, words): (Vec<&str>, Vec<&str>) = parts
        .filter(|part| !part.is_empty())
        .partition(|part| tisty_markdown::idea_parts(part).says_any());
    let text = [words.join(" · "), note.text].join("\n");
    Idea {
        heading: says.join(" · "),
        text: text.trim().to_owned(),
    }
}

/// The note that leaves its document for elsewhere, and what the document says without it.
pub(super) fn leaving(
    now: &Session,
    asked: &DocsMoveEntry,
    entry: &str,
    was: &str,
) -> Result<(Idea, String), Fault> {
    let id = asked.doc.as_str();
    let kept = doc_named(&now.state, id).ok_or(Refused::Missing)?;
    let by = By::of(policy::class_unread(&now.state, kept), was);
    let of = Of {
        id,
        print: &asked.print,
        entry,
    };
    let at = placed(now, Some(kept), (was, by), of)?;
    let all = entries::entries(was, by);
    let entry = all.get(at.entry).ok_or(Refused::Missing)?;
    let piece = match (at.piece, by) {
        (Some(nth), _) => entry.pieces.get(nth),
        (None, By::Notes) if entry.heading.is_some() => entry.pieces.first(),
        _ => None,
    };
    let idea = piece.and_then(|one| one.idea.clone());
    let idea = idea
        .map(whole_of)
        .filter(|one| !one.text.is_empty())
        .ok_or(Refused::Unfit)?;
    let left = entries::taken(was, by, &[at]).map_err(|_| Refused::Unfit)?;
    Ok((idea, left.whole))
}

impl Asked<'_> {
    // One made for 1.0 is refused what 1.0 does not take.
    fn only_next(&self, given: &[(bool, &str)]) -> Result<(), Fault> {
        match given.iter().find(|(is, _)| *is) {
            Some((_, field)) => Err(Fault::invalid(field)),
            None => Ok(()),
        }
    }

    pub(super) fn kind_or_doc<'a>(&self, asked: &'a DocsAddEntry) -> Result<Into<'a>, Fault> {
        let kind = asked.kind.0.as_ref().map(|one| one.as_str());
        let doc = asked.doc.0.as_ref().map(|one| one.as_str());
        let of_a_doc = [
            (asked.heading.0.is_some(), "heading"),
            (asked.hue.0.is_some(), "hue"),
            (!matches!(asked.before, Put::Keep), "before"),
        ];
        if !self.record.speaks_next() && doc.is_some() {
            return Err(Fault::invalid("doc"));
        }
        match (kind, doc) {
            (Some(kind), None) => {
                self.only_next(&of_a_doc)?;
                Ok(Into::Kind(kind))
            }
            (None, Some(doc)) => {
                self.only_next(&[(asked.note, "note"), (asked.title.0.is_some(), "title")])?;
                Ok(Into::Doc(doc))
            }
            _ => Err(Fault::invalid("kind")),
        }
    }

    pub(super) fn added_to(&self, doc: &str, asked: &DocsAddEntry) -> Result<Written, Fault> {
        let text = body(&asked.text)?;
        let hue = asked.hue.0.map(named).transpose()?;
        let heading = asked.heading.0.as_ref().map(|one| one.as_str().trim());
        let heading = heading.filter(|one| !one.is_empty());
        let (mut now, alone) = held_alone(self.session).map_err(refused)?;
        let mut to = None;
        let class = doc_named(&now.state, doc)
            .map_or(policy::DOC, |kept| policy::class_unread(&now.state, kept));
        let change = self.judged(&now, doc, Ideas::Arriving, |was| {
            let by = By::of(class, was);
            let head = match by {
                By::Headings if heading.is_none() => return Err(Fault::invalid("heading")),
                By::Headings if hue.is_some() => return Err(Fault::invalid("hue")),
                By::Notes if heading.is_none() => {
                    let at = jiff::ZonedDateTime::now().datetime();
                    Some(brainstorm::slot(
                        was,
                        hue.as_deref(),
                        at,
                        brainstorm::roll(),
                    ))
                }
                _ => hue.clone(),
            };
            let new = New {
                heading,
                text,
                hue: head.as_deref(),
            };
            let kept = doc_named(&now.state, doc);
            let before = before(&now, kept, (was, by), goes_before(&asked.before))?;
            let (placed, at) = entries::added(was, by, &new, before).map_err(unplaced)?;
            let whole = placed.whole.clone();
            to = Some((by, at, placed));
            Ok(whole)
        })?;
        let (by, at, placed) = to.ok_or(Refused::Failed)?;
        let known = knowing(&mut now, &change.file, &change.was, by, &placed, &[]);
        let whose = self.whose(shown_as(change.class, &change.was));
        let file = change.file.clone();
        let mut written = now.knowing(known, |now| self.put(now, alone, change, whose))?;
        let whole = docs::read(&now.paths.docs(), &file).unwrap_or_default();
        written.said["entry"] = json(&entry_now(&now, &file, &whole, by, at))?;
        Ok(written)
    }

    /// What an entry becomes and how it is named, or nothing when it only changes its place.
    pub(super) fn way_of<'a>(
        &self,
        asked: &'a DocsMoveEntry,
    ) -> Result<Option<(EntryGoes, Way<'a>)>, Fault> {
        let entry = asked.entry.0.as_ref().map(|one| one.as_str());
        let heading = asked.heading.0.as_deref();
        let before = !matches!(asked.before, Put::Keep);
        if !self.record.speaks_next() {
            self.only_next(&[
                (entry.is_some(), "entry"),
                (before, "before"),
                (heading.is_none(), "heading"),
                (asked.kind.0.is_none(), "kind"),
            ])?;
        }
        let Some(kind) = asked.kind.0 else {
            self.only_next(&[
                (entry.is_none(), "entry"),
                (heading.is_some(), "heading"),
                (asked.text.0.is_some(), "text"),
                (asked.to.0.is_some(), "to"),
            ])?;
            return Ok(None);
        };
        self.only_next(&[(before, "before")])?;
        match (heading, entry) {
            (Some(heading), None) => Ok(Some((kind, Way::Heading(heading)))),
            (None, Some(entry)) => {
                self.only_next(&[(asked.text.0.is_some(), "text")])?;
                Ok(Some((kind, Way::Entry(entry))))
            }
            _ => Err(Fault::invalid("heading")),
        }
    }

    pub(super) fn reordered(&self, asked: &DocsMoveEntry) -> Result<Written, Fault> {
        let of = Of {
            id: asked.doc.as_str(),
            print: &asked.print,
            entry: asked.entry.0.as_ref().map_or("", |one| one.as_str()),
        };
        if At::read(of.entry).is_none() && !names_by_id(of.entry) {
            return Err(Fault::invalid("entry"));
        }
        let (mut now, alone) = held_alone(self.session).map_err(refused)?;
        let mut read_by = None;
        let change = self.changing_each(&now, of.id, |was, by, kept| {
            let at = placed(&now, kept, (was, by), of)?;
            let id = kept.and_then(|kept| {
                let read = now.entries_as_they_are(kept, was, by);
                let one = read.of(at).or_else(|| read.of(At { piece: None, ..at }));
                one.map(|one| one.id.clone())
            });
            let before = before(&now, kept, (was, by), goes_before(&asked.before))?;
            let placed = entries::moved(was, by, at, before).map_err(unplaced)?;
            let whole = placed.whole.clone();
            read_by = Some((by, id, placed));
            Ok(whole)
        })?;
        let (by, id, placed) = read_by.ok_or(Refused::Failed)?;
        let known = knowing(&mut now, &change.file, &change.was, by, &placed, &[]);
        let whose = self.whose(shown_as(change.class, &change.was));
        let (file, will) = (change.file.clone(), change.will.clone());
        let mut written = match change.was == change.will {
            true => super::written(&file, &change.was, &change.was, whose.told())?,
            false => now.knowing(known, |now| {
                self.rewrite(now, &alone, change, whose, Keeps::AsAlways)
            })?,
        };
        let whole = docs::read(&now.paths.docs(), &file).unwrap_or(will);
        let entry = doc_named(&now.state, &file).and_then(|kept| {
            let read = now.entries_as_they_are(kept, &whole, by);
            let one = read.found(&id?)?;
            Some(EntryNow {
                entry: one.id.clone(),
                print: one.print.clone(),
            })
        });
        written.said = json(&EntryMoved {
            id: file,
            removed: true,
            title: None,
            print: docs::print_of_text(&whole),
            entry,
        })?;
        Ok(written)
    }

    fn took(&self, asked: DocsRemoveEntries) -> Result<(Written, Taken), Fault> {
        let (mut now, alone) = held_alone(self.session).map_err(refused)?;
        let id = asked.id.as_str();
        let named: Vec<EntryRead> = asked.entries.into_iter().collect();
        let mut cut = None;
        let change = self.changing_each(&now, id, |was, by, kept| {
            let mut all = Vec::new();
            for one in &named {
                let of = Of {
                    id,
                    print: &one.print,
                    entry: one.entry.as_str(),
                };
                if At::read(of.entry).is_none() && !names_by_id(of.entry) {
                    return Err(Fault::invalid("entries"));
                }
                all.push(placed(&now, kept, (was, by), of)?);
            }
            if all.is_empty() {
                return Err(Fault::invalid("entries"));
            }
            let placed = entries::taken(was, by, &all).map_err(|why| match why {
                Unplaced::Nowhere => Fault::invalid("entries"),
                why => unplaced(why),
            })?;
            let whole = placed.whole.clone();
            cut = Some((by, all, placed));
            Ok(whole)
        })?;
        let (by, all, placed) = cut.ok_or(Refused::Failed)?;
        let known = knowing(&mut now, &change.file, &change.was, by, &placed, &[]);
        let ids = doc_named(&now.state, &change.file).map(|kept| {
            let read = now.entries_as_they_are(kept, &change.was, by);
            let ids = read.named.into_iter().map(|one| (one.at, one.ids));
            ids.collect()
        });
        let whose = self.whose(shown_as(change.class, &change.was));
        let (file, was) = (change.file.clone(), change.was.clone());
        let approved = agent_rewrite::approved(&now, &file, &was);
        let written = now.knowing(known, |now| {
            self.rewrite(now, &alone, change, whose, Keeps::EveryOne)
        })?;
        let whole = docs::read(&now.paths.docs(), &file).map_err(|_| Refused::Failed)?;
        let taken = Taken {
            title: docs::titled(&was),
            file,
            was,
            approved,
            by,
            left: placed.whole,
            whole: Some(whole),
            all,
            ids: ids.unwrap_or_default(),
        };
        Ok((written, taken))
    }
}

/// Which entry of what comes each one was, once the ids of what is there are told.
fn knowing(
    now: &mut Session,
    file: &str,
    was: &str,
    by: By,
    placed: &Placed,
    ids: &[(At, Vec<String>)],
) -> Known {
    let _ = now.entries_named(file, was, by);
    let whole = docs::settled(&placed.whole);
    let placed = Placed {
        whole,
        from: placed.from.clone(),
    };
    Known::of(was, by, &placed, ids)
}

/// What went from a document, and all it takes to put it back.
#[derive(Debug, Clone)]
pub struct Taken {
    pub file: String,
    pub title: String,
    was: String,
    /// Whether the person had approved all it said.
    approved: bool,
    by: By,
    /// What it said without them, as it was cut and as it was written, until any of them is back.
    left: String,
    whole: Option<String>,
    all: Vec<At>,
    /// The ids each entry went by, to go by them again.
    ids: Vec<(At, Vec<String>)>,
}

impl Taken {
    pub fn count(&self) -> usize {
        self.all.len()
    }
}

pub fn removed(
    session: &Mutex<Session>,
    record: &Installed,
    args: &Value,
    hand: &Hand,
    stopped: &dyn Fn() -> bool,
) -> Result<(Written, Taken), Fault> {
    admitted(record, Method::DocsUpdateEntry)?;
    caught_up(session)?;
    let asked = Asked {
        session,
        record,
        opens: PERMISSION,
        hand,
        stopped,
    };
    let done = asked.took(read(args)?)?;
    let _ = caught_up(session);
    Ok(done)
}

/// What was put back, and why the rest was not.
pub struct Back {
    pub stirred: Option<Stirred>,
    pub ended: Answer<()>,
}

/// Each goes back beside whatever was written since. Those with no place left stay out, and are told as not undone.
pub fn returned(session: &Mutex<Session>, taken: &Mutex<Taken>) -> Back {
    let mut taken = taken
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    match put_back(session, &mut taken) {
        Ok((stirred, all)) => Back {
            stirred,
            ended: match all {
                true => Ok(()),
                false => Err(Refusal::of("undoSome")),
            },
        },
        Err(why) => Back {
            stirred: None,
            ended: Err(why),
        },
    }
}

fn put_back(session: &Mutex<Session>, taken: &mut Taken) -> Answer<(Option<Stirred>, bool)> {
    let mut now = crate::held(session);
    now.reload()?;
    let gone = || Refusal::of("undoChanged");
    let is = docs::read(&now.paths.docs(), &taken.file).map_err(|_| gone())?;
    let (placed, left) = match taken.whole.as_ref() == Some(&is) {
        true => entries::back(&taken.was, taken.by, &taken.all, &taken.left),
        false => entries::back(&taken.was, taken.by, &taken.all, &is),
    }
    .map_err(|_| gone())?;
    let nothing = placed.whole == is;
    if nothing && !left.is_empty() {
        return Err(Refusal::of("undoNoPlace"));
    }
    let stirred = Stirred::of(&taken.file, &is, &placed.whole);
    if !nothing {
        let (file, by) = (taken.file.as_str(), taken.by);
        let known = knowing(&mut now, file, &is, by, &placed, &taken.ids);
        let approved = taken.approved
            && (placed.whole == taken.was || agent_rewrite::approved(&now, file, &is));
        now.knowing(known, |now| {
            super::many::put_back(now, file, (&is, &placed.whole), approved)
        })?;
    }
    taken.all = left;
    taken.whole = None;
    Ok(((!nothing).then_some(stirred), taken.all.is_empty()))
}
