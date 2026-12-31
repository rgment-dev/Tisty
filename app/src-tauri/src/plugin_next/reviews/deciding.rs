//! What waits, as the person sees it, and the only yes and no there are to it.
use std::collections::BTreeMap;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use tisty_core::api::documents::awaiting::{
    self, Landing, Lands, NotLanded, Proposal, Shelf, Shown, Taken,
};
use tisty_core::api::documents::docs::{self, BODY_AT_MOST};
use tisty_core::api::documents::history::{LINES_AT_MOST, Side, between, by_lines};
use tisty_core::api::documents::merge::{Pick, lines::Hand};
use tisty_core::api::mcp::agent::veils_in;
use tisty_core::api::syncing::agents;
use tisty_core::event::{Thing, Way, Whence, Whose};
use tisty_core::model::{FolderId, Kept};
use tisty_core::paths::Paths;
use tisty_core::witness::channel;
use tisty_plugin::calls::{Fault, Refused};
use tisty_plugin::record::Installed;
use tisty_plugin::watching::REVIEWS;
use ulid::Ulid;

use super::{
    PROPOSE, Place, calls, fits_a_change, fits_something_new, made, made_of_draft, taken_of, whose,
    within,
};
use crate::answers::agent_changes::veiled_text;
use crate::answers::agents_sync::Line;
use crate::answers::papers::{made_as, written_by_hand};
use crate::plugin_bridge::proposed::plain_to_see;
use crate::plugin_next::live;
use crate::plugins::kept::approved::Approved;
use crate::plugins::kept::talked::converses;
use crate::plugins::kept::who::provenance_name;
use crate::plugins::running::capture::only;
use crate::to_window::{wrote_beyond, wrote_in};
use crate::viewing::Stirred;
use crate::{Answer, Refusal, Session, blamed, held};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Picked {
    Mine,
    Theirs,
    Both,
}

/// What stays around a change is shown with it only while it is not a book.
const LINES_SHOWN: usize = 3 * LINES_AT_MOST;

impl From<Picked> for Pick {
    fn from(one: Picked) -> Self {
        match one {
            Picked::Mine => Self::Mine,
            Picked::Theirs => Self::Theirs,
            Picked::Both => Self::Both,
        }
    }
}

fn picks_of(all: Option<Vec<Picked>>) -> Vec<Pick> {
    all.unwrap_or_default()
        .into_iter()
        .map(Pick::from)
        .collect()
}

/// A place where both sides wrote something else.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Torn {
    was: String,
    mine: String,
    theirs: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Stands {
    /// Nobody touched it since, or it is something new.
    Takes,
    /// Somebody wrote there since, and both fit.
    Joins,
    /// Both wrote in the same lines: the person picks.
    Torn,
    /// It says so already.
    There,
    /// What it would change is gone.
    Lost,
}

/// What a yes would leave, for the window to show whole: it hands back `text` and `over` with the yes.
#[derive(Debug, PartialEq, Serialize)]
pub struct Leaves {
    pub(super) text: String,
    pub(super) over: Option<String>,
    uneven: bool,
    pub(super) looked: Looked,
}

/// All of what changes, one way or the other: the yes is only for words the person had in front.
#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Looked {
    /// Side by side, line by line, with what stays as it is around them.
    pub(crate) lines: Vec<Line>,
    pub(super) only_endings: bool,
    /// The lines end another way too, beside what changes in them.
    endings: bool,
    /// What goes and what comes, each whole, where they are too many lines to set side by side.
    pub(super) long: Option<Long>,
    #[serde(skip)]
    veiled: bool,
}

impl Looked {
    pub(crate) fn veiled(&self) -> bool {
        self.veiled
    }

    pub(crate) fn is_long(&self) -> bool {
        self.long.is_some()
    }

