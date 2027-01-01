use std::collections::BTreeSet;
use std::path::Path;
use std::sync::{Mutex, PoisonError};

use serde::Serialize;
#[cfg(tisty_flag = "plugin_api_next")]
use tisty_core::api::documents::diary::month_of;
use tisty_core::api::documents::docs;
#[cfg(tisty_flag = "plugin_api_next")]
use tisty_core::api::documents::entries::By;
use tisty_core::api::documents::policy;
#[cfg(tisty_flag = "plugin_api_next")]
use tisty_core::api::syncing::agents::Ledger;
use tisty_core::api::syncing::holes;
use tisty_core::model::Kept;
use tisty_core::{Paths, State};
use tisty_markdown::front;
#[cfg(tisty_flag = "plugin_api_next")]
use tisty_plugin::bridge::holds;
use tisty_plugin::bridge::unlocks;
use tisty_plugin::calls::sheets::SheetChanged as Told;
#[cfg(tisty_flag = "plugin_api_next")]
use tisty_plugin::calls::sheets::SheetParent;
use tisty_plugin::cards::may_show as card_let;
#[cfg(tisty_flag = "plugin_api_next")]
use tisty_plugin::keeping::all_standing;
use tisty_plugin::keeping::{
    CHOSEN, Chosen, FOLDER, Offer, folder_keeper, holder, may_keep_folder,
};
use tisty_plugin::record::Installed;
use tisty_plugin::sheets::{Sheet, makes, may_show, owner_of};
use tisty_plugin::stands::Stands;

use crate::answers::brainstorming::made_anew;
use crate::plugins::door::reach::{doc_judged, doc_reached, doc_writable};
use crate::plugins::kept::approved::Approved;
#[cfg(tisty_flag = "plugin_api_next")]
use crate::plugins::kept::synced;
use crate::plugins::running::open::Opened;
use crate::plugins::running::went::plugins_run_here;
#[cfg(tisty_flag = "plugin_api_next")]
use crate::wiring::agents::whose;
use crate::{Answer, Refusal, Session, held};

const READS: &str = "docs.read";
const WRITES: &str = "docs.write";
/// The card over a type, chosen for apart from its sheet: taking one away leaves the other. No type can be named so.
const CARD: &str = "card:";

#[derive(Default)]
pub struct Sheets {
    open: Mutex<Vec<Brought>>,
}

#[derive(Debug, Clone, PartialEq)]
struct Brought {
    plugin: String,
    official: bool,
    sheets: Vec<Sheet>,
    card: bool,
    tree: bool,
    /// The types of document it has a card over.
    cards: BTreeSet<String>,
}

static CHOOSING: Mutex<()> = Mutex::new(());

