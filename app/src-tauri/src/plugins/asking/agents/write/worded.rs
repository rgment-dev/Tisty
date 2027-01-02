use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::Serialize;
use serde_json::Value;
use tisty_core::Op;
use tisty_core::api::documents::docs;
use tisty_core::api::mcp::agent::veils_in;
use tisty_core::api::syncing::agents::{self, Card, Kind, Seen};
use tisty_markdown::front::{self, Put};
use tisty_plugin::bridge::{ADD, Method};
use tisty_plugin::calls::filing::{DocsMove, DocsSetFields, FieldsOf, Header as Which};
use tisty_plugin::calls::things::FieldValue;
use tisty_plugin::calls::{Call, Cause, Change as Filing, Fault, Refused, read};

use super::super::header::{Header, heads_a_skill};
use super::founded::Founding;
use super::odd::Odd;
use super::sorting::Sorts;
use super::{
    Aside, Change, Desk, Expected, Left, Wish, Written, assistant_of, founded, is_hook, own,
    shelved, stands_here,
};
use crate::answers::agent_skills;
use crate::answers::agents_draft::Drafts;
use crate::answers::agents_drop;
use crate::answers::agents_foreseen as foreseeing;
use crate::answers::agents_sync::{self, bodies, too_long};
use crate::plugins::Pass;
use crate::plugins::asking::changed::{Looked, asked_in_part, asked_whole};
use crate::plugins::asking::writing::fields::{Tells, changed_with};
use crate::plugins::asking::writing::many::{self, Rewritten, Wanted};
use crate::wiring::agents::{self as places, Homes};
use crate::{Session, held};

pub(super) const OPENS: &str = "docs.organize";

/// How a header says that its document is for the computer it is written on, whichever that is.
pub(super) const THIS_COMPUTER: &str = "{computer}";

/// A call over documents, as it came: its yes judges it all again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Asked {
    pub method: Method,
    pub args: Value,
    /// Only to tell the plugin what it would write, so nothing it says may give away what stands where it cannot see.
    pub tries: bool,
}

impl Asked {
    pub const fn opens(&self) -> &'static str {
        Self::opened_by(self.method)
    }

    /// The permission its documents are opened by.
    pub const fn opened_by(method: Method) -> &'static str {
        match method {
            Method::DocsCreate | Method::DocsAppend => ADD,
            _ => OPENS,
        }
    }
}

/// What a change does beside writing in the headers of documents.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Beyond {
    /// Where they go, and who reads them from there on.
    Goes { does: &'static str, ops: Vec<Op> },
    /// New ones, in the order they are made.
    Founds(Vec<Founding>),
    /// More words at the end of the one it writes.
    Adds,
    /// The folder each goes to along with what its header says.
    Sorts(Sorts),
}

impl Beyond {
    pub fn does(&self) -> &'static str {
        match self {
            Self::Goes { does, .. } => does,
            Self::Founds(all) if all.iter().any(|one| is_hook(&one.text)) => "foundsHook",
            Self::Founds(_) => "founds",
            Self::Adds => "adds",
            Self::Sorts(one) if one.alone => "sorts",
            Self::Sorts(_) => "words",
        }
    }
}

/// One of the documents of a change, as the person reads it.
#[derive(Debug, Serialize)]
pub(super) struct Shown {
    #[serde(flatten)]
    looked: Looked,
    /// What it says that Tisty would not write by itself, being one of several new ones.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    odd: Vec<Odd>,
}

