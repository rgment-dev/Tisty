use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use tisty_plugin::Admission;
use tisty_plugin::api::SERVED;
use tisty_plugin::backing::{self, Against, backs};
use tisty_plugin::given;
use tisty_plugin::install;
use tisty_plugin::manifest::Reach;
use tisty_plugin::record::{Grant, Installed, PACKAGES, Standing};
use tisty_plugin::trust::Provenance;
use tisty_plugin::update::Paused;

use crate::plugins::kept::community::community_on;
use crate::plugins::kept::record::{in_one, installed, record_of, recorded, records_at};
use crate::plugins::running::bundled::{backed_by, backs_at};
use crate::plugins::running::keys::Keyring;
use crate::plugins::running::listing::{Row, judged_now, name_of, row_of, waits_for_an_answer};
use crate::plugins::running::looking::{Judged, Looking, Source};
use crate::plugins::running::open::locales_of;
use crate::plugins::running::refusals::{UNBACKED, told};
use crate::viewing::plugin_setup::{self, Changed};
use crate::{Answer, Refusal, Session, elsewhere, held};

#[path = "plugins_asked.rs"]
pub(crate) mod asked;
use asked::chosen_as;
pub use asked::key_of;
#[path = "plugins_places.rs"]
mod places;
pub use places::Places;
pub(crate) use places::{path_of, places_in};
#[cfg(tisty_flag = "plugin_api_next")]
#[path = "plugins_kept.rs"]
pub mod kept;
#[cfg(tisty_flag = "plugin_api_next")]
#[path = "plugins_left.rs"]
pub mod left;
#[path = "plugins_removing.rs"]
pub mod removing;
#[path = "plugins_sites.rs"]
pub mod sites;
#[path = "plugins_updates.rs"]
pub mod updates;

#[derive(Default, Deserialize)]
pub struct Marked {
    taken: Vec<String>,
    accepted: Vec<String>,
    within: BTreeMap<String, String>,
    #[serde(default)]
    unverified: bool,
}

fn grants_of(admission: &Admission, keys: &[String]) -> Answer<Vec<Grant>> {
    let offered: Vec<Grant> = admission.offered().iter().map(Grant::of).collect();
    keys.iter()
        .map(|key| {
            let one = offered.iter().find(|it| key_of(&it.id, &it.reach) == *key);
            one.cloned().ok_or_else(|| Refusal::of("notOffered"))
        })
        .collect()
}

fn narrow(grant: &mut Grant, picked: Option<&String>, state: &tisty_core::State) -> Answer<()> {
    let Some(kind) = chosen_as(&grant.id, &grant.reach) else {
        return Ok(());
    };
    let exists = |id: &str| match kind {
        "list" => id
            .parse()
            .is_ok_and(|id| state.lists.get(&id).is_some_and(|list| !list.archived)),
        _ => id.parse().is_ok_and(|id| {
            state
                .folders
                .get(&id)
                .is_some_and(|folder| !folder.archived)
        }),
    };
    match (picked, &grant.reach) {
        (Some(id), _) if exists(id) => grant.within = Some(id.clone()),
        (Some(_), _) => return Err(Refusal::of("scopeGone")),
        (None, Reach::Everything) => {}
        (None, _) => return Err(Refusal::of("scopeMissing")),
    }
    Ok(())
}

fn narrowed(
    record: &mut Installed,
    within: &BTreeMap<String, String>,
    state: &tisty_core::State,
) -> Answer<()> {
    record
        .granted
        .iter_mut()
        .try_for_each(|grant| narrow(grant, within.get(&key_of(&grant.id, &grant.reach)), state))
}

fn changed() -> std::io::Error {
    std::io::Error::new(
        std::io::ErrorKind::InvalidData,
        "the folder changed since it was looked at",
    )
}