    /// With all of a text where nothing in it changes.
    pub(crate) fn whole(self, text: &str, bared: bool) -> Self {
        let all = looked("", text, bared);
        let stays = |line: Line| Line {
            side: "same",
            ..line
        };
        Self {
            lines: all.lines.into_iter().map(stays).collect(),
            long: all.long,
            veiled: all.veiled,
            ..self
        }
    }
}

#[derive(Debug, PartialEq, Serialize)]
pub(crate) struct Long {
    pub(super) goes: String,
    pub(super) comes: String,
}

/// Compared with nothing covered, so a line whose secret changes is told as one that does.
pub(crate) fn looked(was: &str, will: &str, bared: bool) -> Looked {
    let (was, will) = (plain(was), plain(will));
    let mut veils = veils_in(&was);
    veils.extend(veils_in(&will));
    let mut veiled = false;
    let mut said = |text: String| match veils.get(&text) {
        Some(veil) if !bared => {
            veiled = true;
            veil.clone()
        }
        _ => text,
    };
    let told = by_lines(was.as_bytes(), will.as_bytes());
    let moves = told.gone + told.came > 0;
    let too_many = told.cut || told.lines.len() > LINES_SHOWN;
    let long = (moves && too_many).then(|| {
        let (goes, comes) = between(was.as_bytes(), will.as_bytes());
        let mut whole = |all: Vec<String>| {
            let all: Vec<String> = all.into_iter().map(&mut said).collect();
            all.join("\n")
        };
        Long {
            goes: whole(goes),
            comes: whole(comes),
        }
    });
    let lines = match moves && !too_many {
        true => told.lines,
        false => Vec::new(),
    };
    let lines = lines.into_iter().map(|line| Line {
        side: match line.side {
            Side::Same => "same",
            Side::Gone => "tisty",
            Side::Came => "file",
        },
        text: said(line.text),
    });
    Looked {
        lines: lines.collect(),
        only_endings: !moves && was != will,
        endings: moves && told.untold,
        long,
        veiled,
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewShown {
    review: String,
    /// The name of the plugin it comes from, or its id when that very one is not here.
    by: String,
    /// Which one that is and who answers for it, while it is here.
    from: Option<Origin>,
    /// What the document is called now, or what the new one would be.
    title: String,
    /// The folder something new would go in.
    folder: Option<String>,
    new: bool,
    why: Option<String>,
    at: String,
    print: String,
    pub(super) stands: Stands,
    pub(super) torn: Vec<Torn>,
    pub(super) leaves: Option<Leaves>,
    /// Why it can only be left.
    pub(super) shut: Option<Refusal>,
    /// A line that carries a secret is covered in what is shown.
    pub(super) veiled: bool,
    /// It is a script an agent can run on this computer.
    pub(super) taken: Option<Taken>,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
struct Origin {
    id: String,
    provenance: &'static str,
}

/// Who is here under the id of whoever proposed it.
#[derive(Debug, Clone, Copy)]
pub(super) enum Proposer<'a> {
    On(&'a Installed),
    Off(&'a Installed),
    Gone,
}

impl<'a> From<Option<&'a Installed>> for Proposer<'a> {
    fn from(one: Option<&'a Installed>) -> Self {
        one.map_or(Self::Gone, Self::On)
    }
}

impl<'a> From<Option<&'a (Installed, bool)>> for Proposer<'a> {
    fn from(one: Option<&'a (Installed, bool)>) -> Self {
        match one {
            Some((record, true)) => Self::On(record),
            Some((record, false)) => Self::Off(record),
            None => Self::Gone,
        }
    }
}

impl<'a> Proposer<'a> {
    /// Another may be here by now under the same id, and it proposed nothing.
    fn of(self, card: &awaiting::Card) -> Self {
        match self {
            Self::On(record) | Self::Off(record) if card.is_of(&whose(record)) => self,
            _ => Self::Gone,
        }
    }

    fn record(self) -> Option<&'a Installed> {
        match self {
            Self::On(record) | Self::Off(record) => Some(record),
            Self::Gone => None,
        }
    }
}

/// One that waits in a document or in a folder, for the notice that tells it there.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct ReviewTold {
    review: String,
    by: String,
    title: String,
}

