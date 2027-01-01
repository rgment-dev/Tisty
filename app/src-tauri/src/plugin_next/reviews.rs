use std::sync::Mutex;

use serde::Serialize;
use serde_json::{Value, json};
use tauri::AppHandle;
use tisty_core::api::documents::awaiting::{
    self, After, Asked as Proposing, Became, By, Kind, Name, Proposed, Shelf, Taken, Waits,
};
use tisty_core::api::documents::docs::{self, print_of_text};
use tisty_core::api::documents::places::Making;
use tisty_core::api::documents::policy;
use tisty_core::api::mcp::agent::through_plugin;
use tisty_core::api::sharing::veiled::VeilKey;
use tisty_core::api::syncing::agents::{self, Card, Kind as Written};
use tisty_core::event::{DocAdd, Event, Said as Told, Thing as Kept};
use tisty_core::model::{FolderId, Kept as Paper};
use tisty_core::witness::{self, Fact, channel};
use tisty_core::{Op, Paths, State};
use tisty_markdown::front;
use tisty_plugin::bridge::{Kind as Types, Target, holds, holds_root, reaches};
use tisty_plugin::calls::files::PlaceUse;
use tisty_plugin::calls::reviews::{
    ReviewCard, ReviewComputer, ReviewKind, ReviewOutcome, ReviewsDrop, ReviewsList, ReviewsOpen,
    ReviewsOutcome, ReviewsPropose,
};
use tisty_plugin::calls::things::{FieldsRead, MadeBy, Maker, Outcome, Settled, Thing};
use tisty_plugin::calls::{Fault, Listed, Refused, read};
use tisty_plugin::family::Does;
use tisty_plugin::manifest::Root;
use tisty_plugin::record::Installed;
use tisty_plugin::watching::REVIEWS;

use super::mirror::clashes::may_open;
use super::mirror::list::{Torn, torn};
use super::{Asked, reached, read_through};
use crate::answers::agent_changes::veiled_text;
use crate::plugin_bridge::words::kinds as kinds_in;
use crate::plugin_bridge::{cards, fields, own_kinds};
use crate::plugin_docs::{Ideas, body, open_to_change, refused, stays_as_it_is};
use crate::plugin_journal::hand_named;
use crate::plugins::door::reach::{doc_reached, doc_within};
use crate::plugins::kept::found::caught_up;
use crate::plugins::kept::found::{doc_named, folders_up};
use crate::plugins::kept::synced::whose;
use crate::plugins::kept::why::{failed, unread};
use crate::{Session, held, native};

pub mod calls;
pub mod deciding;
mod weighed;

pub(super) const READ: &str = "reviews.read";
const PROPOSE: &str = "reviews.propose";
const DOCS: &str = "docs.read";
/// Either of them lets a plugin follow what it proposed itself.
pub(super) const OF_ITS_OWN: [&str; 2] = [READ, PROPOSE];

const A_PAGE: usize = 50;

pub fn answer(asked: &Asked<'_>) -> Result<Value, Fault> {
    use tauri::Manager;
    let session = asked.app.state::<Mutex<Session>>();
    caught_up(&session)?;
    let desk = Desk {
        session: &session,
        record: asked.record,
        stopped: asked.stopped,
    };
    let answer = desk.answered(asked.door.name, asked.args)?;
    if asked.door.does != Does::Reads {
        moved(asked.app);
    }
    Ok(answer)
}

#[cfg(test)]
pub(crate) fn told_to(
    session: &Mutex<Session>,
    record: &Installed,
    name: &str,
    args: &Value,
) -> Result<Value, Fault> {
    let desk = Desk {
        session,
        record,
        stopped: &|| false,
    };
    desk.answered(name, args)
}

/// Says to every page that watches what waits that it is no longer as it was: more than one plugin may see the same.
fn moved(app: &AppHandle) {
    super::live::moved(app, REVIEWS, None);
}

/// Tisty laid something to wait for the person, or took it back, with no window asking.
pub fn laid(app: &AppHandle) {
    let _ = crate::to_window::ToWindow::Reviews.to(app, "main");
    moved(app);
}

/// Takes out what waits about something deleted for good, and how the old ones ended when nobody asked.
pub fn swept(now: &Session) {
    let erased = |id| now.state.is_erased(id);
    if let Err(why) = Shelf::of(&now.paths).swept(jiff::Timestamp::now(), erased) {
        witness::warn(
            channel::STORE,
            "what no longer waits for the person could not be taken out",
            &[("why", Fact::Why(why.to_string()))],
        );
    }
}

struct Desk<'a> {
    session: &'a Mutex<Session>,
    record: &'a Installed,
    stopped: &'a dyn Fn() -> bool,
}

/// Where something waits: in a document, or in the folder something new would go to.
#[derive(Clone, Copy)]
enum Place<'a> {
    In(&'a Paper),
    Into(Option<FolderId>),
}

fn place_of<'a>(now: &'a Session, one: &Waits) -> Option<Place<'a>> {
    match (&one.of, &one.name) {
        (Some(Kept::Doc(id) | Kept::Entry(id, _)), _) => now.state.docs.get(id).map(Place::In),
        (Some(Kept::Folder(id)), _) => Some(Place::Into(Some(*id))),
        // What an agent drafts is made in the folder of agents, wherever that is.
        (None, Name::AgentDraft(_)) => {
            agents::root_of(&now.state).map(|root| Place::Into(Some(root)))
        }
        (None, _) => Some(Place::Into(None)),
        (Some(Kept::Task(_) | Kept::Unknown(_)), _) => None,
    }
}