fn write(chosen: &Chosen, private: &Path) -> tisty_core::Result<()> {
    std::fs::create_dir_all(private)?;
    let bytes = serde_json::to_vec_pretty(chosen)?;
    tisty_core::store::write_atomic(&private.join(CHOSEN), &bytes)
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Way {
    kind: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    plugin: Option<String>,
    plain: bool,
    others: Vec<String>,
    fresh: Vec<String>,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Rowed {
    kind: String,
    plugin: String,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Mounted {
    plugin: String,
    kind: String,
    entry: String,
    sheet: Told,
}

impl Sheets {
    pub fn keep<'a>(&self, open: impl Iterator<Item = (&'a Installed, &'a Opened)>) {
        *self.open.lock().unwrap_or_else(PoisonError::into_inner) = open
            .map(|(record, opened)| {
                let adds = &opened.contributes;
                Brought {
                    plugin: record.id.clone(),
                    official: record.is_official(),
                    sheets: adds.sheets.clone(),
                    card: adds.cards.iter().any(|one| one.root == Stands::Agents),
                    tree: adds.trees.iter().any(|one| one.root == Stands::Agents),
                    cards: adds
                        .cards
                        .iter()
                        .filter_map(|one| one.kind.clone())
                        .collect(),
                }
            })
            .filter(|one| one.card || one.tree || !one.sheets.is_empty() || !one.cards.is_empty())
            .collect();
    }

    fn keepers(&self, approved: &Approved) -> Vec<Offer> {
        let open = self.open.lock().unwrap_or_else(PoisonError::into_inner);
        open.iter()
            .filter(|one| {
                let record = approved.record(&one.plugin);
                record.is_some_and(|record| may_keep_folder(&record, one.card, one.tree))
            })
            .map(|one| Offer {
                plugin: one.plugin.clone(),
                official: one.official,
            })
            .collect()
    }

    /// The plugin that shows the folder of the agents, or none where nobody does.
    pub fn keeper(&self, approved: &Approved, chosen: &Chosen) -> Option<String> {
        holder(FOLDER, chosen, &self.keepers(approved)).map(|one| one.plugin.clone())
    }

    fn with_a_card(&self, approved: &Approved, kind: &str) -> Vec<Offer> {
        let open = self.open.lock().unwrap_or_else(PoisonError::into_inner);
        let may = |one: &Brought| approved.record(&one.plugin).is_some_and(|it| card_let(&it));
        open.iter()
            .filter(|one| one.cards.contains(kind) && may(one))
            .map(|one| Offer {
                plugin: one.plugin.clone(),
                official: one.official,
            })
            .collect()
    }

    /// The plugin whose card goes over that type of document, or none where nobody's does.
    pub fn carder(&self, approved: &Approved, chosen: &Chosen, kind: &str) -> Option<String> {
        let offers = self.with_a_card(approved, kind);
        carded_by(chosen, kind, &offers).map(|one| one.plugin.clone())
    }

    fn offers(&self, approved: &Approved, kind: &str) -> Vec<Offer> {
        if let Some(kind) = kind.strip_prefix(CARD) {
            return self.with_a_card(approved, kind);
        }
        match kind {
            FOLDER => self.keepers(approved),
            _ => self
                .offered(approved, kind)
                .into_iter()
                .map(|(offer, ..)| offer)
                .collect(),
        }
    }

    fn offered(&self, approved: &Approved, kind: &str) -> Vec<(Offer, Installed, Sheet)> {
        let open = self.open.lock().unwrap_or_else(PoisonError::into_inner);
        open.iter()
            .filter_map(|one| {
                let record = approved.record(&one.plugin)?;
                let sheet = one.sheets.iter().find(|sheet| sheet.kind == kind)?;
                may_show(&record, kind).then(|| {
                    let offer = Offer {
                        plugin: one.plugin.clone(),
                        official: one.official,
                    };
                    (offer, record, sheet.clone())
                })
            })
            .collect()
    }

    fn contested(&self) -> BTreeSet<String> {
        let open = self.open.lock().unwrap_or_else(PoisonError::into_inner);
        let folder = open.iter().any(|one| one.card || one.tree);
        let cards = open
            .iter()
            .flat_map(|one| one.cards.iter().map(move |kind| (one, kind)))
            .filter(|(one, kind)| owner_of(kind) != Some(&one.plugin))
            .map(|(_, kind)| format!("{CARD}{kind}"));
        open.iter()
            .flat_map(|one| one.sheets.iter().map(move |sheet| (one, sheet)))
            .filter(|(one, sheet)| owner_of(&sheet.kind) != Some(&one.plugin))
            .map(|(_, sheet)| sheet.kind.clone())
            .chain(cards)
            .chain(folder.then(|| FOLDER.to_owned()))
            .collect()
    }

    pub fn ways(&self, approved: &Approved, chosen: &Chosen) -> Vec<Way> {
        // One the person left as Markdown keeps its way back, also once only its maker offers it.
        let plain = chosen.kinds.iter().filter(|(_, one)| one.is_none());
        let mut contested = self.contested();
        contested.extend(plain.map(|(kind, _)| kind.clone()));
        contested
            .into_iter()
            .filter_map(|kind| {
                let kind = kind.as_str();
                let offers = self.offers(approved, kind);
                let holds = held_by(approved, chosen, kind, &offers).map(|one| one.plugin.clone());
                let plain = kind != FOLDER && chosen.kinds.get(kind) == Some(&None);
                if offers.is_empty() {
                    return None;
                }
                let others: Vec<String> = offers
                    .into_iter()
                    .map(|one| one.plugin)
                    .filter(|one| Some(one) != holds.as_ref())
                    .collect();
                let told = chosen.told.get(kind);
                let fresh = others
                    .iter()
                    .filter(|one| !told.is_some_and(|told| told.contains(*one)))
                    .cloned()
                    .collect();
                Some(Way {
                    kind: kind.to_owned(),
                    plugin: holds,
                    plain,
                    others,
                    fresh,
                })
            })
            .collect()
    }

    pub fn for_doc(
        &self,
        approved: &Approved,
        chosen: &Chosen,
        root: &Path,
        state: &State,
        kept: &Kept,
        today: jiff::civil::Date,
    ) -> Option<Mounted> {
        let (record, sheet) = shown_kinds(root, state, kept)
            .into_iter()
            .find_map(|kind| self.shown_by(approved, chosen, &kind))?;
        let others = owner_of(&sheet.kind) != Some(&record.id);
        let shut = state.shut(kept.id) || state.held_away(kept);
        let held_back = shut && !unlocks(&record);
        let reached = |permission| doc_judged(state, &record, kept, permission, held_back);
        if !reached(READS) || (others && !only_reads(&record) && !reached(WRITES)) {
            return None;
        }
        let above = kept.page_of.and_then(|up| state.docs.get(&up));
        let book = above.filter(|up| doc_reached(state, &record, up));
        let writable = !shut && doc_writable(state, &record, kept);
        #[cfg(tisty_flag = "plugin_api_next")]
        let next = record.speaks_next();
        #[cfg(tisty_flag = "plugin_api_next")]
        let current = (next
            && By::of(&sheet.kind, "") == By::Days
            && month_of(state, kept) == Some((today.year(), today.month())))
        .then(|| today.to_string());
        Some(Mounted {
            plugin: record.id,
            kind: sheet.kind,
            entry: sheet.entry,
            sheet: Told {
                doc: kept.file.clone(),
                title: kept.title.clone(),
                page_of_title: book.and_then(|up| up.title.clone()),
                #[cfg(tisty_flag = "plugin_api_next")]
                parent: book.filter(|_| next).map(|up| SheetParent {
                    id: up.file.clone(),
                    title: up.title.clone(),
                }),
                #[cfg(tisty_flag = "plugin_api_next")]
                current,
                today: today.to_string(),
                writable,
            },
        })
    }

    /// Whether the plugin draws that type because the person chose it. The one that makes the type needs no choice, and
    /// another that draws it for want of any other was not chosen.
    pub fn chose(
        &self,
        approved: &Approved,
        chosen: &Chosen,
        kind: &str,
        record: &Installed,
    ) -> bool {
        let named = || {
            let one = chosen.kinds.get(kind).and_then(Option::as_ref);
            one == Some(&record.id)
        };
        self.shown_by(approved, chosen, kind)
            .is_some_and(|(shows, _)| shows.id == record.id)
            && (makes(record, kind) || named())
    }

    /// The types with an entry in the sidebar, each with the plugin that shows it.
    pub fn rows(&self, approved: &Approved, chosen: &Chosen) -> Vec<Rowed> {
        let kinds: BTreeSet<String> = {
            let open = self.open.lock().unwrap_or_else(PoisonError::into_inner);
            let all = open.iter().flat_map(|one| one.sheets.iter());
            all.map(|sheet| sheet.kind.clone()).collect()
        };
        kinds
            .into_iter()
            .filter_map(|kind| {
                let (record, sheet) = self.shown_by(approved, chosen, &kind)?;
                sheet.row.map(|_| Rowed {
                    kind,
                    plugin: record.id,
                })
            })
            .collect()
    }

    fn shown_by(
        &self,
        approved: &Approved,
        chosen: &Chosen,
        kind: &str,
    ) -> Option<(Installed, Sheet)> {
        let offered = self.offered(approved, kind);
        let offers: Vec<Offer> = offered.iter().map(|(one, ..)| one.clone()).collect();
        let holds = held_by(approved, chosen, kind, &offers)?.plugin.clone();
        offered
            .into_iter()
            .find(|(one, ..)| one.plugin == holds)
            .map(|(_, record, sheet)| (record, sheet))
    }
}

/// Whether it writes in no document. One that writes in others and may not in this one still leaves it as Markdown.
fn only_reads(record: &Installed) -> bool {
    record.speaks_next() && !record.granted.iter().any(|one| one.id == WRITES)
}

/// The card of whoever a type is of stands by itself. That of any other, whoever made it, only once the person chose it.
fn carded_by<'a>(chosen: &Chosen, kind: &str, offers: &'a [Offer]) -> Option<&'a Offer> {
    let its = |id: &str| offers.iter().find(|one| one.plugin == id);
    let own = || its(owner_of(kind).unwrap_or(kind));
    match chosen.kinds.get(&format!("{CARD}{kind}")) {
        Some(None) => None,
        Some(Some(id)) => its(id).or_else(own),
        None => own(),
    }
}