/// Where a proposal lands and what is there now.
struct Site<'a> {
    kept: Option<&'a Kept>,
    folder: Option<FolderId>,
    now: Option<String>,
}

fn site<'a>(now: &'a Session, proposal: &Proposal) -> Answer<Site<'a>> {
    let doc = match &proposal.card.of {
        Some(Thing::Doc(id)) => Some(id),
        _ => None,
    };
    let kept = doc
        .and_then(|id| now.state.docs.get(id))
        .filter(|kept| now.state.thing_stands(&Thing::Doc(kept.id)));
    let says = match kept {
        Some(kept) => Some(docs::read(&now.paths.docs(), &kept.file).map_err(|e| {
            blamed(
                channel::WINDOW,
                "what is proposed could not be read against its document",
                e,
            )
        })?),
        None => None,
    };
    let folder = match &proposal.card.of {
        Some(Thing::Folder(id)) => Some(*id),
        _ => None,
    };
    Ok(Site {
        kept,
        folder,
        now: says,
    })
}

fn is_new(proposal: &Proposal) -> bool {
    proposal.base.is_none()
}

/// A new document takes the id of its proposal, so a yes said twice makes it once.
fn made_already(now: &Session, id: Ulid) -> bool {
    now.state.docs.contains_key(&id)
}

/// Whether it may still be taken: whoever proposed it is still here, with the same reach, and it leaves what it should.
fn may_land(
    now: &Session,
    by: Proposer<'_>,
    proposal: &Proposal,
    site: &Site<'_>,
    will: &str,
) -> Answer<()> {
    let record = match by.of(&proposal.card) {
        Proposer::On(record) => record,
        Proposer::Off(_) => return Err(Refusal::of("reviewByOff")),
        Proposer::Gone => return Err(Refusal::of("reviewByNobody")),
    };
    let permission = proposal.card.through.as_deref().unwrap_or(PROPOSE);
    if will.len() as u64 > BODY_AT_MOST {
        return Err(Refusal::of("documentTooLong"));
    }
    let fits =
        |place: Place<'_>, fits: Result<(), Fault>| match within(now, record, permission, place) {
            true => fits.map_err(refusal),
            false => Err(Refusal::of("reviewOutOfReach")),
        };
    let (Some(kept), Some(was)) = (site.kept, site.now.as_deref()) else {
        let folder = site.folder;
        if folder.is_some_and(|at| !now.state.folders.contains_key(&at)) {
            return Err(Refusal::of("noSuchFolder"));
        }
        return fits(
            Place::Into(folder),
            fits_something_new(now, record, folder, will),
        );
    };
    fits(
        Place::In(kept),
        fits_a_change(now, (record, permission), kept, (was, will)),
    )?;
    // Words of an assistant nobody approved yet would be taken in with these, unread.
    let unread = agents::owns(&now.paths.docs(), &now.state, kept)
        && agents::Card::of(was).is_some()
        && kept.agreed.as_deref() != Some(docs::print_of_text(was).as_str());
    match unread {
        true => Err(Refusal::of("agentProposalOverUnagreed")),
        false => Ok(()),
    }
}

pub(super) fn refusal(fault: Fault) -> Refusal {
    let otherwise = match fault.why {
        Refused::Locked => "documentLocked",
        Refused::Missing => "noSuchDoc",
        _ => "reviewUnfit",
    };
    match fault.reason {
        Some(why) => Refusal {
            name: why.name,
            ..Refusal::of(why.code)
        },
        None => Refusal::of(otherwise),
    }
}

fn plain(text: &str) -> String {
    String::from_utf8_lossy(&plain_to_see(text.as_bytes())).into_owned()
}

