use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Mutex;

use serde::Serialize;
use tisty_plugin::api::SERVED;
use tisty_plugin::approved::{self, keeps_shut};
use tisty_plugin::backing::Backs;
use tisty_plugin::bridge::{PRIVATE, holds};
use tisty_plugin::bundled::Settled;
use tisty_plugin::contributes::Contributes;
use tisty_plugin::fences;
use tisty_plugin::health::Marks;
use tisty_plugin::locale::{self, Locales};
use tisty_plugin::manifest::{Manifest, Reach};
use tisty_plugin::permission::{EVENTS, told_by};
use tisty_plugin::record::{Installed, PACKAGES, RECORDS, Standing};
use tisty_plugin::theme::{Mode, Theme};

use crate::plugins::kept::approved::{Approved, approved_manifest};
use crate::plugins::running::frame::{Live, Served};
use crate::plugins::running::launch::{Launch, Spared};
use crate::{Session, held};

const HEAR: &str = "events.hear";
const BLOCKS: &str = "ui.blocks";

/// What it asks for that the person left off and can turn on in Settings.
#[derive(Debug, Serialize, PartialEq)]
pub struct Off {
    pub id: String,
    // Nobody asked them yet, so it is no answer of theirs.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub unasked: bool,
}

#[derive(Debug, Serialize, PartialEq)]
pub struct Opened {
    pub id: String,
    // The mark of the package its frames load: another one, and what they run is another plugin's code.
    pub print: String,
    pub name: String,
    // Who answers for it, which the window says wherever it asks the person something in its name.
    pub provenance: &'static str,
    pub contributes: Contributes,
    pub granted: Vec<String>,
    pub off: Vec<Off>,
    // What the window shows of the plugin, by language; it falls back to `en`, then to `name` and the titles.
    #[serde(skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub locales: Locales,
    // It may draw the mermaid fences: only the one that does keeps them in `contributes`, the rest are offered to the person.
    #[serde(rename = "drawsMermaid", skip_serializing_if = "std::ops::Not::not")]
    pub draws_mermaid: bool,
    // Its mermaid blocks are drawn in every document, whatever is kept from plugins there: only the one that draws them.
    #[serde(rename = "lentEverywhere", skip_serializing_if = "std::ops::Not::not")]
    pub lent_everywhere: bool,
    // Its page out of sight closes while nobody uses it, unless its manifest keeps it awake.
    pub sleeps: bool,
    // It asks for 1.1, so what came with it is answered. One made for 1.0 is refused that, as it was promised.
    #[serde(rename = "speaksNext", skip_serializing_if = "std::ops::Not::not")]
    pub speaks_next: bool,
    // Tisty's own: their frames share an address, and with it a process, until one of them hangs.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub together: bool,
    // The kinds of event the person let it hear: what each events.hear grant names, never what its manifest asks.
    pub hears: Vec<String>,
    // Its colours, already checked: by mode, each token to its #hex. The window applies one plugin's at most.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub theme: Option<Painted>,
    // The shared libraries its frames may load; the window has no use for them.
    #[serde(skip)]
    pub uses: Vec<String>,
    #[serde(skip)]
    pub files: BTreeMap<String, String>,
}

impl Opened {
    pub fn named_in(&self, tongue: &str) -> &str {
        [tongue, locale::FALLBACK]
            .into_iter()
            .find_map(|one| self.locales.get(one)?.name.as_deref())
            .unwrap_or(&self.name)
    }
}

#[derive(Debug, Serialize, PartialEq)]
pub struct Painted {
    pub light: BTreeMap<&'static str, String>,
    pub dark: BTreeMap<&'static str, String>,
}

fn painted(theme: &Theme) -> Painted {
    let colours = |mode| {
        theme
            .tokens(mode)
            .iter()
            .map(|(token, colour)| (token.name(), colour.css()))
            .collect()
    };
    Painted {
        light: colours(Mode::Light),
        dark: colours(Mode::Dark),
    }
}

fn record(cache: &Path, id: &str) -> Option<Installed> {
    approved::record(cache, id).filter(|record| record.standing(SERVED) == Standing::Ready)
}

// What the person approves at this moment, for a plugin still on and that nothing keeps out.
pub fn record_now(cache: &Path, id: &str) -> Option<Installed> {
    let marks = crate::plugins::running::health::marks(cache);
    record(cache, id).filter(|record| !keeps_shut(cache, &marks, record))
}