/// One that only reads takes the type of another once the person says so, or they could no longer write in it unasked.
fn held_by<'a>(
    approved: &Approved,
    chosen: &Chosen,
    kind: &str,
    offers: &'a [Offer],
) -> Option<&'a Offer> {
    if let Some(kind) = kind.strip_prefix(CARD) {
        return carded_by(chosen, kind, offers);
    }
    // A type of Tisty's own names no plugin, and is of the one with its very id, which no other may carry.
    let maker = owner_of(kind).unwrap_or(kind);
    let asks = |one: &Offer| {
        one.plugin != maker
            && approved
                .record(&one.plugin)
                .as_ref()
                .is_some_and(only_reads)
    };
    let picked = |one: &Offer| chosen.picked(kind, &one.plugin);
    holder(kind, chosen, offers).filter(|one| kind == FOLDER || picked(one) || !asks(one))
}

// A document of the person's own that says it is seen as notes is drawn as the ideas are, after any type of its own.
pub(crate) fn shown_kinds(root: &Path, state: &State, kept: &Kept) -> Vec<String> {
    let mut kinds = kinds_of(state, kept);
    let plain = policy::class_unread(state, kept) == policy::DOC;
    if plain && docs::read(root, &kept.file).is_ok_and(|body| front::noted(&body)) {
        kinds.push(policy::IDEAS.to_owned());
    }
    kinds
}