/// A piece of some texts, covered as each of them is whole: a line of a key says nothing of it by itself.
fn piece_covered(piece: &str, veils: &BTreeMap<String, String>) -> String {
    let own = veils_in(piece);
    let lines = piece.split('\n').map(|line| {
        let bare = line.strip_suffix('\r').unwrap_or(line);
        let veil = veils.get(bare).or_else(|| own.get(bare));
        veil.map_or(line, String::as_str)
    });
    lines.collect::<Vec<_>>().join("\n")
}

/// The lines of a text as they are shown when it is compared with another.
pub(crate) fn lines_seen(text: &str, with: &str, bared: bool) -> Vec<String> {
    let plain = |text: &str| String::from_utf8_lossy(&plain_to_see(text.as_bytes())).into_owned();
    let (plain, with) = (plain(text), plain(with));
    let veils = match bared {
        true => Default::default(),
        false => {
            let mut veils = veils_in(&with);
            veils.extend(veils_in(&plain));
            veils
        }
    };
    let line = |one: &str| veils.get(one).cloned().unwrap_or_else(|| one.to_owned());
    plain.split('\n').map(line).collect()
}

fn gone() -> Refusal {
    Refusal::of("reviewGone")
}

fn shown<'a>(
    now: &Session,
    by: impl Into<Proposer<'a>>,
    id: Ulid,
    picks: &[Pick],
    bared: bool,
) -> Answer<ReviewShown> {
    let proposal = Shelf::of(&now.paths).read(id).ok_or_else(gone)?;
    let by = by.into().of(&proposal.card);
    let site = site(now, &proposal)?;
    let new = is_new(&proposal);
    let landing = awaiting::landing(&proposal, site.now.as_deref());
    let (stands, torn) = match &landing {
        _ if new && made_already(now, id) => (Stands::There, Vec::new()),
        Landing::There => (Stands::There, Vec::new()),
        Landing::Lost => (Stands::Lost, Vec::new()),
        Landing::Takes(_) => (Stands::Takes, Vec::new()),
        Landing::Joins(_) => (Stands::Joins, Vec::new()),
        Landing::Torn(pieces) => {
            let torn = pieces.iter().filter(|one| one.hand == Hand::Torn);
            (Stands::Torn, torn.collect())
        }
    };
    let mut veils = BTreeMap::new();
    if !bared && !torn.is_empty() {
        let whole = [
            proposal.base.as_deref(),
            site.now.as_deref(),
            Some(proposal.text.as_str()),
        ];
        veils.extend(
            whole
                .into_iter()
                .flatten()
                .flat_map(|one| veils_in(&plain(one))),
        );
    }
    let mut veiled = false;
    let mut seen = |piece: &str| {
        let plain = plain(piece);
        if bared {
            return plain;
        }
        let covered = piece_covered(&plain, &veils);
        veiled |= covered != plain;
        covered
    };
    let torn = torn
        .into_iter()
        .map(|one| Torn {
            was: seen(one.was),
            mine: seen(one.mine),
            theirs: seen(one.theirs),
        })
        .collect();
    let title = match site.kept {
        Some(kept) => kept.title.clone().unwrap_or_default(),
        None => proposal.card.title.clone(),
    };
    let lands = match matches!(stands, Stands::There | Stands::Lost) {
        true => None,
        false => match awaiting::lands(&proposal, site.now.as_deref(), picks) {
            Ok(lands) => Some(lands),
            Err(NotLanded::Unpicked) => None,
            Err(why) => return Err(not_landed(why)),
        },
    };
    let will = lands
        .as_ref()
        .map_or(proposal.text.as_str(), |one| &one.text);
    let shut = match stands {
        Stands::There | Stands::Lost => None,
        _ => may_land(now, by, &proposal, &site, will).err(),
    };
    let taken = taken_of(&proposal.card, will);
    let leaves = lands.map(|lands| {
        let looked = looked(site.now.as_deref().unwrap_or_default(), &lands.text, bared);
        veiled |= looked.veiled;
        Leaves {
            text: docs::print_of_text(&lands.text),
            over: lands.over,
            uneven: lands.uneven,
            looked,
        }
    });
    let folder = site.folder.and_then(|at| now.state.folders.get(&at));
    Ok(ReviewShown {
        review: awaiting::Name::Proposed(id).to_string(),
        by: named_here(by.record(), &proposal.card.by),
        from: by.record().map(|record| Origin {
            id: record.id.clone(),
            provenance: provenance_name(record.provenance),
        }),
        title: veiled_text(&title),
        folder: folder.map(|one| one.name.clone()),
        new,
        why: proposal.card.why.clone(),
        at: proposal.card.at.to_string(),
        print: proposal.card.print.clone(),
        stands,
        torn,
        leaves,
        shut,
        veiled,
        taken,
    })
}

