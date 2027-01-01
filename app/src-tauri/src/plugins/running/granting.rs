use std::path::Path;
use std::sync::Mutex;

use tisty_plugin::api::SERVED;
use tisty_plugin::manifest::Reach;
use tisty_plugin::record::{Grant, Installed, Standing};

use crate::plugins::kept::asked::{chosen_as, key_of};
use crate::plugins::kept::record::{record_of, recorded};
use crate::plugins::running::bundled::backs_at;
use crate::plugins::running::listing::{judged_now, waits_for_an_answer};
use crate::plugins::running::refusals::{UNBACKED, told};
use crate::plugins::running::setup::{self, Changed};
use crate::{Answer, Refusal, Session, held};

pub(crate) fn narrow(
    grant: &mut Grant,
    picked: Option<&String>,
    state: &tisty_core::State,
) -> Answer<()> {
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
    setup::main_or_its_own(&window, &id)?;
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
    crate::plugins::kept::watches::moved(app, tisty_plugin::watching::REACH, Some(&id));
    drop(now);
    #[cfg(tisty_flag = "plugin_api_next")]
    crate::plugins::running::history_kept::heard(&session, &changed);
    setup::tell(app, window.label(), Changed::of(&id));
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
) -> Answer<Vec<crate::plugins::kept::linked_approved::Approval>> {
    let cache = held(&session).paths.plugins();
    Ok(crate::plugins::kept::linked_approved::linked_approved(
        &record_of(&cache, &id)?,
    ))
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
    setup::main_or_its_own(&window, &id)?;
    let now = held(&session);
    approved.renew(withdrawn_linked(&now.paths.plugins(), &id, &pattern)?);
    drop(now);
    setup::tell(&app, window.label(), Changed::taken(&id, &pattern));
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

#[cfg(test)]
#[path = "granting_test.rs"]
mod tests;