pub(crate) fn records(cache: &Path) -> Vec<Installed> {
    let Ok(entries) = std::fs::read_dir(cache.join(RECORDS)) else {
        return Vec::new();
    };
    let mut all: Vec<Installed> = entries
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            if path.extension()? != "json" {
                return None;
            }
            record(cache, path.file_stem()?.to_str()?)
        })
        .collect();
    all.sort_by(|one, other| one.id.cmp(&other.id));
    all
}

// Shut by a failure, by a safe start or by an answer it waits for, it is still one the person wants. Turned off, removed or
// withdrawn by the directory it is not.
fn still_wanted(cache: &Path, marks: &Marks, community: bool, record: &Installed) -> bool {
    (community || record.is_official())
        && !approved::is_turned_off(cache, &record.id)
        && marks.withdrawn(record).is_none()
}

/// What the person approves of a plugin they want on, whether it is open, opening or shut.
pub(crate) fn wanted(cache: &Path, community: bool, id: &str) -> Option<Installed> {
    let marks = crate::plugins::running::health::marks(cache);
    record(cache, id).filter(|record| still_wanted(cache, &marks, community, record))
}

/// Every plugin the person wants on, as they approved it.
#[cfg(tisty_flag = "plugin_api_next")]
pub(crate) fn all_wanted(cache: &Path, community: bool) -> Vec<Installed> {
    let marks = crate::plugins::running::health::marks(cache);
    let mut all = records(cache);
    all.retain(|record| still_wanted(cache, &marks, community, record));
    all
}

/// Of what the person picked for each `plugin/mode`, only that of the plugins they want on.
pub(crate) fn left_on(
    session: &Session,
    picked: BTreeMap<String, String>,
) -> Vec<(String, String)> {
    let community = crate::plugins::kept::community::community_on(session);
    let cache = session.paths.plugins();
    picked
        .into_iter()
        .filter(|(mode, _)| {
            mode.split_once('/')
                .is_some_and(|(id, _)| wanted(&cache, community, id).is_some())
        })
        .collect()
}

/// The ones that take words from the quick capture and the person wants on, read from the disk but for those `known`.
pub(crate) fn capturing(
    cache: &Path,
    community: bool,
    backs: Backs<'_>,
    known: &[(Installed, Opened)],
) -> Vec<(Installed, Opened)> {
    let marks = crate::plugins::running::health::marks(cache);
    records(cache)
        .into_iter()
        .filter(|record| holds(record, crate::plugins::running::capture::PERMISSION))
        .filter(|record| !known.iter().any(|(one, _)| one.id == record.id))
        .filter(|record| still_wanted(cache, &marks, community, record))
        .filter_map(|record| opened(cache, &record, backs).map(|one| (record, one)))
        .collect()
}

/// What its installed package says in each language: nothing when it is no longer the one approved.
pub(crate) fn locales_of(cache: &Path, record: &Installed) -> Locales {
    approved::package(cache, record)
        .map(|(manifest, package)| locale::readable(&manifest, &package))
        .unwrap_or_default()
}

pub(crate) fn as_said(cache: &Path, record: &Installed, backs: Backs<'_>) -> bool {
    approved::package(cache, record).is_some_and(|(_, package)| backs(record, &package))
}

// One whose level nothing backs is not opened at all: never let down to a lower one, which would hide what happened.
pub(crate) fn opened(cache: &Path, record: &Installed, backs: Backs<'_>) -> Option<Opened> {
    let (mut manifest, package) =
        approved::package(cache, record).filter(|(_, package)| backs(record, package))?;
    let mut locales = locale::readable(&manifest, &package);
    let granted: Vec<String> = record
        .granted
        .iter()
        .filter(|grant| record.within_ceiling(grant))
        .map(|grant| grant.id.clone())
        .collect();
    // What it would draw stays said while it lacks the permission: that is how its absence is told.
    let claims = claims_mermaid(record, &manifest);
    let draws_mermaid = claims && granted.iter().any(|one| one == BLOCKS);
    if claims {
        fences::spelled_out(&mut manifest.contributes);
        for said in locales.values_mut() {
            if let Some(title) = said.blocks.get(fences::MERMAID).cloned() {
                said.blocks.insert(fences::MMD.to_owned(), title);
            }
        }
    } else {
        fences::withheld(&mut manifest.contributes);
    }
    Some(Opened {
        locales,
        draws_mermaid,
        lent_everywhere: false,
        together: record.came_with_tisty(),
        id: record.id.clone(),
        print: record.print.clone(),
        name: record.name.clone(),
        provenance: crate::plugins::kept::who::provenance_name(record.provenance),
        contributes: manifest.contributes,
        granted,
        off: record
            .off()
            .into_iter()
            .map(|one| Off {
                id: one.id.clone(),
                unasked: record.is_unasked(one),
            })
            .collect(),
        sleeps: !manifest.awake,
        speaks_next: record.speaks_next(),
        hears: heard(record),
        theme: manifest.theme.as_ref().map(painted),
        uses: manifest.uses,
        files: package.files().clone(),
    })
}