fn not_landed(why: NotLanded) -> Refusal {
    Refusal::of(match why {
        NotLanded::There => "reviewThere",
        NotLanded::Lost => "noSuchDoc",
        NotLanded::Settled => "reviewGone",
        NotLanded::Unpicked => "cannotWeave",
        NotLanded::Changed => "reviewChanged",
    })
}

/// The words the person was shown, each by its print: the window never sends any back.
#[derive(Debug, Clone, Deserialize)]
pub struct Seen {
    pub text: String,
    #[serde(default)]
    pub over: Option<String>,
}

/// Everything is judged again over what is there now, and nothing goes over words the person did not see.
fn taken<'a>(
    now: &mut Session,
    by: impl Into<Proposer<'a>>,
    id: Ulid,
    picks: &[Pick],
    saw: &Seen,
) -> Answer<Option<Stirred>> {
    let shelf = Shelf::of(&now.paths);
    let proposal = shelf.read(id).ok_or_else(gone)?;
    let by = by.into();
    let new = is_new(&proposal);
    if new && made_already(now, id) {
        settled(&shelf, id, true)?;
        return Ok(None);
    }
    let shown = Shown {
        text: &saw.text,
        over: saw.over.as_deref(),
    };
    let (lands, file, folder, was) = {
        let site = site(now, &proposal)?;
        let lands = match awaiting::lands(&proposal, site.now.as_deref(), picks) {
            Err(NotLanded::There) => {
                settled(&shelf, id, true)?;
                return Ok(None);
            }
            lands => lands.map_err(not_landed)?,
        };
        may_land(now, by, &proposal, &site, &lands.text)?;
        let agreed = shelf
            .agree(id, site.now.as_deref(), picks, shown)
            .map_err(|e| kept_fault(e, "a yes to a proposal could not be noted"))?;
        let lands: Lands = agreed.map_err(not_landed)?;
        let file = site.kept.map(|kept| kept.file.clone());
        (lands, file, site.folder, site.now)
    };
    let from = Whence::by(Way::Approved).talking(by.record().is_some_and(converses));
    let stirred = now.words_from(from, |now| match file {
        Some(file) => {
            let text = lands.text;
            written_by_hand(now, file.clone(), text.clone(), None, lands.over)?;
            let hand = crate::signing(&now.state);
            now.retell_written(&file, &text, hand);
            Answer::Ok(Stirred::of(
                &file,
                was.as_deref().unwrap_or_default(),
                &text,
            ))
        }
        None => {
            let made = made_as(now, id, folder, None, &lands.text)?;
            Ok(Stirred::of(&made.id, "", &lands.text))
        }
    })?;
    // Written already: one that could not be taken out is told as there the next time, and blamed on the way.
    let _ = settled(&shelf, id, true);
    Ok(Some(stirred))
}

fn kept_fault(e: tisty_core::Error, what: &'static str) -> Refusal {
    blamed(channel::STORE, what, e)
}

fn settled(shelf: &Shelf, id: Ulid, took: bool) -> Answer<()> {
    shelf
        .settle(id, took)
        .map(|_| ())
        .map_err(|e| kept_fault(e, "a decided proposal could not be taken out"))
}