fn read_whole(
    (ticket, does): (&str, &'static str),
    title: Option<String>,
    (was, will): (Option<&str>, &str),
) -> Looked {
    let sides = (was.map(str::as_bytes), Some(will.as_bytes()));
    asked_whole(ticket, does, Path::new(""), title, sides).with_veils()
}

/// All that the only new document says, or one that takes more words, for the person to read it whole.
pub(super) fn whole(ticket: &str, change: &Change) -> Option<Looked> {
    match (change.beyond.as_ref()?, change.docs.as_slice()) {
        (Beyond::Founds(all), _) => match all.as_slice() {
            [one] => Some(read_whole((ticket, "makes"), None, (None, &one.text))),
            _ => None,
        },
        (Beyond::Adds, [one]) => Some(read_whole(
            (ticket, "takes"),
            None,
            (Some(&one.was), &one.whole),
        )),
        _ => None,
    }
}

/// What is odd of the only new document. Of several, each says its own.
pub(super) fn odd(change: &Change) -> Vec<Odd> {
    match &change.beyond {
        Some(Beyond::Founds(all)) if all.len() == 1 => all[0].odd.clone(),
        _ => Vec::new(),
    }
}

/// These four and no other, whatever a plugin names.
pub(super) fn answers(method: Method) -> bool {
    matches!(method, Method::DocsCreate | Method::DocsAppend)
        || named(method, DocsSetFields::NAME)
        || named(method, DocsMove::NAME)
}

pub(super) fn named(method: Method, name: &str) -> bool {
    matches!(method, Method::Next(door) if door.name == name)
}

/// What the person is asked before a call over documents of assistants writes any.
pub fn shown(
    session: &Mutex<Session>,
    pass: &Pass,
    method: Method,
    args: &Value,
) -> Result<Value, Fault> {
    if !answers(method) {
        return Err(Refused::Unknown.into());
    }
    let homes = agents_sync::homes().map_err(|_| Refused::Failed)?;
    super::answered(session, pass, &homes, &agents_sync::here(), method, args)
}

/// What a call would write, told without asking: the documents, and the files their change reaches.
pub struct Foretold {
    pub docs: Vec<String>,
    pub at: Vec<PathBuf>,
}

pub fn foretold(
    session: &Mutex<Session>,
    pass: &Pass,
    method: Method,
    args: &Value,
) -> Result<Foretold, Fault> {
    let homes = agents_sync::homes().map_err(|_| Refused::Failed)?;
    told(session, pass, &homes, &agents_sync::here(), method, args)
}

pub(super) fn told(
    session: &Mutex<Session>,
    pass: &Pass,
    homes: &Homes,
    here: &str,
    method: Method,
    args: &Value,
) -> Result<Foretold, Fault> {
    let mut session = held(session);
    session.reload().map_err(|_| Refused::Failed)?;
    let wish = Wish::Words(Asked {
        method,
        args: args.clone(),
        tries: true,
    });
    let desk = Desk::over(&session, pass, homes, here);
    if method == Method::DocsCreate {
        let at = desk.founds_at(&read(args)?)?;
        let docs = Vec::new();
        return Ok(Foretold { docs, at });
    }
    let change = desk.worked_out(wish)?;
    let DocsSetFields { items, .. } = read(args)?;
    let docs = items.into_iter().map(|one| one.id.into_string());
    Ok(Foretold {
        docs: docs.collect(),
        at: change
            .into_iter()
            .flat_map(|one| one.touched)
            .map(|one| one.at)
            .collect(),
    })
}

/// Both headers of a document: the one Tisty reads and the one its words begin with.
pub(super) fn headers(body: &str) -> &str {
    let own = front::span(body).map_or(0, |at| at.end);
    let inner = front::inner(body).and_then(|at| Some(at + front::span(&body[at..])?.end));
    let skill = Card::of(body).is_some_and(|card| heads_a_skill(&card));
    let read = own
        + if skill {
            agents::skill_head(&body[own..]).len()
        } else {
            0
        };
    &body[..inner.map_or(read, |inner| inner.max(read))]
}

/// What the person reads of a change: both headers, or all of it when anything under them changes too.
pub(super) fn sides<'a>(was: &'a str, whole: &'a str) -> (&'a str, &'a str) {
    let (before, after) = (headers(was), headers(whole));
    match docs::unchanged(&was[before.len()..], &whole[after.len()..]) {
        true => (before, after),
        false => (was, whole),
    }
}

/// Whether words that come in would be covered on the screen, or carry a secret: nobody says yes to what they cannot read.
pub(super) fn hides(was: &str, whole: &str) -> bool {
    veils_in(whole)
        .keys()
        .any(|line| !was.lines().any(|one| one == line))
}

/// The change of each document as the person reads it, save one that `whole` already shows.
pub(super) fn looks(ticket: &str, change: &Change) -> Vec<Shown> {
    match &change.beyond {
        Some(Beyond::Adds) => return Vec::new(),
        Some(Beyond::Founds(all)) if all.len() > 1 => {
            let each = all.iter().map(|one| Shown {
                looked: read_whole((ticket, "makes"), one.title(), (None, &one.text)),
                odd: one.odd.clone(),
            });
            return each.collect();
        }
        _ => {}
    }
    let changed = change.docs.iter().filter(|one| one.changed());
    let looked = changed.map(|one| {
        let sides = sides(&one.was, &one.whole);
        let sides = (Some(sides.0.as_bytes()), Some(sides.1.as_bytes()));
        let title = Some(docs::titled(&one.was));
        Shown {
            looked: asked_in_part(ticket, "changes", Path::new(""), title, sides).with_veils(),
            odd: Vec::new(),
        }
    });
    looked.collect()
}