/// The one judge of what a plugin is told of: out of its folder, or of what it could not read by itself, nothing is there.
fn within(now: &Session, record: &Installed, permission: &str, place: Place<'_>) -> bool {
    match place {
        Place::In(kept) => reached(now, record, kept, permission),
        Place::Into(folder) => {
            let into = |one: &str| folder_reached(now, record, one, folder);
            into(permission) && (!holds(record, DOCS) || into(DOCS))
        }
    }
}

/// Whether it may be told of what waits, which takes what reading it takes, or would take once it was made.
fn told_of(now: &Session, record: &Installed, one: &Waits, place: Place<'_>) -> bool {
    let would = match place {
        Place::In(_) => true,
        Place::Into(folder) => would_read(now, record, one, folder),
    };
    would && told_there(now, record, place)
}

fn told_there(now: &Session, record: &Installed, place: Place<'_>) -> bool {
    match place {
        Place::In(kept) => read_through(now, record, kept, READ),
        Place::Into(folder) => {
            let into = |one: &str| folder_reached(now, record, one, folder);
            into(READ) && into(DOCS)
        }
    }
}

/// A type the person keeps from a plugin is kept from it before there is a document too.
fn would_read(now: &Session, record: &Installed, one: &Waits, folder: Option<FolderId>) -> bool {
    let Name::Proposed(id) = one.name else {
        return true;
    };
    let proposal = Shelf::of(&now.paths).read(id);
    proposal.is_some_and(|one| reads_once_made(now, record, (id, folder), &one.text))
}

fn reads_once_made(
    now: &Session,
    record: &Installed,
    (id, folder): (ulid::Ulid, Option<FolderId>),
    text: &str,
) -> bool {
    would_be(now, id, folder, text).is_some_and(|made| read_through(now, record, &made, READ))
}

fn would_be(now: &Session, id: ulid::Ulid, folder: Option<FolderId>, text: &str) -> Option<Paper> {
    let d = DocAdd {
        file: id.to_string(),
        order: id.to_string(),
        said: Some(Told::of(text)),
        folder,
        ..DocAdd::default()
    };
    let by = now.config.device_id.clone();
    let mut then = State::default();
    then.apply(&Event::new(
        by,
        jiff::Timestamp::now(),
        Op::DocAdd { id, d },
    ));
    let made = then.docs.remove(&id)?;
    Some(Paper { folder, ..made })
}

/// Whether it may follow there what it proposed itself, with no reading of what is there.
fn follows(now: &Session, record: &Installed, place: Place<'_>) -> bool {
    OF_ITS_OWN.iter().any(|permission| match place {
        Place::In(kept) => doc_within(&now.state, record, kept, permission),
        Place::Into(folder) => folder_reached(now, record, permission, folder),
    })
}

fn may_read(now: &Session, record: &Installed, kept: &Paper) -> bool {
    OF_ITS_OWN
        .iter()
        .any(|permission| read_through(now, record, kept, permission))
}

/// One of a mirror, as its list tells it: nothing else names one so.
fn torn_waits(one: &Torn) -> Option<Waits> {
    Some(Waits {
        name: one.review.parse().ok()?,
        kind: Kind::Clash,
        of: one.doc.map(Kept::Doc),
        by: By::Outside,
        at: one.at,
        print: one.print.clone(),
        title: one.title.clone().unwrap_or_default(),
        why: None,
    })
}

/// What a plugin is told its words by, made with the key of this computer. That of a clash comes made, and those of an
/// assistant go by the one `agents.*` tells.
fn told_print(now: &Session, one: &Waits) -> Result<String, Fault> {
    if !matches!(one.name, Name::Proposed(_) | Name::Called(_)) {
        return Ok(one.print.clone());
    }
    let key = VeilKey::here(&now.paths.private()).map_err(|_| Refused::Failed)?;
    Ok(key.print(&format!("{}\0review", one.name), one.print.as_bytes()))
}

/// What a plugin is shown of what waits. What it proposed itself says only its own words to who may not read the rest.
fn shown(now: &Session, record: &Installed, one: &Waits) -> bool {
    if let Name::Called(id) = one.name {
        let call = Shelf::of(&now.paths).call(id);
        return call.is_some_and(|call| calls::shown(now, record, &call));
    }
    place_of(now, one).is_some_and(|place| match (&one.name, place) {
        // Whose it is and whether it may know of it was judged by its mirrors already.
        (Name::Other(_), Place::In(_)) => follows(now, record, place),
        (Name::Other(_), Place::Into(_)) => true,
        _ => told_of(now, record, one, place) || is_own(record, one) && follows(now, record, place),
    })
}

/// What it proposed stays for the person to leave, and none of it is of whoever comes under its id.
pub fn left(paths: &Paths, record: &Installed) -> std::io::Result<()> {
    let shelf = Shelf::of(paths);
    shelf
        .left_by(&whose(record))
        .map(|_| ())
        .map_err(std::io::Error::other)
}

fn is_own(record: &Installed, one: &Waits) -> bool {
    matches!(&one.by, By::Plugin(by) if *by == whose(record))
}

fn folder_reached(
    now: &Session,
    record: &Installed,
    permission: &str,
    folder: Option<FolderId>,
) -> bool {
    let state = &now.state;
    let folders = folders_up(state, folder);
    let there = folder.is_none_or(|at| state.folders.contains_key(&at));
    let target = Target::Doc {
        folders: &folders,
        root: folder
            .filter(|at| agents::holds_folder(state, *at))
            .map(|_| Root::Agents),
        held_back: folder.is_some_and(|at| state.folder_away(at)),
        kind: Types::DOC,
    };
    there && reaches(record, permission, target)
}