// Judged again each time it opens, by who reviewed the package approved, whatever let it in.
fn claims_mermaid(record: &Installed, manifest: &Manifest) -> bool {
    fences::claims(&manifest.contributes) && fences::may_claim(record.provenance, &manifest.api)
}

/// Installed here and able to draw the mermaid fences, whether it is open now or not.
pub fn may_draw_mermaid(cache: &Path, id: &str, backs: Backs<'_>) -> bool {
    approved::record(cache, id).is_some_and(|record| {
        approved::package(cache, &record).is_some_and(|(manifest, package)| {
            claims_mermaid(&record, &manifest) && backs(&record, &package)
        })
    })
}

pub fn languages_of(cache: &Path, record: &Installed, drawer: Option<&str>) -> Option<Vec<String>> {
    let mut manifest = approved_manifest(cache, record)?;
    match drawer == Some(record.id.as_str()) && claims_mermaid(record, &manifest) {
        true => fences::spelled_out(&mut manifest.contributes),
        false => fences::withheld(&mut manifest.contributes),
    }
    let blocks = manifest.contributes.blocks.into_iter();
    Some(blocks.map(|one| one.language).collect())
}

/// Leaves the mermaid fences to one plugin at most. Tisty's own, the first time it draws them, is told to `keep`, so one
/// installed or turned on later never takes its place; where that is not kept nobody draws them, as its window would be refused.
fn drawn_by_one(
    cache: &Path,
    all: &mut [(Installed, Opened)],
    chosen: Option<&str>,
    backs: Backs<'_>,
    keep: impl FnOnce(&str) -> bool,
) {
    let claimants: Vec<&str> = all
        .iter()
        .filter(|(_, one)| one.draws_mermaid)
        .map(|(record, _)| record.id.as_str())
        .collect();
    let drawer = fences::drawer(&claimants, chosen, |id| may_draw_mermaid(cache, id, backs))
        .filter(|one| chosen == Some(*one) || keep(one))
        .map(str::to_owned);
    for (record, one) in all {
        one.lent_everywhere = crate::plugin_lending::everywhere(record, drawer.as_deref());
        if drawer.as_deref() != Some(one.id.as_str()) {
            fences::withheld(&mut one.contributes);
        }
    }
}

// To hear that something changed, and nothing else of it, would still tell when the person writes.
fn hearable(record: &Installed, kind: &str) -> bool {
    EVENTS.contains(&kind) || (record.speaks_next() && told_by(kind).is_some())
}

fn may_read(record: &Installed, kind: &str) -> bool {
    if let Some(door) = told_by(kind).and_then(tisty_plugin::family::door) {
        return door.any.is_empty() || door.any.iter().any(|one| holds(record, one));
    }
    let reads: &[&str] = match kind {
        "tasks" => &["tasks.read"],
        "docs" => &["docs.read", PRIVATE],
        "links" => &["links.read"],
        _ => &[
            "tasks.read",
            "docs.read",
            PRIVATE,
            "links.read",
            "agents.read",
            "sync.read",
        ],
    };
    reads.iter().any(|one| holds(record, one))
}

pub(crate) fn heard(record: &Installed) -> Vec<String> {
    let mut kinds: Vec<String> = record
        .granted
        .iter()
        .filter(|grant| grant.id == HEAR && record.within_ceiling(grant))
        .filter_map(|grant| match &grant.reach {
            Reach::Event(kind) if hearable(record, kind) && may_read(record, kind) => {
                Some(kind.clone())
            }
            _ => None,
        })
        .collect();
    kinds.sort();
    kinds.dedup();
    kinds
}