// Each file is read again and held to the hash the dialog judged, so a folder changed since installs nothing.
fn copied(part: &Path, judged: &Judged) -> std::io::Result<()> {
    for (file, hash) in judged.package.files() {
        let bytes = match &judged.source {
            Source::Folder(folder) => std::fs::read(folder.join(file)).map_err(|why| {
                if why.kind() == std::io::ErrorKind::NotFound {
                    changed()
                } else {
                    why
                }
            })?,
            Source::Held(contents) => contents.get(file).cloned().ok_or_else(changed)?,
        };
        if tisty_plugin::package::sha256(&bytes) != *hash {
            return Err(changed());
        }
        let to = part.join(file);
        if let Some(up) = to.parent() {
            std::fs::create_dir_all(up)?;
        }
        std::fs::write(&to, bytes)?;
    }
    Ok(())
}

// A plugin starts with an empty store: a call still running when the one before was removed may have left one.
fn laid_down(
    private: &Path,
    cache: &Path,
    record: &Installed,
    judged: &Judged,
) -> std::io::Result<()> {
    crate::plugins::kept::own::forget(private, &record.id)?;
    tisty_core::api::programs::scripts::forget_all(cache, &record.id)?;
    crate::plugins::kept::sites::forget(private, &record.id)?;
    #[cfg(tisty_flag = "plugin_api_next")]
    crate::plugins::running::placed::forget(private, &record.id)?;
    crate::plugins::kept::settings::forget(private, &record.id)?;
    #[cfg(tisty_flag = "plugin_api_next")]
    crate::plugin_next::drafts::left_behind(private, &record.id);
    #[cfg(all(tisty_flag = "plugin_api_next", tisty_flag = "plugin_talks"))]
    crate::plugin_next::talks::forget(private, &record.id)?;
    written(cache, record, judged)?;
    // A yes to the one before, given while this one came in, is not this one's.
    #[cfg(tisty_flag = "plugin_api_next")]
    let _ = crate::plugins::kept::given_sites::forget(private, &record.id);
    Ok(())
}

fn taken_back(record: &Installed, judged: &Judged, keyring: &Keyring) -> bool {
    let held = keyring.held();
    let against = Against {
        roots: held.roots,
        keys: held.keys,
        prints: backed_by(),
    };
    !backs(record, &judged.package, judged.backing.as_ref(), &against)
}

fn written(cache: &Path, record: &Installed, judged: &Judged) -> std::io::Result<()> {
    let home = cache.join(PACKAGES);
    let part = home.join(format!("{}.part", record.id));
    let _ = std::fs::remove_dir_all(&part);
    if let Err(why) = copied(&part, judged) {
        let _ = std::fs::remove_dir_all(&part);
        return Err(why);
    }
    let at = home.join(&record.id);
    let _ = std::fs::remove_dir_all(&at);
    std::fs::rename(&part, &at)?;
    backing::keep(cache, &record.id, judged.backing.as_ref())?;
    let records = records_at(cache);
    std::fs::create_dir_all(&records)?;
    let said = serde_json::to_vec_pretty(record)?;
    given::beside(cache, record, || {
        in_one(&records.join(format!("{}.json", record.id)), &said)
    })
}