fn with_agents(now: &Session, proposed: Vec<awaiting::Card>) -> Vec<Waits> {
    let of_agents = awaiting::of_agents(&now.state, &now.config.device_id);
    let proposed = proposed.into_iter().map(Waits::from);
    proposed.chain(of_agents).collect()
}

/// What a proposal has to be when it is made, and still be when the person says yes to it.
fn fits_a_change(
    now: &Session,
    (record, permission): (&Installed, &str),
    kept: &Paper,
    (was, will): (&str, &str),
) -> Result<(), Fault> {
    // Not every permission can be given over the folder of assistants; whoever may propose there was let in by the person.
    let door = match holds_root(record, permission, Root::Agents) {
        true => permission,
        false => PROPOSE,
    };
    open_to_change(now, Some((record, door)), kept).and_then(|opened| {
        let class = policy::class_held(&now.paths.docs(), &now.state, kept);
        stays_as_it_is(opened, class, (was, will), Ideas::AsTheyAre)
    })?;
    match Card::of(was).is_some() && agents::proposable(was, will).is_err() {
        true => Err(Refused::Unfit.into()),
        false => Ok(()),
    }
}

fn fits_something_new(
    now: &Session,
    record: &Installed,
    folder: Option<FolderId>,
    text: &str,
) -> Result<(), Fault> {
    if agents::claimed(text) || !own_kinds(text, &record.id) {
        return Err(Refused::Unfit.into());
    }
    if let Some(at) = folder {
        crate::folder_open(&now.state, at, true).map_err(refused)?;
    }
    crate::answers::placing::may_make(now, folder, None, Making::Doc)
        .map_err(|_| Refused::Unfit.into())
}

/// Words Tisty brings for a plugin under another of its permissions, to wait here for the person.
pub struct Brought<'a> {
    pub record: &'a Installed,
    /// The permission they come under. Without it, or out of its reach, neither do they wait nor can they be taken.
    pub through: &'static str,
    /// The document they change, with the words both sides last agreed on; or the folder for a new one, and none.
    pub of: Option<&'a Kept>,
    pub since: Option<&'a str>,
    pub text: &'a str,
    pub why: Option<&'a str>,
    /// The name of an earlier one of the same plugin that these replace.
    pub instead: Option<&'a str>,
    /// What another program does with the file a yes would write them in, for the person to be told.
    pub taken: Option<PlaceUse>,
}

/// Leaves them waiting and gives their name; none when both sides say the same. `laid` tells the window.
#[allow(dead_code)]
pub fn wait(now: &Session, brought: &Brought<'_>) -> Result<Option<String>, Fault> {
    let Brought {
        record, through, ..
    } = *brought;
    let text = docs::settled(body(brought.text)?);
    match (brought.of, brought.since) {
        (Some(Kept::Doc(id)), Some(_)) => {
            let there = now.state.docs.get(id);
            let kept = there
                .filter(|kept| within(now, record, through, Place::In(kept)))
                .ok_or(Refused::Missing)?;
            let was = docs::read(&now.paths.docs(), &kept.file).map_err(unread)?;
            if was == text {
                return agreed(now, brought);
            }
            fits_a_change(now, (record, through), kept, (&was, &text))?;
        }
        (Some(Kept::Folder(_)) | None, None) => {
            let folder = match brought.of {
                Some(Kept::Folder(id)) => Some(*id),
                _ => None,
            };
            if !within(now, record, through, Place::Into(folder)) {
                return Err(Refused::Missing.into());
            }
            fits_something_new(now, record, folder, &text)?;
        }
        _ => return Err(Refused::Unfit.into()),
    }
    let base = brought.since.map(docs::settled);
    let since = base.as_deref().map(print_of_text);
    let why = brought.why.map(veiled_text);
    let asking = Proposing {
        by: &whose(record),
        of: brought.of,
        text: &text,
        now: base.as_deref(),
        read: since.as_deref(),
        why: why.as_deref(),
        at: jiff::Timestamp::now(),
        through: Some(through),
        taken: brought.taken.and_then(taken_as),
        instead: brought.instead.and_then(proposed_as),
    };
    match Shelf::of(&now.paths).propose(&asking).map_err(failed)? {
        Proposed::As(id) => Ok(Some(Name::Proposed(id).to_string())),
        Proposed::Same => agreed(now, brought),
        Proposed::Changed | Proposed::Unfit => Err(Refused::Unfit.into()),
        Proposed::TooLong => Err(Refused::TooBig.into()),
        Proposed::Full => Err(Refused::Full.into()),
    }
}

// Both sides say the same, so what waited before has nothing left to ask.
fn agreed(now: &Session, brought: &Brought<'_>) -> Result<Option<String>, Fault> {
    if let Some(old) = brought.instead {
        unwait(now, brought.record, old)?;
    }
    Ok(None)
}

/// How what it left waiting ended, even with Tisty closed in between. What cannot be read now is asked again later.
pub fn became(now: &Session, record: &Installed, name: &str) -> Result<Became, Fault> {
    match proposed_as(name) {
        Some(id) => Shelf::of(&now.paths)
            .became(id, &whose(record))
            .map_err(failed),
        None => Ok(Became::Gone),
    }
}

/// Whoever left it waiting has noted how it ended.
#[allow(dead_code)]
pub fn heard(now: &Session, record: &Installed, name: &str) -> Result<(), Fault> {
    match proposed_as(name) {
        Some(id) => Shelf::of(&now.paths)
            .heard(id, &whose(record))
            .map_err(failed),
        None => Ok(()),
    }
}