pub fn listed(cache: &Path, backs: Backs<'_>) -> Vec<(Installed, Opened)> {
    // One that stopped for failing, that the directory withdrew or that the person turned off stays out until they turn it on again.
    let marks = crate::plugins::running::health::marks(cache);
    records(cache)
        .into_iter()
        .filter(|record| !keeps_shut(cache, &marks, record))
        .filter_map(|record| opened(cache, &record, backs).map(|one| (record, one)))
        .collect()
}

// Nothing once its record is gone. One that does not read is being written right now, and whoever writes it renews it.
fn as_written(cache: &Path, kept: &Installed) -> Option<Installed> {
    let said = std::fs::read(cache.join(RECORDS).join(format!("{}.json", kept.id))).ok()?;
    Some(
        approved::record_from(cache, &said)
            .filter(|now| now.id == kept.id)
            .unwrap_or_else(|| kept.clone()),
    )
}

// With community plugins off only Tisty's own open, whatever was installed before. After two starts that failed only the
// ones it came with do, and none after two that ended held; one whose installer copy failed too stays out until asked for.
fn let_open(
    all: Vec<(Installed, Opened)>,
    community: bool,
    spared: &Spared,
    paused: &[&str],
) -> Vec<(Installed, Opened)> {
    all.into_iter()
        .filter(|(record, _)| community || record.is_official())
        .filter(|(record, _)| {
            let safe = spared.safe.as_ref();
            !safe.is_some_and(|safe| safe.leaves_out(record.came_with_tisty()))
        })
        .filter(|(record, _)| !spared.without.contains(&record.id))
        .filter(|(record, _)| !paused.contains(&record.id.as_str()))
        .collect()
}