#[tauri::command]
pub async fn plugin_install(
    print: String,
    marked: Marked,
    app: tauri::AppHandle,
    looking: tauri::State<'_, Looking>,
) -> Answer<String> {
    use tauri::Manager;
    let judged = looking
        .take()
        .filter(|kept| kept.admission.print() == print)
        .ok_or_else(|| Refusal::of("lookAgain"))?;
    let (private, cache, chosen) = {
        let session = app.state::<Mutex<Session>>();
        let now = held(&session);
        let cache = now.paths.plugins();
        let chosen = chosen_record(&judged, &marked, community_on(&now), &cache, &now.state);
        (now.paths.private(), cache, chosen)
    };
    let record = match chosen {
        Ok(record) => record,
        Err(refusal) => {
            looking.give_back(judged);
            return Err(refusal);
        }
    };
    if taken_back(&record, &judged, &Keyring::at(&cache)) {
        return Err(Refusal::of(match judged.backing {
            Some(_) => "sealRevoked",
            None => "sealTakenBack",
        }));
    }
    let id = record.id.clone();
    let unmarked = cache.clone();
    elsewhere(move || {
        let _alone = crate::plugins::running::bundled::alone();
        #[cfg(tisty_flag = "plugin_api_next")]
        crate::plugin_next::clock::forget(&app, &record.id)?;
        laid_down(&private, &cache, &record, &judged)
    })
    .await?
    .map_err(|why| {
        Refusal::of(if why.kind() == std::io::ErrorKind::InvalidData {
            "lookAgain"
        } else {
            "unwritable"
        })
    })?;
    let _ = crate::plugins::running::bundled::unmark_removed(&unmarked, &id);
    Ok(id)
}