/// What something that waits says, for who may be shown it. To be covered by whoever hands it on.
pub fn words(now: &Session, record: &Installed, name: &str) -> Result<String, Fault> {
    let name: Name = name.parse().map_err(|()| Refused::Missing)?;
    let shelf = Shelf::of(&now.paths);
    let all = with_agents(now, shelf.cards().map_err(failed)?);
    let mut all = all.iter().filter(|one| one.name == name);
    if !all.any(|one| shown(now, record, one)) {
        return Err(Refused::Missing.into());
    }
    // It may be several files, and none of them is what waits by itself.
    if let Name::AgentDraft(_) = name {
        return Err(Refused::Unfit.into());
    }
    words_of(now, &name).ok_or_else(|| Refused::Missing.into())
}

/// Of a proposal alone: a draft may be several files, and a call is no words.
fn words_of(now: &Session, name: &Name) -> Option<String> {
    match name {
        Name::Proposed(id) => Shelf::of(&now.paths).read(*id).map(|one| one.text),
        Name::AgentChange(id) => now.state.proposals.get(id).map(|one| one.body.clone()),
        Name::AgentDraft(_) | Name::Called(_) | Name::Other(_) => None,
    }
}

/// What the headers of the words that wait say: those of the document, and those its words begin with.
fn headers_told(
    session: &Mutex<Session>,
    record: &Installed,
    one: &Waits,
) -> (Option<FieldsRead>, Option<FieldsRead>) {
    let text = readable(&held(session), record, one);
    let Some(text) = text.as_deref().map(fields::covered) else {
        return (None, None);
    };
    let said = |all: Option<FieldsRead>| all.filter(|all| !all.0.is_empty());
    (said(fields::of(&text)), said(fields::in_the_words(&text)))
}

/// Whoever may be shown those words may be told their headers, unless a yes would leave a type kept from the plugin.
fn readable(now: &Session, record: &Installed, one: &Waits) -> Option<String> {
    if !shown(now, record, one) {
        return None;
    }
    let (id, folder, page_of) = match place_of(now, one)? {
        Place::In(kept) => (kept.id, kept.folder, kept.page_of),
        Place::Into(folder) => (ulid::Ulid::generate(), folder, None),
    };
    let text = whole(now, one)?;
    let made = Paper {
        page_of,
        ..would_be(now, id, folder, &text)?
    };
    let told = match one.name {
        // No call shows a plugin the words of one that waits, so they are told as those of a document are.
        Name::Called(_) => may_read(now, record, &made),
        _ => follows(now, record, Place::In(&made)),
    };
    told.then_some(text)
}

/// None when what waits is no whole document, or is no longer what was listed.
fn whole(now: &Session, one: &Waits) -> Option<String> {
    match one.name {
        Name::AgentDraft(id) => {
            let draft = now.state.drafts.get(&id);
            let made = &draft.filter(|draft| draft.print == one.print)?.made;
            let whom = agents::suggested(made)?;
            let docs = agents::documents(made, &whom, &now.config.device_id).ok()?;
            docs.into_iter().next().map(|(_, body)| body)
        }
        Name::Called(id) => {
            let shelf = Shelf::of(&now.paths);
            let call = shelf.call(id).filter(|call| call.docs.is_empty())?;
            calls::sent(&shelf, &call)
        }
        Name::AgentChange(id) => {
            let change = now.state.proposals.get(&id);
            change.filter(|change| change.print == one.print)?;
            words_of(now, &one.name)
        }
        Name::Proposed(_) | Name::Other(_) => words_of(now, &one.name),
    }
}

/// It takes back what it left, as when both sides came to say the same.
#[allow(dead_code)]
pub fn unwait(now: &Session, record: &Installed, name: &str) -> Result<bool, Fault> {
    match proposed_as(name) {
        Some(id) => calls::take_back(&Shelf::of(&now.paths), id, record).map_err(failed),
        None => Ok(false),
    }
}

/// The document made from it, for who may read it: a new one takes the id of its proposal, and a call says which it made.
fn made(now: &Session, record: &Installed, name: &str) -> Result<Vec<Thing>, Fault> {
    let id = match name.parse() {
        Ok(Name::Called(id)) => Shelf::of(&now.paths)
            .made(id, &whose(record))
            .map_err(failed)?,
        _ => proposed_as(name),
    };
    told_if_read(now, record, id.and_then(|id| now.state.docs.get(&id)))
}

/// Nothing here keeps which document came out of the draft of an agent, so whoever settled it says which.
fn made_of_draft(
    now: &Session,
    record: &Installed,
    name: &str,
    file: &str,
) -> Result<Vec<Thing>, Fault> {
    match name.parse() {
        Ok(Name::AgentDraft(_)) => told_if_read(now, record, doc_named(&now.state, file)),
        _ => Err(Refused::Missing.into()),
    }
}

fn told_if_read(
    now: &Session,
    record: &Installed,
    kept: Option<&Paper>,
) -> Result<Vec<Thing>, Fault> {
    let kept = kept.filter(|kept| doc_reached(&now.state, record, kept));
    kept.map(|kept| {
        let said = serde_json::json!({ "doc": kept.file });
        serde_json::from_value(said).map_err(|_| Refused::Failed.into())
    })
    .into_iter()
    .collect()
}

fn proposed_as(name: &str) -> Option<ulid::Ulid> {
    match name.parse() {
        Ok(Name::Proposed(id) | Name::Called(id)) => Some(id),
        _ => None,
    }
}