// An official whose new version waits for an answer stays closed until the person gives it in Settings.
fn paused_of(settled: &[(&'static str, Result<Settled, String>)]) -> Vec<&'static str> {
    settled
        .iter()
        .filter(|(_, said)| matches!(said, Ok(Settled::Paused(_))))
        .map(|(id, _)| *id)
        .collect()
}

fn in_force(
    cache: &Path,
    approved: &Approved,
    drawer: Option<&str>,
    backs: Backs<'_>,
) -> Vec<Opened> {
    let mut all: Vec<(Installed, Opened)> = listed(cache, backs)
        .into_iter()
        .filter(|(record, _)| approved.record(&record.id).is_some())
        .collect();
    drawn_by_one(cache, &mut all, drawer, backs, |_| false);
    all.into_iter().map(|(_, one)| one).collect()
}

#[tauri::command(async)]
pub fn plugins_in_force(
    session: tauri::State<'_, Mutex<Session>>,
    approved: tauri::State<'_, Approved>,
) -> Vec<Opened> {
    let (paths, drawer) = {
        let now = held(&session);
        (now.paths.clone(), now.config.plugins_mermaid.clone())
    };
    let cache = paths.plugins();
    #[cfg_attr(not(tisty_flag = "plugin_api_next"), expect(unused_mut))]
    let mut all = in_force(
        &cache,
        &approved,
        drawer.as_deref(),
        &crate::plugins::running::bundled::backs_at(&cache),
    );
    #[cfg(tisty_flag = "plugin_api_next")]
    crate::plugins::kept::drawers::Chosen::read(&paths.private()).kept_to_all(all.iter_mut());
    all
}

#[tauri::command(async)]
pub fn plugins_open(
    app: tauri::AppHandle,
    session: tauri::State<'_, Mutex<Session>>,
    approved: tauri::State<'_, Approved>,
    launch: tauri::State<'_, Launch>,
    captures: tauri::State<'_, crate::plugins::running::capture::Captures>,
    sheets: tauri::State<'_, crate::plugin_sheets::Sheets>,
    cards: tauri::State<'_, crate::plugins::running::cards::Cards>,
) -> Vec<Opened> {
    use tauri::Manager;
    // Where no frame is held apart from the window, none is served, so no plugin opens.
    let Some(live) = app.try_state::<Live>() else {
        approved.keep([]);
        captures.keep(std::iter::empty());
        return Vec::new();
    };
    let (cache, runs) = {
        let now = held(&session);
        (now.paths.plugins(), now.paths.plugin_runs())
    };
    #[cfg(tisty_flag = "plugin_api_next")]
    let before = tisty_plugin::approved::installed(&cache);
    let hold = |was: &Installed, now: Installed| {
        #[cfg(tisty_flag = "plugin_api_next")]
        let now = crate::plugins::door::taken_back::widening_nothing(
            &held(&session).state,
            was,
            now,
            &[],
        );
        #[cfg(not(tisty_flag = "plugin_api_next"))]
        let _ = was;
        now
    };
    // What the person sees of a refused copy is its absence: their own plugins open the same.
    let settled = match app.path().resource_dir() {
        Ok(resources) => {
            crate::plugins::running::bundled::settle_officials(&resources, &cache, &hold)
        }
        Err(_) => Vec::new(),
    };
    let paused = paused_of(&settled);
    crate::plugins::kept::run_rooms::swept(&runs);
    {
        let now = held(&session);
        crate::plugins::kept::record::let_go_unserved(&cache);
        #[cfg(tisty_flag = "plugin_api_next")]
        crate::plugins::door::taken_back::settled(&now.state, &before, &cache, |held| {
            let _ = crate::plugins::kept::record::recorded(&cache, held);
        });
        #[cfg(tisty_flag = "plugin_api_next")]
        crate::plugins::kept::synced::settled(&now, &before, &cache);
        drop(now);
    }
    let backs = crate::plugins::running::bundled::backs_at(&cache);
    let all = listed(&cache, &backs);
    let shut = capturing(&cache, true, &backs, &all);
    // Read and kept under one hold, so a switch turned off while the packages were read still counts.
    let mut now = held(&session);
    let community = crate::plugins::kept::community::community_on(&now);
    let marks = crate::plugins::running::health::marks(&cache);
    let left_on = |record: &Installed| still_wanted(&cache, &marks, community, record);
    let asked = |record: &Installed| {
        holds(record, crate::plugins::running::capture::PERMISSION) && left_on(record)
    };
    let both = all.iter().chain(&shut).filter(|(record, _)| asked(record));
    captures.keep(both.map(|(record, one)| (record, one)));
    let mut all = let_open(all, community, &launch.spared(), &paused);
    all.retain(|(record, _)| !keeps_shut(&cache, &marks, record));
    let chosen = now.config.plugins_mermaid.clone();
    drawn_by_one(&cache, &mut all, chosen.as_deref(), &backs, |first| {
        now.keep(|config| config.plugins_mermaid = Some(first.to_owned()))
            .is_ok()
    });
    #[cfg(tisty_flag = "plugin_api_next")]
    crate::plugins::kept::drawers::Chosen::read(&now.paths.private())
        .kept_to_all(all.iter_mut().map(|(_, one)| one));
    approved.keep(all.iter().map(|(record, _)| record.clone()));
    approved.catch_up(|kept| as_written(&cache, kept));
    sheets.keep(all.iter().map(|(record, one)| (record, one)));
    app.state::<crate::plugins::running::folders::Folders>()
        .keep(all.iter().map(|(record, one)| (record, one)));
    crate::plugins::running::trees::forget_all_but(
        &now.paths.private(),
        all.iter().map(|(record, _)| record),
    );
    cards.keep(all.iter().map(|(record, one)| (record, one)));
    live.keep(all.iter().map(|(record, one)| {
        let served = Served {
            folder: cache.join(PACKAGES).join(&record.id),
            uses: one.uses.clone(),
            files: Some(one.files.clone()),
            together: one.together,
        };
        (record.id.clone(), served)
    }));
    drop(now);
    #[cfg(tisty_flag = "plugin_api_next")]
    crate::plugin_mirroring::wake(&app, crate::plugin_mirroring::Wake::Look);
    #[cfg(tisty_flag = "plugin_api_next")]
    crate::plugin_next::drafts::all_begun(&app);
    crate::quick_keys::follow(&app, &captures);
    crate::plugins::running::setup::tell_open(
        &app,
        all.iter().map(|(record, _)| record.id.as_str()),
    );
    all.into_iter().map(|(_, one)| one).collect()
}

#[cfg(test)]
#[path = "open_test.rs"]
mod tests;