pub fn kinds_of(state: &State, kept: &Kept) -> Vec<String> {
    match policy::class_unread(state, kept) {
        policy::DOC => kept.kinds.clone().unwrap_or_default(),
        class => vec![class.to_owned()],
    }
}

pub fn only_main(window: &tauri::WebviewWindow) -> Answer<()> {
    match window.label() == "main" {
        true => Ok(()),
        false => Err(Refusal::of("notAllowed")),
    }
}

/// Where no plugin runs none can be turned on, so nobody took the folder of the agents away.
pub fn folder_kept(paths: &Paths, community: bool) -> bool {
    !plugins_run_here() || folder_keeper(&paths.plugins(), &paths.private(), community).is_some()
}

/// Why Tisty writes nothing in the agents' files, when it does not.
pub fn agents_unwritten(paths: &Paths, community: bool) -> Option<Refusal> {
    if !plugins_run_here() {
        return None;
    }
    if folder_keeper(&paths.plugins(), &paths.private(), community).is_none() {
        return Some(Refusal::of("pluginWentAgents"));
    }
    #[cfg(tisty_flag = "plugin_api_next")]
    {
        // Its mirrors are what writes, or stopped, whoever shows the folder.
        let all = all_standing(&paths.plugins(), community);
        let agents = all.iter().find(|one| mirrors_agents(one));
        agents.and_then(|agents| mirrors_held(paths, agents))
    }
    #[cfg(not(tisty_flag = "plugin_api_next"))]
    None
}