impl Desk<'_> {
    fn answered(&self, name: &str, args: &Value) -> Result<Value, Fault> {
        match name {
            "reviews.propose" => said(&self.proposed(&read(args)?)?),
            "reviews.list" => said(&self.listed(read(args)?)?),
            "reviews.open" => said(&self.opened(&read(args)?)?),
            "reviews.drop" => said(&self.dropped(&read(args)?)?),
            "reviews.outcome" => said(&self.ended(&read(args)?)?),
            _ => Err(Refused::Unknown.into()),
        }
    }

    fn proposed(&self, asked: &ReviewsPropose) -> Result<Settled, Fault> {
        let text = docs::settled(body(asked.text.as_str())?);
        let read = asked.print.0.as_deref();
        let (shelf, of, was) = {
            let now = held(self.session);
            let (of, was) = match &asked.of.0 {
                None => (self.for_a_folder(&now, None, &text, read)?, None),
                Some(Thing::Folder { folder }) => {
                    (self.for_a_folder(&now, Some(folder.0), &text, read)?, None)
                }
                Some(Thing::Doc {
                    doc,
                    entry: None,
                    version: None,
                }) => {
                    let (of, was) = self.over_a_doc(&now, doc.as_str(), &text, read)?;
                    (Some(of), Some(was))
                }
                Some(_) => return Err(Refused::Unfit.into()),
            };
            (Shelf::of(&now.paths), of, was)
        };
        if (self.stopped)() {
            return Err(Refused::Cancelled.into());
        }
        let why = asked.why.0.as_ref().map(|why| veiled_text(why.as_str()));
        let asking = Proposing {
            by: &whose(self.record),
            of: of.as_ref(),
            text: &text,
            now: was.as_deref(),
            read: read.filter(|_| self.reads()),
            why: why.as_deref(),
            at: jiff::Timestamp::now(),
            through: None,
            taken: None,
            instead: None,
        };
        let (answer, review) = match shelf.propose(&asking).map_err(failed)? {
            Proposed::As(id) => (Outcome::Waiting, Some(Name::Proposed(id).to_string())),
            Proposed::Same => (Outcome::Done, None),
            Proposed::Changed => return Err(Refused::Changed.into()),
            Proposed::TooLong => return Err(Refused::TooBig.into()),
            Proposed::Full => return Err(Refused::Full.into()),
            Proposed::Unfit => return Err(Refused::Unfit.into()),
        };
        Ok(settled(answer, review))
    }

    fn for_a_folder(
        &self,
        now: &Session,
        folder: Option<FolderId>,
        text: &str,
        read: Option<&str>,
    ) -> Result<Option<Kept>, Fault> {
        if read.is_some() {
            return Err(Fault::invalid("print"));
        }
        if !within(now, self.record, PROPOSE, Place::Into(folder)) {
            return Err(Refused::Missing.into());
        }
        fits_something_new(now, self.record, folder, text)?;
        Ok(folder.map(Kept::Folder))
    }

    /// Whether it may read what it proposes over, which `within` already asks of who holds it. Without it, neither a refusal
    /// nor an answer tells it whether what it guessed is what a document says.
    fn reads(&self) -> bool {
        holds(self.record, DOCS)
    }

    /// By its own words, whatever document they were for.
    fn never_fits(&self, text: &str) -> bool {
        let let_in = holds_root(self.record, PROPOSE, Root::Agents);
        agents::claimed(text) && !let_in
            || Card::of(text).is_some() && agents::proposable(text, text).is_err()
    }

    fn over_a_doc(
        &self,
        now: &Session,
        doc: &str,
        text: &str,
        read: Option<&str>,
    ) -> Result<(Kept, String), Fault> {
        let read = read.ok_or_else(|| Fault::invalid("print"))?;
        let kept = doc_named(&now.state, doc)
            .filter(|kept| within(now, self.record, PROPOSE, Place::In(kept)))
            .ok_or(Refused::Missing)?;
        let was = docs::read(&now.paths.docs(), &kept.file).map_err(unread)?;
        let print = print_of_text(&was);
        match self.reads() {
            true if print != read => return Err(Fault::changed(print)),
            true => fits_a_change(now, (self.record, PROPOSE), kept, (&was, text))?,
            // Refused for what the document is, it would learn that; the yes judges it again and the window says why.
            false if self.never_fits(text) => return Err(Refused::Unfit.into()),
            false => {}
        }
        Ok((Kept::Doc(kept.id), was))
    }

    fn listed(&self, asked: ReviewsList) -> Result<Listed<ReviewCard>, Fault> {
        let after = match &asked.after.0 {
            Some(said) => Some(
                said.as_str()
                    .parse::<After>()
                    .map_err(|()| Fault::invalid("after"))?,
            ),
            None => None,
        };
        let with_fields = asked.fields.0 == Some(true);
        let kinds: Option<Vec<ReviewKind>> = asked.kinds.0.map(|all| all.into_iter().collect());
        let shelf = Shelf::of(&held(self.session).paths);
        let proposed = shelf.cards().map_err(failed)?;
        let clashes = (kinds.as_ref()).is_none_or(|all| all.contains(&ReviewKind::Clash));
        // The files are looked at with nothing held.
        let torn = match clashes {
            true => torn(self.session, self.record),
            false => Ok(Vec::new()),
        };
        let only_those = (kinds.as_ref()).is_some_and(|all| *all == [ReviewKind::Clash]);
        let torn = match torn {
            // A book of mirrors nobody can read hides nothing else that waits.
            Err(why) if !only_those => {
                let why = Fact::Why(format!("{why:?}"));
                witness::warn(
                    channel::STORE,
                    "what clashes in the mirrors of a plugin could not be listed",
                    &[("why", why)],
                );
                Vec::new()
            }
            torn => torn?,
        };
        let (cards, next) = {
            let now = held(self.session);
            let (only, told) = match &asked.of.0 {
                Some(of) => self.only(&now, of).map(|(only, told)| (Some(only), told))?,
                None => (None, true),
            };
            let calls = calls::shown_to(&now, self.record).map_err(failed)?;
            let called = |one: &Waits| match one.name {
                Name::Called(id) => calls.iter().find(|call| call.id == id),
                _ => None,
            };
            let may_see = |one: &Waits| {
                if let Some(call) = called(one) {
                    return kinds
                        .as_ref()
                        .is_none_or(|all| all.contains(&kind_said(one.kind)))
                        && only.as_ref().is_none_or(|only| only.holds_any(&now, call));
                }
                place_of(&now, one).is_some_and(|place| {
                    kinds
                        .as_ref()
                        .is_none_or(|all| all.contains(&kind_said(one.kind)))
                        && only.as_ref().is_none_or(|only| only.holds(&now, place))
                }) && shown(&now, self.record, one)
            };
            let mut all = with_agents(&now, proposed);
            all.extend(
                calls
                    .iter()
                    .map(|call| calls::waits(&now, self.record, call.clone())),
            );
            all.extend(torn.iter().filter_map(torn_waits));
            // With no reading, whether that is there is told only of what it proposed something for.
            let unread = only.as_ref().filter(|_| !told);
            let there = |only: &Only, one: &Waits| {
                if let Some(call) = called(one) {
                    return only.holds_any(&now, call);
                }
                place_of(&now, one).is_some_and(|place| only.holds(&now, place))
                    && shown(&now, self.record, one)
            };
            if unread.is_some_and(|only| !all.iter().any(|one| there(only, one))) {
                return Err(Refused::Missing.into());
            }
            let page = awaiting::listed(&now.state, all, may_see, after.as_ref(), A_PAGE);
            let cards = page.waits.into_iter().map(|one| {
                let (mut card, words) = self.card(&now, &one)?;
                if let Some(one) = torn.iter().find(|torn| torn.review == card.review) {
                    card.of = Some(one.of.clone());
                    card.mirror = Some(one.mirror.clone());
                    card.place = Some(one.place.clone());
                }
                Ok((card, words, one))
            });
            (cards.collect::<Result<Vec<_>, Fault>>()?, page.next)
        };
        // The words are read with nothing held: many long ones take a while.
        let mut items = Vec::new();
        for (mut card, words, one) in cards {
            if (self.stopped)() {
                return Err(Refused::Cancelled.into());
            }
            let (notes, kind) = words.told(&shelf, self.record);
            card.notes = notes;
            if card.kind == ReviewKind::New {
                card.doc_kind = Some(kind);
            }
            if with_fields {
                (card.fields, card.words_fields) = headers_told(self.session, self.record, &one);
            }
            let file = torn.iter().find(|torn| torn.review == card.review);
            (card.before, card.signs) = match file {
                Some(torn) => (None, torn.file.as_ref().and_then(weighed::of_a_file)),
                None => weighed::of_words(self.session, self.record, &one),
            };
            items.push(card);
        }
        Ok(Listed {
            items,
            next: next.map(|next| next.to_string()),
        })
    }

    /// Also whether it is told of all that waits there, and not only of its own.
    fn only(&self, now: &Session, of: &Thing) -> Result<(Only, bool), Fault> {
        let (only, place) = match of {
            Thing::Doc {
                doc,
                entry: None,
                version: None,
            } => {
                let kept = doc_named(&now.state, doc.as_str()).ok_or(Refused::Missing)?;
                (Only::Doc(kept.id), Place::In(kept))
            }
            Thing::Folder { folder } => (
                Only::Folder(folder.0.to_string()),
                Place::Into(Some(folder.0)),
            ),
            _ => return Err(Refused::Unfit.into()),
        };
        let told = told_there(now, self.record, place);
        match told || follows(now, self.record, place) {
            true => Ok((only, told)),
            false => Err(Refused::Missing.into()),
        }
    }

    /// Its notes are told apart, once its words are read.
    fn card(&self, now: &Session, one: &Waits) -> Result<(ReviewCard, Words), Fault> {
        let lang = native::lang(now.locale.as_deref());
        let place = place_of(now, one);
        let title = Some(veiled_text(&one.title)).filter(|title| !title.trim().is_empty());
        let kept = match place {
            Some(Place::In(kept)) => Some(kept).filter(|kept| may_read(now, self.record, kept)),
            _ => None,
        };
        let called = kept.and_then(|kept| kept.title.as_deref().map(veiled_text));
        let called = called.or_else(|| title.clone());
        let called = called.unwrap_or_else(|| native::text(lang, "reviewUntitled").to_owned());
        let key = match one.kind {
            Kind::New => "reviewNew",
            Kind::Clash => "reviewClash",
            Kind::Change | Kind::Leaving => "reviewChange",
        };
        let card = ReviewCard {
            review: one.name.to_string(),
            kind: kind_said(one.kind),
            doc_kind: kept.map(|kept| cards::kind(&now.state, self.record, kept)),
            of: place.map(thing).transpose()?.flatten(),
            by: made_by(&one.by),
            computer: computer_of(now, &one.by),
            at: one.at.to_string(),
            said: native::with(lang, key, &[("name", &called)]),
            title,
            // With no key it is still told that it waits, with a print that opens nothing.
            print: told_print(now, one).unwrap_or_default(),
            why: one.why.as_deref().map(veiled_text),
            notes: Vec::new(),
            mine: is_own(self.record, one),
            mirror: None,
            place: None,
            fields: None,
            words_fields: None,
            before: None,
            signs: None,
        };
        Ok((card, Words::of(now, self.record, one, kept, lang)))
    }

    /// What the window is to show. Nothing of it reaches the plugin.
    fn opened(&self, asked: &ReviewsOpen) -> Result<Opening, Fault> {
        let name: Name = asked
            .review
            .as_str()
            .parse()
            .map_err(|()| Refused::Missing)?;
        if let Name::Other(_) = name {
            return may_open(self.session, self.record, asked)
                .map(|review| Opening::Clash { review });
        }
        let now = held(self.session);
        let proposed = Shelf::of(&now.paths).cards().map_err(failed)?;
        let calls = calls::shown_to(&now, self.record).map_err(failed)?;
        let calls = calls
            .into_iter()
            .map(|call| calls::waits(&now, self.record, call));
        let one = with_agents(&now, proposed)
            .into_iter()
            .chain(calls)
            .filter(|one| one.of.as_ref().is_none_or(|of| now.state.thing_stands(of)))
            .find(|one| one.name == name)
            .filter(|one| shown(&now, self.record, one))
            .ok_or(Refused::Missing)?;
        if let Some(seen) = &asked.print.0
            && *seen != told_print(&now, &one)?
        {
            return Err(Refused::Changed.into());
        }
        let print = one.print;
        Ok(match one.name {
            Name::Proposed(_) => Opening::Proposed {
                review: name.to_string(),
            },
            Name::Called(_) => Opening::Call {
                review: name.to_string(),
            },
            Name::AgentChange(id) => Opening::Change {
                file: now
                    .state
                    .docs
                    .get(&id)
                    .map(|kept| kept.file.clone())
                    .ok_or(Refused::Missing)?,
                print,
            },
            Name::AgentDraft(id) => Opening::Draft {
                id: id.to_string(),
                print,
            },
            Name::Other(_) => return Err(Refused::Missing.into()),
        })
    }

    /// How what it proposed itself ended, and nothing of what the person saw or wrote.
    fn ended(&self, asked: &ReviewsOutcome) -> Result<ReviewOutcome, Fault> {
        let name = asked.review.as_str();
        let now = held(self.session);
        let answer = match became(&now, self.record, name)? {
            Became::Waits => Outcome::Waiting,
            Became::Taken => Outcome::Done,
            Became::Left => Outcome::Declined,
            Became::Gone => return Err(Refused::Missing.into()),
        };
        let things = match answer {
            Outcome::Done => made(&now, self.record, name)?,
            _ => Vec::new(),
        };
        Ok(ReviewOutcome { answer, things })
    }

    fn dropped(&self, asked: &ReviewsDrop) -> Result<Settled, Fault> {
        let id = proposed_as(asked.review.as_str()).ok_or(Refused::Missing)?;
        let shelf = Shelf::of(&held(self.session).paths);
        match calls::take_back(&shelf, id, self.record).map_err(failed)? {
            true => Ok(settled(Outcome::Done, None)),
            false => Err(Refused::Missing.into()),
        }
    }
}