/// The officials the person removed, offered back from the installer's own copy, with no network.
#[tauri::command(async)]
pub fn plugins_away(
    app: tauri::AppHandle,
    session: tauri::State<'_, Mutex<Session>>,
) -> Vec<crate::plugins::running::bundled::Away> {
    use tauri::Manager;
    let Ok(resources) = app.path().resource_dir() else {
        return Vec::new();
    };
    let (cache, tongue) = {
        let now = held(&session);
        (
            now.paths.plugins(),
            crate::native::lang(now.locale.as_deref()),
        )
    };
    crate::plugins::running::bundled::away(&resources, &cache, tongue)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PausedUpdate {
    id: String,
    version: String,
}

fn paused_update(paused: &Paused) -> PausedUpdate {
    PausedUpdate {
        id: paused.record.id.clone(),
        version: paused.record.version.clone(),
    }
}

/// The plugins closed until the person answers what their new version asks for.
#[tauri::command(async)]
pub fn plugins_paused(
    app: tauri::AppHandle,
    session: tauri::State<'_, Mutex<Session>>,
) -> Vec<PausedUpdate> {
    use tauri::Manager;
    let Ok(resources) = app.path().resource_dir() else {
        return Vec::new();
    };
    let cache = held(&session).paths.plugins();
    crate::plugins::running::bundled::paused(&resources, &cache)
        .iter()
        .map(paused_update)
        .collect()
}

// A refusal here leaves the judged package in place, so the dialog can fix its choice without looking again.
fn chosen_record(
    judged: &Judged,
    marked: &Marked,
    community: bool,
    cache: &Path,
    state: &tisty_core::State,
) -> Answer<Installed> {
    let admission = &judged.admission;
    if !admission.is_official() && !community {
        return Err(Refusal::of("communityOff"));
    }
    let mut record = install::choose_each(
        admission,
        &grants_of(admission, &marked.taken)?,
        &grants_of(admission, &marked.accepted)?,
        &installed(cache),
    )
    .map_err(|why| told(&why))?;
    if admission.provenance() == Provenance::Loose && !marked.unverified {
        return Err(Refusal::of("unverified"));
    }
    narrowed(&mut record, &marked.within, state)?;
    Ok(record)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Kept {
    row: Row,
    paused: Option<PausedUpdate>,
    package: Option<crate::plugins::running::open::Opened>,
}

#[tauri::command(async)]
pub fn plugin_kept(
    id: String,
    app: tauri::AppHandle,
    window: tauri::WebviewWindow,
    session: tauri::State<'_, Mutex<Session>>,
) -> Answer<Kept> {
    use tauri::Manager;
    plugin_setup::main_or_its_own(&window, &id)?;
    let (cache, community) = {
        let now = held(&session);
        (now.paths.plugins(), community_on(&now))
    };
    let record = record_of(&cache, &id)?;
    let launches = crate::plugins::running::launch::read(&cache);
    let health = crate::plugins::running::health::marks(&cache);
    let paused = app.path().resource_dir().ok().and_then(|resources| {
        crate::plugins::running::bundled::paused(&resources, &cache)
            .iter()
            .find(|one| one.record.id == id)
            .map(paused_update)
    });
    let backs = backs_at(&cache);
    let (record, backed) = judged_now(&cache, record, &backs, |_| paused.is_some())?;
    Ok(Kept {
        row: Row {
            name: name_of(&app, &session, &record),
            ..row_of(
                &cache,
                &record,
                community,
                &launches,
                &health,
                backed,
                &locales_of(&cache, &record),
            )
        },
        paused,
        package: crate::plugins::running::open::opened(&cache, &record, &backs),
    })
}

// Taken away whole: its secrets and its store first, so one that cannot be emptied changes nothing, and its record
// before its package. The system may refuse to let go of a secret, so that goes before anything is lost.
pub(crate) fn removed(paths: &tisty_core::Paths, record: &Installed) -> std::io::Result<()> {
    let cache = &paths.plugins();
    crate::plugins::kept::secrets::forget(&paths.private(), &record.id)?;
    // Another plugin installed under its id would find what the person approved for this one.
    tisty_core::api::programs::scripts::forget_all(cache, &record.id)?;
    // Before the mark that it talked with an agent: one left behind would be asked about with nothing to tell it.
    #[cfg(tisty_flag = "plugin_api_next")]
    crate::plugin_next::reviews::calls::go_with(paths, record)?;
    crate::plugins::kept::own::forget(&paths.private(), &record.id)?;
    crate::plugins::kept::sites::forget(&paths.private(), &record.id)?;
    #[cfg(tisty_flag = "plugin_api_next")]
    crate::plugins::running::placed::forget(&paths.private(), &record.id)?;
    #[cfg(tisty_flag = "plugin_api_next")]
    crate::plugin_next::reviews::left(paths, record)?;
    crate::plugins::kept::settings::forget(&paths.private(), &record.id)?;
    #[cfg(all(tisty_flag = "plugin_api_next", tisty_flag = "plugin_talks"))]
    crate::plugin_next::talks::forget(&paths.private(), &record.id)?;
    crate::plugin_trees::forget(&paths.private(), &record.id);
    crate::plugins::kept::folders::forget(&paths.private(), &record.id)?;
    #[cfg(tisty_flag = "plugin_api_next")]
    crate::plugins::kept::drawers::forget(&paths.private(), &record.id)?;
    crate::plugin_bridge::proposed::disown(&paths.private(), &record.id);
    crate::plugin_agents::resolve::disown(&record.id);
    crate::plugin_agents::write::disown(&record.id);
    crate::plugin_agents::hooks::disown(&record.id);
    #[cfg(tisty_flag = "plugin_api_next")]
    crate::plugin_next::history::left(paths, &record.id);
    #[cfg(tisty_flag = "plugin_api_next")]
    crate::plugin_next::aside::disown(&record.id);
    #[cfg(tisty_flag = "plugin_api_next")]
    crate::plugin_bridge::net::forget(&record.id);
    // An official the installer carries would come back at the next start unless its removal is kept.
    if tisty_plugin::reserved(&record.id) {
        crate::plugins::running::bundled::mark_removed(cache, &record.id)?;
    }
    std::fs::remove_file(records_at(cache).join(format!("{}.json", record.id)))?;
    #[cfg(tisty_flag = "plugin_api_next")]
    crate::plugin_next::drafts::left_behind(&paths.private(), &record.id);
    let _ = given::forget(cache, &record.id);
    // One saved meanwhile, before the record was gone, would stay in the system with no one to let go of it.
    let _ = crate::plugins::kept::secrets::forget(&paths.private(), &record.id);
    // Installed again later, it starts without the mark that stopped it, paused it or turned it off.
    let _ = crate::plugins::running::health::unmarked(cache, &record.id);
    let _ = std::fs::remove_dir_all(cache.join(PACKAGES).join(&record.id));
    let _ = backing::keep(cache, &record.id, None);
    Ok(())
}

fn switched(
    mut record: Installed,
    key: &str,
    on: bool,
    warning_read: bool,
    within: Option<&String>,
    state: &tisty_core::State,
) -> Answer<Installed> {
    if on {
        let grant = record
            .off()
            .into_iter()
            .find(|one| key_of(&one.id, &one.reach) == key)
            .cloned()
            .ok_or_else(|| Refusal::of("notOffered"))?;
        let mut record =
            tisty_plugin::update::allow(record, &grant, warning_read).map_err(|why| told(&why))?;
        if let Some(taken) = record.granted.last_mut() {
            narrow(taken, within, state)?;
        }
        return Ok(record);
    }
    let before = record.clone();
    record
        .granted
        .retain(|one| key_of(&one.id, &one.reach) != key);
    if record.granted.len() == before.granted.len() {
        return Err(Refusal::of("notOffered"));
    }
    #[cfg(tisty_flag = "plugin_api_next")]
    let record = crate::plugins::door::taken_back::widening_nothing(state, &before, record, &[]);
    Ok(record)
}

#[tauri::command(async)]
pub fn plugin_grant(
    id: String,
    permission: String,
    on: bool,
    warning_read: bool,
    within: Option<String>,
    window: tauri::WebviewWindow,
    session: tauri::State<'_, Mutex<Session>>,
) -> Answer<()> {
    use tauri::Manager;
    plugin_setup::main_or_its_own(&window, &id)?;
    let app = window.app_handle();
    let cache = held(&session).paths.plugins();
    let judged = record_of(&cache, &id)?;
    let judged = if on {
        let waits = |id: &str| waits_for_an_answer(app, &cache, id);
        match judged_now(&cache, judged, &backs_at(&cache), waits)? {
            (judged, true) => judged,
            (_, false) => return Err(Refusal::of(UNBACKED)),
        }
    } else {
        judged
    };
    let now = held(&session);
    let record = record_of(&cache, &id)?;
    if !record.is_as_judged(&judged) {
        return Err(Refusal::of("lookAgain"));
    }
    #[cfg(tisty_flag = "plugin_api_next")]
    let before = record.clone();
    let changed = switched(
        record,
        &permission,
        on,
        warning_read,
        within.as_ref(),
        &now.state,
    )?;
    #[cfg(tisty_flag = "plugin_api_next")]
    crate::plugins::kept::synced::turned(&now, &before, &changed)
        .map_err(|_| Refusal::of("unwritable"))?;
    // What the person turns on or off holds for the very next call, not only once the plugins open again.
    #[cfg(tisty_flag = "plugin_api_next")]
    let after = changed.clone();
    let record = recorded(&cache, changed);
    #[cfg(tisty_flag = "plugin_api_next")]
    if record.is_err() {
        let _ = crate::plugins::kept::synced::turned(&now, &after, &before);
    }
    let record = record?;
    if record.standing(SERVED) != Standing::Ready
        && let Some(live) = app.try_state::<crate::plugins::running::frame::Live>()
    {
        live.close(&record.id);
    }
    #[cfg(tisty_flag = "plugin_api_next")]
    let changed = record.clone();
    app.state::<crate::plugins::kept::approved::Approved>()
        .renew(record);
    #[cfg(tisty_flag = "plugin_api_next")]
    crate::plugin_next::live::moved(app, tisty_plugin::watching::REACH, Some(&id));
    drop(now);
    #[cfg(tisty_flag = "plugin_api_next")]
    crate::plugin_next::history::heard(&session, &changed);
    plugin_setup::tell(app, window.label(), Changed::of(&id));
    Ok(())
}

// The window asks once the person said yes; what may be approved comes from the package on disk, never from the call.
#[tauri::command(async)]
pub fn plugin_linked_approve(
    id: String,
    patterns: Vec<String>,
    session: tauri::State<'_, Mutex<Session>>,
    approved: tauri::State<'_, crate::plugins::kept::approved::Approved>,
) -> Answer<()> {
    // One stopped while the person was answering is given nothing.
    let judged = approved.record(&id).ok_or_else(|| Refusal::of("gone"))?;
    let now = held(&session);
    let paths = now.paths.clone();
    if !record_of(&paths.plugins(), &id)?.is_as_judged(&judged) {
        return Err(Refusal::of(UNBACKED));
    }
    approved.renew(approved_linked(&paths.plugins(), &id, &patterns)?);
    drop(now);
    crate::plugin_bridge::knocked(&paths.private(), &patterns);
    Ok(())
}

#[tauri::command(async)]
pub fn plugin_linked_approved(
    id: String,
    session: tauri::State<'_, Mutex<Session>>,
) -> Answer<Vec<crate::plugin_bridge::Approval>> {
    let cache = held(&session).paths.plugins();
    Ok(crate::plugin_bridge::linked_approved(&record_of(
        &cache, &id,
    )?))
}

#[tauri::command(async)]
pub fn plugin_folders_kept(
    id: String,
    method: Option<String>,
    path: Option<String>,
    session: tauri::State<'_, Mutex<Session>>,
) -> Answer<Vec<crate::plugin_bridge::FolderKept>> {
    let (plugins, (private, shared)) = {
        let session = held(&session);
        (
            session.paths.plugins(),
            crate::plugin_bridge::folders_of(&session),
        )
    };
    let record = record_of(&plugins, &id)?;
    crate::plugin_bridge::folders_kept(
        (&private, shared.as_deref()),
        &record,
        method.as_deref(),
        path.as_deref(),
    )
    .map_err(|_| Refusal::of("invalid"))
}

/// Taken back from the next call on, whether the plugin is open or not.
#[tauri::command]
pub fn plugin_linked_withdraw(
    id: String,
    pattern: String,
    app: tauri::AppHandle,
    window: tauri::WebviewWindow,
    session: tauri::State<'_, Mutex<Session>>,
    approved: tauri::State<'_, crate::plugins::kept::approved::Approved>,
) -> Answer<()> {
    plugin_setup::main_or_its_own(&window, &id)?;
    let now = held(&session);
    approved.renew(withdrawn_linked(&now.paths.plugins(), &id, &pattern)?);
    drop(now);
    plugin_setup::tell(&app, window.label(), Changed::taken(&id, &pattern));
    Ok(())
}

fn withdrawn_linked(cache: &Path, id: &str, pattern: &str) -> Answer<Installed> {
    let mut record = record_of(cache, id)?;
    record.withdraw_linked(pattern).map_err(|why| told(&why))?;
    recorded(cache, record)
}

fn approved_linked(cache: &Path, id: &str, patterns: &[String]) -> Answer<Installed> {
    let mut record = record_of(cache, id)?;
    let manifest = crate::plugins::kept::approved::approved_manifest(cache, &record)
        .ok_or_else(|| Refusal::of("gone"))?;
    record
        .approve_linked(&manifest.linked, patterns)
        .map_err(|why| told(&why))?;
    recorded(cache, record)
}

/// The lists and folders a permission can be narrowed to, by their names now and their ids for keeps.
#[tauri::command(async)]
pub fn plugin_places(session: tauri::State<'_, Mutex<Session>>) -> Answer<Places> {
    Ok(places_in(&held(&session)))
}

#[tauri::command(async)]
pub fn plugins_met(session: tauri::State<'_, Mutex<Session>>) -> Answer<()> {
    held(&session).keep(|config| config.plugins_met = Some(true))
}

#[cfg(test)]
#[path = "plugins_test.rs"]
pub(crate) mod tests;