// One of 1.0 has no such permission, and Tisty writes for it as it always did.
#[cfg(tisty_flag = "plugin_api_next")]
fn mirrors_held(paths: &Paths, agents: &Installed) -> Option<Refusal> {
    if !lets_mirrors_out(agents) {
        return Some(Refusal::of("agentsDenied"));
    }
    // The old round would begin it again over the one nobody can read, before it is put aside.
    Ledger::is_damaged(paths.data()).then(|| Refusal::of("agentsBookDamaged"))
}

/// Whether that is the Agents that works with mirrors.
#[cfg(tisty_flag = "plugin_api_next")]
pub fn mirrors_agents(record: &Installed) -> bool {
    record.speaks_next() && synced::whose(record) == whose()
}

/// Whether the person lets it write where other programs read and obey.
#[cfg(tisty_flag = "plugin_api_next")]
pub fn lets_mirrors_out(record: &Installed) -> bool {
    holds(record, "mirror.out") && holds(record, "mirror.obeyed")
}

/// Asked by the window, which offers and runs what writes in the agents' files only while somebody keeps their folder.
#[tauri::command(async)]
pub fn agents_kept(session: tauri::State<'_, Mutex<Session>>) -> bool {
    let (paths, community) = {
        let now = held(&session);
        (now.paths.clone(), now.config.community_plugins())
    };
    folder_kept(&paths, community)
}

#[tauri::command(async)]
pub fn plugin_sheet_ways(
    session: tauri::State<'_, Mutex<Session>>,
    sheets: tauri::State<'_, Sheets>,
    approved: tauri::State<'_, Approved>,
) -> Vec<Way> {
    let private = held(&session).paths.private();
    sheets.ways(&approved, &Chosen::read(&private))
}

#[tauri::command(async)]
pub fn plugin_sheet_rows(
    session: tauri::State<'_, Mutex<Session>>,
    sheets: tauri::State<'_, Sheets>,
    approved: tauri::State<'_, Approved>,
) -> Vec<Rowed> {
    let private = held(&session).paths.private();
    sheets.rows(&approved, &Chosen::read(&private))
}

/// Opens the document of a type, made with that title where the person has none yet.
#[tauri::command(async)]
pub fn plugin_sheet_begun(
    window: tauri::WebviewWindow,
    session: tauri::State<'_, Mutex<Session>>,
    sheets: tauri::State<'_, Sheets>,
    approved: tauri::State<'_, Approved>,
    kind: String,
    title: String,
) -> Answer<String> {
    only_main(&window)?;
    let private = held(&session).paths.private();
    let rows = sheets.rows(&approved, &Chosen::read(&private));
    if !rows.iter().any(|one| one.kind == kind) {
        return Err(Refusal::of("notAllowed"));
    }
    begun(&mut held(&session), &kind, &title)
}

fn begun(session: &mut Session, kind: &str, title: &str) -> Answer<String> {
    if owner_of(kind).is_none() {
        return Err(Refusal::of("notAllowed"));
    }
    let root = session.paths.docs();
    let state = &session.state;
    let mine = |kept: &&Kept| kept.page_of.is_none() && !kept.guest && !state.held_away(kept);
    let away = |kept: &Kept| docs::resolve(&root, &kept.file).is_ok_and(|at| holes::a_hole(&at));
    let mut papers: Vec<_> = state.papers().filter(mine).collect();
    papers.sort_by_key(|kept| kept.id);
    let read = papers.iter().find(|kept| {
        kinds_of(state, kept).iter().any(|one| one == kind)
            && (away(kept) || docs::read(&root, &kept.file).is_ok())
    });
    // One whose marks nobody read yet may be of this type too, but none is pulled down to find out.
    let unread = || {
        papers.iter().find(|kept| {
            kept.kinds.is_none()
                && !away(kept)
                && docs::read(&root, &kept.file)
                    .is_ok_and(|body| front::kinds(&body).iter().any(|one| one == kind))
        })
    };
    if let Some(kept) = read.or_else(unread) {
        return Ok(kept.file.clone());
    }
    made_anew(session, &format!("---\nkind: {kind}\n---\n\n# {title}\n\n"))
}