/// Taken out of what waits when the document says it already is no no to it.
fn says_it(now: &Session, shelf: &Shelf, id: Ulid) -> bool {
    shelf.read(id).is_some_and(|one| {
        site(now, &one).is_ok_and(|site| {
            matches!(awaiting::landing(&one, site.now.as_deref()), Landing::There)
        })
    })
}

/// The person said yes and it was written, though what waits could not be taken out then.
fn taken_before(now: &Session, shelf: &Shelf, card: &awaiting::Card) -> bool {
    let left = |agreed: &String| {
        let says = shelf
            .read(card.id)
            .and_then(|one| site(now, &one).ok()?.now);
        says.is_some_and(|says| docs::print_of_text(&says) == *agreed)
    };
    made_already(now, card.id) || card.agreed.as_ref().is_some_and(left)
}

/// Only the one the person saw: another under the same name stays.
fn left(now: &Session, id: Ulid, print: &str) -> Answer<()> {
    let shelf = Shelf::of(&now.paths);
    let cards = shelf
        .cards()
        .map_err(|e| kept_fault(e, "what waits could not be read"))?;
    let card = cards.iter().find(|one| one.id == id).ok_or_else(gone)?;
    match card.print == print {
        // To who proposed it by itself a no is a no: any other answer would tell what the document says.
        true => {
            let there = card.through.is_some() && says_it(now, &shelf, id);
            settled(&shelf, id, there || taken_before(now, &shelf, card))
        }
        false => Err(Refusal::of("reviewChanged")),
    }
}

/// What plugins proposed about one document, or to make in one folder; with neither, what goes in no folder.
fn told(
    now: &Session,
    here: impl Fn(&str) -> Option<Installed>,
    doc: Option<&str>,
    folder: Option<FolderId>,
) -> Answer<Vec<ReviewTold>> {
    let of = match doc {
        Some(file) => {
            let kept = now.state.docs.values().find(|one| one.file == file);
            Some(Thing::Doc(kept.ok_or_else(|| Refusal::of("noSuchDoc"))?.id))
        }
        None => folder.map(Thing::Folder),
    };
    let mut cards = Shelf::of(&now.paths)
        .cards()
        .map_err(|e| kept_fault(e, "what waits could not be read"))?;
    cards.retain(|one| one.of == of);
    let row = |name: awaiting::Name, by: String, title: &str| ReviewTold {
        review: name.to_string(),
        by,
        title: veiled_text(title),
    };
    let words = cards.iter().map(|one| {
        let name = awaiting::Name::Proposed(one.id);
        let here = here(&one.by.plugin);
        let by = named_here(Proposer::from(here.as_ref()).of(one).record(), &one.by);
        (one.at, one.id, row(name, by, &one.title))
    });
    let calls = calls::waiting_at(now, of.as_ref())
        .map_err(|e| kept_fault(e, "what waits could not be read"))?;
    let calls = calls.iter().map(|one| {
        let name = awaiting::Name::Called(one.id);
        let by = named_here(here(&one.by.plugin).as_ref(), &one.by);
        (one.at, one.id, row(name, by, &one.title))
    });
    let mut all: Vec<_> = words.chain(calls).collect();
    all.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    Ok(all.into_iter().map(|(_, _, told)| told).collect())
}

/// Another may be here by now under the same id, and it proposed nothing.
pub(super) fn named_here(record: Option<&Installed>, by: &Whose) -> String {
    let same = record.filter(|record| whose(record) == *by);
    same.map_or_else(|| by.plugin.clone(), |record| record.name.clone())
}

fn named(review: &str) -> Answer<Ulid> {
    match review.parse() {
        Ok(awaiting::Name::Proposed(id)) => Ok(id),
        _ => Err(gone()),
    }
}

/// Who is here under that id, and whether it is on.
fn here(paths: &Paths, approved: &Approved, plugin: &str) -> Option<(Installed, bool)> {
    let on = approved.record(plugin).map(|record| (record, true));
    let there = || tisty_plugin::approved::record(&paths.plugins(), plugin);
    on.or_else(|| there().map(|record| (record, false)))
}