/// What a plugin asked to be told of, already in its reach.
enum Only {
    Doc(tisty_core::model::DocId),
    Folder(String),
}

impl Only {
    /// A call is of every document it would change, and of where it puts them.
    fn holds_any(&self, now: &Session, call: &awaiting::Called) -> bool {
        let mut docs = call.docs.keys().filter_map(|id| now.state.docs.get(id));
        docs.any(|kept| self.holds(now, Place::In(kept)))
            || call
                .folder
                .is_some_and(|at| self.holds(now, Place::Into(Some(at))))
    }

    fn holds(&self, now: &Session, place: Place<'_>) -> bool {
        match (self, place) {
            (Self::Doc(id), Place::In(kept)) => kept.id == *id,
            (Self::Doc(_), Place::Into(_)) => false,
            (Self::Folder(at), place) => {
                let folder = match place {
                    Place::In(kept) => kept.folder,
                    Place::Into(folder) => folder,
                };
                folders_up(&now.state, folder).contains(at)
            }
        }
    }
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "waits", rename_all = "camelCase")]
enum Opening {
    Proposed {
        review: String,
    },
    Call {
        review: String,
    },
    Change {
        file: String,
        print: String,
    },
    Draft {
        id: String,
        print: String,
    },
    /// Of a mirror of its own.
    Clash {
        review: String,
    },
}