/// The card of each document of assistants of the change, before and after it.
pub(super) type Cards<'a> = BTreeMap<&'a str, (Card, Card)>;

pub(super) fn same_skill(one: &Card, other: &Card) -> bool {
    [one, other].iter().all(|card| card.kind == Kind::Skill)
        && one.computer == other.computer
        && agents::skill_of(&one.name).eq_ignore_ascii_case(agents::skill_of(&other.name))
}

pub(super) fn same_place(one: &Card, other: &Card) -> bool {
    one.computer == other.computer && one.address().eq_ignore_ascii_case(&other.address())
}

impl Desk<'_> {
    /// Whether that permission opens it, as it opened the call that would write it.
    pub(super) fn opened(&self, file: &str, permission: &'static str) -> bool {
        let state = &self.session.state;
        let mut all = state.docs.values();
        all.any(|kept| kept.file == file && self.pass.doc_within(state, kept, permission))
    }

    pub(super) fn worded(&self, wish: Wish, asked: &Asked) -> Result<Option<Change>, Fault> {
        match asked.method {
            Method::DocsCreate => return self.founded(wish, read(&asked.args)?),
            Method::DocsAppend => return self.added(wish, &read(&asked.args)?),
            method if named(method, DocsMove::NAME) => {
                return self.shelved(wish, read(&asked.args)?);
            }
            _ => {}
        }
        let DocsSetFields {
            items, leave_taken, ..
        } = read(&asked.args)?;
        let items: Vec<FieldsOf> = items.into_iter().collect();
        if items.is_empty() {
            return Err(Fault::invalid("items"));
        }
        let telling =
            |text: &str, which: Which, tells: &[Tells<'_>]| self.telling(text, which, tells);
        let wanted: Vec<Wanted<'_>> = items
            .iter()
            .map(|one| Wanted {
                id: one.id.as_str(),
                print: one.print.0.as_deref(),
                into: None,
                make: Box::new(|was| changed_with(was, one, Some(&telling))),
            })
            .collect();
        let all = many::to_show(self.session, self.pass, OPENS, &wanted)?;
        let changed = all.iter().any(Rewritten::changed);
        if !changed && items.iter().all(|one| one.folder == Filing::Keep) {
            return Ok(None);
        }
        let mut cards = Cards::new();
        let mut here = BTreeSet::new();
        let mut drafts = Drafts::over(self.session);
        for one in all.iter().filter(|one| agents::claimed(&one.was)) {
            if !self.stands_apart(&one.file) {
                self.stands(&one.file)?;
                here.insert(one.file.as_str());
            }
            if hides(&one.was, &one.whole) {
                return Err(Refused::For(Cause::Secret).into());
            }
            // They are read whole, or not asked about.
            let (before, after) = sides(&one.was, &one.whole);
            if too_long(before.as_bytes()) || too_long(after.as_bytes()) {
                return Err(Refused::Unfit.into());
            }
            let card = |body: &str| Card::of(body).ok_or(Refused::Unfit);
            cards.insert(&one.file, (card(&one.was)?, card(&one.whole)?));
            agents::rendered(&one.whole).map_err(|_| Refused::Unfit)?;
            drafts = drafts.rewritten(&one.file, &one.whole);
        }
        let sorts = self.sorts(&items, &all, &cards)?;
        if !changed && sorts.goes.is_empty() {
            return Ok(None);
        }
        drafts = drafts.told(sorts.ops.iter().cloned());
        if !asked.tries {
            self.goes_whole(&cards)?;
        }
        let one = self.expected(&drafts);
        if !asked.tries {
            let moved = cards.iter().filter(|(_, (was, now))| was != now);
            let moved: Vec<&str> = moved.map(|(file, _)| *file).collect();
            self.left_taken(&one, &moved, leave_taken.0 == Some(true))?;
        }
        let one = self.promised(one);
        let docs: Vec<&str> = cards.keys().copied().collect();
        let untouched = self.untouched(&one, &docs);
        // Named another way or for another assistant, what it wrote before stays where it was, and is still read.
        let leaves: BTreeSet<String> = docs.iter().map(|one| (*one).to_owned()).collect();
        let gate = drafts.gate(&self.ledger);
        let mut loose = agents_drop::unplaced(self.homes, &self.ledger, &gate, &leaves);
        // Those an earlier change left there are no news of this one.
        let loose_before = agents_drop::unplaced(self.homes, &self.ledger, &self.gate, &leaves);
        loose.retain(|at| !loose_before.contains(at));
        loose.retain(|at| {
            let mut all = one.touched.iter();
            !all.any(|one| agents::same_file(&one.at, at))
        });
        let title = match all.as_slice() {
            [one] => Some(docs::titled(&one.was)),
            _ => None,
        };
        let mut change = self.over_files(wish, title, None, one)?;
        change.untouched = untouched;
        change.loose = loose
            .iter()
            .map(|at| places::shown_home(self.homes, at))
            .collect();
        let mut those = cards.iter().filter(|(file, _)| here.contains(*file));
        change.everywhere = those.any(|(_, (was, _))| was.computer.is_none());
        change.elsewhere = here.is_empty() && !cards.is_empty() && change.touched.is_empty();
        change.docs = all;
        change.beyond = (!sorts.goes.is_empty()).then_some(Beyond::Sorts(sorts));
        Ok(Some(change))
    }

    /// Whether the person approved what it says: their yes to a change of its header is none to words they never read.
    pub(super) fn stands(&self, file: &str) -> Result<(), Refused> {
        let runs = |seen: Seen| matches!(seen, Seen::HookWaiting | Seen::HookRegistered);
        match self.gate.seen(file) {
            Some(seen) if stands_here(seen) || runs(seen) => Ok(()),
            _ => Err(Refused::Unfit),
        }
    }

    /// Whether its header names a computer that is not the one of its folder: approved, it applies on none.
    pub(super) fn stands_apart(&self, file: &str) -> bool {
        self.gate.seen(file) == Some(Seen::Apart)
    }

    /// Every file of a skill goes with it, and nothing takes the place or the name of another.
    fn goes_whole(&self, cards: &Cards<'_>) -> Result<(), Refused> {
        let kept: Vec<(String, Card)> = bodies(self.session)
            .into_iter()
            .filter(|(file, _)| !cards.contains_key(file.as_str()))
            .filter_map(|(file, body)| Some((file, Card::of(&body)?)))
            .collect();
        for (file, (was, now)) in cards {
            if same_place(was, now) {
                continue;
            }
            let left = kept.iter().any(|(_, one)| {
                same_skill(one, was) || same_skill(one, now) || same_place(one, now)
            });
            let apart = cards.iter().any(|(other, (had, has))| {
                let (together, meets) = (same_skill(had, was), same_skill(has, now));
                let goes_along = together && meets && has.level == now.level;
                other != file && (same_place(has, now) || (together || meets) && !goes_along)
            });
            if left || apart {
                return Err(Refused::Unfit);
            }
        }
        Ok(())
    }

    /// Where other words stand in a place these go to, they stay, and only a plugin that said so goes on beside them.
    pub(super) fn left_taken(
        &self,
        expected: &Expected,
        docs: &[&str],
        leaves: bool,
    ) -> Result<(), Refused> {
        let of_them = |file: &str| docs.contains(&file);
        let asks = |one: &&Aside| one.why == Left::Asks;
        let mut taken = expected.aside.iter().filter(asks);
        let refused = taken.any(|one| {
            let ours = one.files.iter().any(|file| of_them(file));
            ours && (!leaves || self.of_another(expected, one, docs))
        });
        match refused || self.parts_a_skill(expected) {
            true => Err(Refused::Unfit),
            false => Ok(()),
        }
    }

    /// What of it will happen: with no round of Tisty's here, no file changes.
    pub(super) fn promised(&self, one: Expected) -> Expected {
        match self.rounds {
            true => one,
            false => Expected::default(),
        }
    }

    /// Whether what holds that place is another document, of the person's or of this same call, and not a file or a
    /// folder with other words.
    fn of_another(&self, expected: &Expected, one: &Aside, docs: &[&str]) -> bool {
        let held = one.files.iter().any(|file| expected.held.contains(file));
        let wrote = self.ledger.applied_at(&one.at);
        let mut all = one.files.iter().map(String::as_str).chain(wrote);
        held && (one.files.len() > 1 || all.any(|file| !docs.contains(&file)))
    }

    /// Whether files of a skill would go in the folder of one with that name that Tisty never wrote.
    fn parts_a_skill(&self, expected: &Expected) -> bool {
        let key = |at: &Path| PathBuf::from(agents::path_key(at));
        let theirs = expected.aside.iter().filter(|one| {
            let head = one
                .at
                .file_name()
                .is_some_and(|leaf| leaf.eq_ignore_ascii_case(agent_skills::SKILL_FILE));
            head && one.why == Left::Asks && self.ledger.written(&one.at).is_none()
        });
        let folders: Vec<PathBuf> = theirs
            .filter_map(|one| key(&one.at).parent().map(Path::to_path_buf))
            .collect();
        let mut comes = expected.touched.iter().filter(|one| one.will.is_some());
        comes.any(|one| folders.iter().any(|at| key(&one.at).starts_with(at)))
    }

    fn telling(&self, text: &str, which: Which, tells: &[Tells<'_>]) -> Result<String, Fault> {
        let card = Card::of(text).ok_or(Refused::Unfit)?;
        let (mut name, mut about) = (None, None);
        let mut text = text.to_owned();
        for (field, said) in tells {
            let wrong = || Fault::invalid(field);
            let said = said.ok_or_else(wrong)?;
            if field.eq_ignore_ascii_case(front::AGENT) {
                if which != Which::Document {
                    return Err(wrong());
                }
                let now = self.recarded(&card, said)?;
                text = agents::recarded(&text, &now).ok_or(Refused::Unfit)?;
                continue;
            }
            let (Which::Words, FieldValue::Words(said)) = (which, said) else {
                return Err(wrong());
            };
            let side = match field.eq_ignore_ascii_case("name") {
                true => &mut name,
                false => &mut about,
            };
            if side.replace(said.as_str().to_owned()).is_some() {
                return Err(wrong());
            }
        }
        if name.is_none() && about.is_none() {
            return Ok(text);
        }
        let said = Header::of_words(name, about).over(self.pass, &card, &text);
        said.map_err(|why| match why == Fault::invalid("about") {
            true => Fault::invalid("description"),
            false => why,
        })
    }

    /// The card a document would have: by an address alone, the rest of its line stays; by a list, it is the whole line.
    fn recarded(&self, was: &Card, said: &FieldValue) -> Result<Card, Fault> {
        let me = &self.session.store.device().0;
        let here = |one: &str| one.replace(THIS_COMPUTER, me);
        let (put, whole) = match said {
            FieldValue::Words(said) => (Put::Words(here(said.as_str())), false),
            FieldValue::Several(all) => {
                let all = all.clone().into_iter();
                (
                    Put::Several(all.map(|one| here(one.as_str())).collect()),
                    true,
                )
            }
            _ => return Err(Fault::invalid(front::AGENT)),
        };
        let line = front::with_put("", |_| false, front::AGENT, Some(&put));
        let said = Card::of(&line).ok_or(Refused::Unfit)?;
        let now = match whole {
            true => said,
            false => Card {
                level: said.level,
                kind: said.kind,
                name: said.name,
                ..was.clone()
            },
        };
        if now == *was {
            return Ok(now);
        }
        let known = match now.kind {
            Kind::Skill => {
                let name = agents::skill_of(&now.name);
                let mine = was.kind == Kind::Skill && agents::skill_of(&was.name) == name;
                agent_skills::whom_fits(&now.level)
                    && (mine || agent_skills::name_fits(name) && !own(name))
            }
            _ => assistant_of(&now.level).is_ok(),
        };
        match known && agents::new_name(&now.name) {
            true => Ok(now),
            false => Err(Refused::Unfit.into()),
        }
    }
}

pub(super) fn written(
    session: &mut Session,
    pass: &Pass,
    homes: &Homes,
    here: &str,
    shown: &Change,
) -> Result<Written, Refused> {
    if let Some(Beyond::Founds(all)) = &shown.beyond {
        return founded::made(session, pass, homes, here, all, shown);
    }
    let done = many::agreed(session, pass, &shown.docs).map_err(|fault| fault.why)?;
    let goes = match &shown.beyond {
        Some(Beyond::Goes { ops, .. }) => Some(ops),
        _ => None,
    };
    let sorts = match &shown.beyond {
        Some(Beyond::Sorts(one)) => Some(&one.ops),
        _ => None,
    };
    if let Some(ops) = goes.or(sorts) {
        shelved::gone(session, ops, &done)?;
    }
    let left = match shown.saves_only {
        true => Vec::new(),
        false => foreseeing::caught_up(session, homes, here, &shown.touched),
    };
    Ok(Written {
        id: None,
        left: left
            .iter()
            .map(|at| at.to_string_lossy().into_owned())
            .collect(),
        print: match goes {
            None => many::print_of(session, pass, &done),
            Some(_) => None,
        },
        docs: Vec::new(),
    })
}