/// Who proposed it, while it is still here.
fn proposer(session: &Mutex<Session>, approved: &Approved, id: Ulid) -> Option<(Installed, bool)> {
    let paths = held(session).paths.clone();
    let mut cards = Shelf::of(&paths).cards().ok()?.into_iter();
    here(&paths, approved, &cards.find(|one| one.id == id)?.by.plugin)
}

#[tauri::command(async)]
pub fn review_shown(
    window: tauri::WebviewWindow,
    session: tauri::State<'_, Mutex<Session>>,
    approved: tauri::State<'_, Approved>,
    review: String,
    picks: Option<Vec<Picked>>,
    bared: bool,
) -> Answer<ReviewShown> {
    only(&window, "main")?;
    let id = named(&review)?;
    let record = proposer(&session, &approved, id);
    let mut now = held(&session);
    now.reload()?;
    shown(&now, record.as_ref(), id, &picks_of(picks), bared)
}

#[tauri::command(async)]
pub fn review_take(
    window: tauri::WebviewWindow,
    session: tauri::State<'_, Mutex<Session>>,
    approved: tauri::State<'_, Approved>,
    review: String,
    picks: Option<Vec<Picked>>,
    seen: Seen,
) -> Answer<()> {
    use tauri::Manager;
    only(&window, "main")?;
    let id = named(&review)?;
    let record = proposer(&session, &approved, id);
    let stirred = {
        let mut now = held(&session);
        now.reload()?;
        taken(&mut now, record.as_ref(), id, &picks_of(picks), &seen)?
    };
    let app = window.app_handle();
    if let Some(stirred) = stirred {
        wrote_in(app, stirred);
    }
    wrote_beyond(app);
    live::moved(app, REVIEWS, None);
    Ok(())
}

#[tauri::command(async)]
pub fn review_leave(
    window: tauri::WebviewWindow,
    session: tauri::State<'_, Mutex<Session>>,
    review: String,
    print: String,
) -> Answer<()> {
    use tauri::Manager;
    only(&window, "main")?;
    let now = held(&session);
    match review.parse() {
        Ok(awaiting::Name::Called(id)) => calls::left(&now, id, &print)?,
        _ => left(&now, named(&review)?, &print)?,
    }
    drop(now);
    live::moved(window.app_handle(), REVIEWS, None);
    Ok(())
}

/// What a plugin is told of it once the window where the person decides is closed. `doc` is what came out of a draft.
#[tauri::command(async)]
pub fn plugin_review_made(
    window: tauri::WebviewWindow,
    session: tauri::State<'_, Mutex<Session>>,
    approved: tauri::State<'_, Approved>,
    id: String,
    review: String,
    doc: Option<String>,
) -> Answer<Vec<tisty_plugin::calls::things::Thing>> {
    only(&window, "main")?;
    let record = approved.record(&id).ok_or_else(gone)?;
    let now = held(&session);
    let things = match doc {
        Some(file) => made_of_draft(&now, &record, &review, &file),
        None => made(&now, &record, &review),
    };
    things.map_err(refusal)
}

#[tauri::command(async)]
pub fn reviews_told(
    window: tauri::WebviewWindow,
    session: tauri::State<'_, Mutex<Session>>,
    approved: tauri::State<'_, Approved>,
    doc: Option<String>,
    folder: Option<String>,
) -> Answer<Vec<ReviewTold>> {
    only(&window, "main")?;
    let folder = folder
        .map(|at| at.parse().map_err(|_| Refusal::of("noSuchFolder")))
        .transpose()?;
    let now = held(&session);
    let here = |id: &str| here(&now.paths, &approved, id).map(|(record, _)| record);
    told(&now, here, doc.as_deref(), folder)
}

#[cfg(test)]
#[path = "deciding_test.rs"]
mod tests;