fn said<T: Serialize>(value: &T) -> Result<Value, Fault> {
    Ok(tisty_plugin::calls::json(value)?)
}

fn settled(answer: Outcome, review: Option<String>) -> Settled {
    Settled {
        answer,
        things: Vec::new(),
        print: None,
        review,
    }
}

fn kind_said(kind: Kind) -> ReviewKind {
    match kind {
        Kind::Change => ReviewKind::Change,
        Kind::New => ReviewKind::New,
        Kind::Clash => ReviewKind::Clash,
        Kind::Leaving => ReviewKind::Leaving,
    }
}

fn thing(place: Place<'_>) -> Result<Option<Thing>, Fault> {
    let said = match place {
        Place::In(kept) => json!({ "doc": kept.file }),
        Place::Into(Some(folder)) => json!({ "folder": folder.to_string() }),
        Place::Into(None) => return Ok(None),
    };
    serde_json::from_value(said).map_err(|_| Refused::Failed.into())
}

fn made_by(by: &By) -> MadeBy {
    let (kind, via) = match by {
        By::Plugin(whose) => (Maker::Plugin, Some(through_plugin(&whose.plugin))),
        By::Removed(plugin) => (Maker::Plugin, Some(through_plugin(plugin))),
        By::Agent { via, .. } => (Maker::Agent, via.clone()),
        By::Outside => (Maker::Outside, None),
    };
    MadeBy {
        kind,
        name: via.as_deref().map(hand_named),
    }
}