#[tauri::command(async)]
pub fn plugin_sheet_choose(
    window: tauri::WebviewWindow,
    session: tauri::State<'_, Mutex<Session>>,
    sheets: tauri::State<'_, Sheets>,
    approved: tauri::State<'_, Approved>,
    kind: String,
    plugin: Option<String>,
) -> Answer<Vec<Way>> {
    only_main(&window)?;
    let private = held(&session).paths.private();
    chose(&private, &sheets, &approved, &kind, plugin)
}

fn chose(
    private: &Path,
    sheets: &Sheets,
    approved: &Approved,
    kind: &str,
    plugin: Option<String>,
) -> Answer<Vec<Way>> {
    let offered: BTreeSet<String> = sheets
        .offers(approved, kind)
        .into_iter()
        .map(|one| one.plugin)
        .collect();
    if offered.is_empty() || plugin.as_ref().is_some_and(|id| !offered.contains(id)) {
        return Err(Refusal::of("notAllowed"));
    }
    let _one = CHOOSING.lock().unwrap_or_else(PoisonError::into_inner);
    let mut chosen = Chosen::read(private);
    chosen.kinds.insert(kind.to_owned(), plugin);
    chosen.answered.insert(kind.to_owned());
    chosen
        .told
        .entry(kind.to_owned())
        .or_default()
        .extend(offered);
    write(&chosen, private)?;
    Ok(sheets.ways(approved, &chosen))
}

#[tauri::command(async)]
pub fn plugin_sheet_told(
    window: tauri::WebviewWindow,
    session: tauri::State<'_, Mutex<Session>>,
    sheets: tauri::State<'_, Sheets>,
    approved: tauri::State<'_, Approved>,
    kind: String,
) -> Answer<()> {
    only_main(&window)?;
    let private = held(&session).paths.private();
    settled(&private, &sheets, &approved, &kind)
}

fn settled(private: &Path, sheets: &Sheets, approved: &Approved, kind: &str) -> Answer<()> {
    let _one = CHOOSING.lock().unwrap_or_else(PoisonError::into_inner);
    let mut chosen = Chosen::read(private);
    let was = chosen.clone();
    let ways = sheets.ways(approved, &was);
    if let Some(way) = ways.into_iter().find(|one| one.kind == kind) {
        // With one it had not seen the person was asked, and this is their answer.
        if !way.fresh.is_empty() {
            chosen.answered.insert(way.kind.clone());
        }
        let told = chosen.told.entry(way.kind.clone()).or_default();
        told.extend(way.others);
        told.extend(way.plugin.clone());
        // Leaving out the card of another is no word on the one of whoever the type is of, which may come later.
        if way.plugin.is_some() || !way.kind.starts_with(CARD) {
            chosen.kinds.entry(way.kind).or_insert(way.plugin);
        }
    }
    if chosen != was {
        write(&chosen, private)?;
    }
    Ok(())
}

#[tauri::command(async)]
pub fn plugin_sheet(
    session: tauri::State<'_, Mutex<Session>>,
    sheets: tauri::State<'_, Sheets>,
    approved: tauri::State<'_, Approved>,
    file: String,
) -> Option<Mounted> {
    let (state, private, root) = {
        let now = held(&session);
        (
            std::sync::Arc::clone(&now.state),
            now.paths.private(),
            now.paths.docs(),
        )
    };
    let kept = state.papers().find(|kept| kept.file == file)?;
    let today = jiff::ZonedDateTime::now().date();
    sheets.for_doc(
        &approved,
        &Chosen::read(&private),
        &root,
        &state,
        kept,
        today,
    )
}

#[cfg(test)]
#[path = "plugin_sheets_test.rs"]
mod tests;