/// What a plugin proposes waits only where it ran; an assistant says which computer it lives on.
fn computer_of(now: &Session, by: &By) -> Option<ReviewComputer> {
    let on = match by {
        By::Plugin(_) | By::Removed(_) => return Some(ReviewComputer::This),
        By::Agent { on, .. } => now.state.hosts.get(on)?,
        By::Outside => return None,
    };
    Some(match *on == now.config.device_id {
        true => ReviewComputer::This,
        false => ReviewComputer::Another,
    })
}

/// What the notes of one that waits are worked out from, taken out of the session.
struct Words {
    said: Said,
    /// The document it would change, only for who may read it: that it changed tells what became of another proposal.
    doc: Option<(std::path::PathBuf, String)>,
    lang: &'static str,
}

enum Said {
    /// Its own files tell it.
    Kept(ulid::Ulid),
    Known {
        taken: Option<Taken>,
        base: Option<String>,
    },
    /// Whether the text it sends runs and the type that gives, and every document of it with what each said, only for who
    /// may read them all.
    Called {
        runs: bool,
        kind: String,
        docs: Vec<(std::path::PathBuf, String, String)>,
    },
}

fn taken_as(takes: PlaceUse) -> Option<Taken> {
    match takes {
        PlaceUse::Obeyed => Some(Taken::Obeyed),
        PlaceUse::Runnable => Some(Taken::Run),
        PlaceUse::Read | PlaceUse::In | PlaceUse::Out => None,
    }
}

// The folder of assistants has its own round, which writes these in a file that an assistant runs.
fn assistants_run(text: &str) -> bool {
    Card::of(text).is_some_and(|card| card.kind == Written::Hook)
}

/// What another program would do with what a yes leaves.
pub(super) fn taken_of(card: &awaiting::Card, text: &str) -> Option<Taken> {
    match assistants_run(text) {
        true => Some(Taken::Run),
        false => card.taken,
    }
}

impl Words {
    fn of(
        now: &Session,
        record: &Installed,
        one: &Waits,
        read: Option<&Paper>,
        lang: &'static str,
    ) -> Self {
        let known = |runs: bool, base| Said::Known {
            taken: runs.then_some(Taken::Run),
            base,
        };
        let said = match &one.name {
            Name::Proposed(id) => Said::Kept(*id),
            Name::AgentChange(id) => match now.state.proposals.get(id) {
                Some(one) => known(assistants_run(&one.body), one.base.clone()),
                None => known(false, None),
            },
            Name::Called(id) => {
                let shelf = Shelf::of(&now.paths);
                let call = shelf.call(*id);
                let sent = (call.as_ref()).and_then(|call| calls::sent(&shelf, call));
                let sent = sent.unwrap_or_default();
                Said::Called {
                    runs: assistants_run(&sent),
                    kind: kind_of(record, &sent),
                    docs: call
                        .filter(|call| calls::reads(now, record, call))
                        .map_or_else(Vec::new, |call| calls::files(now, &call)),
                }
            }
            Name::AgentDraft(id) => {
                let draft = now.state.drafts.get(id);
                known(
                    draft.is_some_and(|one| one.made.kind == Written::Hook.word()),
                    None,
                )
            }
            Name::Other(_) => known(false, None),
        };
        let doc = read.filter(|_| one.kind == Kind::Change);
        Self {
            said,
            doc: doc.map(|kept| (now.paths.docs(), kept.file.clone())),
            lang,
        }
    }

    /// Also of what type they are, by themselves.
    fn told(self, shelf: &Shelf, record: &Installed) -> (Vec<String>, String) {
        let mut moved = false;
        let (taken, base, kind) = match self.said {
            Said::Kept(id) => match shelf.read(id) {
                Some(one) => (
                    taken_of(&one.card, &one.text),
                    one.card.base,
                    kind_of(record, &one.text),
                ),
                None => (None, None, "doc".to_owned()),
            },
            // The header Tisty writes in what an agent drafts gives it no other type.
            Said::Known { taken, base } => (taken, base, "doc".to_owned()),
            Said::Called {
                mut runs,
                kind,
                docs,
            } => {
                for (at, file, said) in docs {
                    if let Ok(says) = docs::read(&at, &file) {
                        moved |= print_of_text(&says) != said;
                        runs |= assistants_run(&says);
                    }
                }
                let taken = if runs { Taken::Run } else { Taken::Obeyed };
                (Some(taken), None, kind)
            }
        };
        let stale = self.doc.zip(base).is_some_and(|((docs, file), base)| {
            docs::read(&docs, &file).is_ok_and(|says| print_of_text(&says) != base)
        }) || moved;
        let taken = taken.map(|taken| match taken {
            Taken::Obeyed => "reviewObeyed",
            Taken::Run => "reviewRuns",
        });
        let keys = stale.then_some("reviewStale").into_iter().chain(taken);
        let notes = keys.map(|key| native::text(self.lang, key).to_owned());
        (notes.collect(), kind)
    }
}

/// As a list of documents would say it of one that says that.
fn kind_of(record: &Installed, text: &str) -> String {
    let mark = format!("{}/", record.id);
    let own = || {
        kinds_in(text)
            .into_iter()
            .find(|one| one.starts_with(&mark))
    };
    match (front::diary(text), front::brainstorm(text)) {
        (true, _) => "diary".to_owned(),
        (false, true) => "ideas".to_owned(),
        (false, false) => own().unwrap_or_else(|| "doc".to_owned()),
    }
}

#[cfg(test)]
#[path = "reviews_test.rs"]
mod tests;
