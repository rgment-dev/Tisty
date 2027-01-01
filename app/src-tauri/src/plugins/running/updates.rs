use std::path::Path;
use std::sync::Mutex;

use tisty_plugin::record::Installed;
use tisty_plugin::trust::Provenance;

use super::installing::{Marked, copied, grants_of, narrowed, taken_back};
use crate::plugins::kept::approved::Approved;
use crate::plugins::kept::community::community_on;
use crate::plugins::kept::record::record_of;
use crate::plugins::running::frame::Live;
use crate::plugins::running::keys::Keyring;
use crate::plugins::running::looking::{Judged, Looked, Looking};
use crate::plugins::running::news::weighed;
use crate::plugins::running::refusals::told;
use crate::plugins::running::setup;
use crate::plugins::running::swap;
use crate::{Answer, Refusal, Session, elsewhere, held};

// Worked out again from the record as it is now: what the person changed since they were asked holds.
pub(super) fn answered(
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
    let was = record_of(cache, &admission.manifest().id)?;
    if judged.replaces.as_ref() != Some(&was.print) {
        return Err(Refusal::of("lookAgain"));
    }
    let news = weighed(cache, &was, admission).map_err(|looked| match looked {
        Looked::Refused { code, about } => Refusal::told(code, about),
        Looked::Card(_) => Refusal::of("lookAgain"),
    })?;
    // Without a signature its author is only a name anyone can write, so it never takes the place of another unseen.
    if admission.provenance() == Provenance::Loose && !marked.unverified {
        return Err(Refusal::of("unverified"));
    }
    let kept = news.record.granted.len();
    let mut record = news
        .answered(
            &grants_of(admission, &marked.taken)?,
            &grants_of(admission, &marked.accepted)?,
        )
        .map_err(|why| told(&why))?;
    // What the person had narrowed before comes through as it was: only what is new is chosen here.
    let mut new = Installed {
        granted: record.granted.split_off(kept),
        ..record.clone()
    };
    narrowed(&mut new, &marked.within, state)?;
    record.granted.extend(new.granted.iter().cloned());
    #[cfg(tisty_flag = "plugin_api_next")]
    let record = tisty_plugin::given::held(&was, record, &|was, now| {
        crate::plugins::door::taken_back::widening_nothing(state, was, now, &new.granted)
    });
    Ok(record)
}

fn failed(why: &std::io::Error) -> Refusal {
    Refusal::of(match why.kind() {
        std::io::ErrorKind::InvalidData => "lookAgain",
        _ => "unwritable",
    })
}

/// The new version takes the place of the one installed, which keeps what it saved, its settings, what it was
/// allowed and whether it was off. Whatever goes wrong, the one installed stays whole.
#[tauri::command]
pub async fn plugin_update(
    print: String,
    marked: Marked,
    app: tauri::AppHandle,
    window: tauri::WebviewWindow,
    looking: tauri::State<'_, Looking>,
) -> Answer<()> {
    use tauri::Manager;
    let judged = looking
        .take()
        .filter(|kept| kept.admission.print() == print && kept.replaces.is_some())
        .ok_or_else(|| Refusal::of("lookAgain"))?;
    let id = judged.admission.manifest().id.clone();
    setup::main_or_its_own(&window, &id)?;
    let within = app.clone();
    let (done, judged) = elsewhere(move || {
        let session = within.state::<Mutex<Session>>();
        let (approved, live) = (within.state::<Approved>(), within.try_state::<Live>());
        let open = Open {
            approved: &approved,
            live: live.as_deref(),
        };
        (updated(&session, &open, &judged, &marked), judged)
    })
    .await?;
    if let Err(refusal) = done {
        looking.give_back(judged);
        return Err(refusal);
    }
    setup::tell_replaced(&app, window.label(), &id);
    Ok(())
}

pub(super) struct Open<'a> {
    pub approved: &'a Approved,
    pub live: Option<&'a Live>,
}

pub(super) fn updated(
    session: &Mutex<Session>,
    open: &Open<'_>,
    judged: &Judged,
    marked: &Marked,
) -> Answer<()> {
    replaced(session, open, judged, marked)?;
    let private = held(session).paths.private();
    let new = judged.admission.manifest();
    // With the session let go, since the system may stop to ask the person. One left behind is still never sent.
    let _ =
        crate::plugins::kept::secrets::keep_declared(&private, &new.id, &new.contributes.settings);
    #[cfg(tisty_flag = "plugin_api_next")]
    {
        let plugins = held(session).paths.plugins();
        if let Ok(record) = record_of(&plugins, &new.id) {
            crate::plugins::running::history_kept::heard(session, &record);
        }
    }
    Ok(())
}

fn put_in_place(
    #[cfg_attr(not(tisty_flag = "plugin_api_next"), allow(unused_variables))] now: &Session,
    cache: &Path,
    record: &Installed,
    judged: &Judged,
) -> Answer<()> {
    #[cfg(tisty_flag = "plugin_api_next")]
    let was = record_of(cache, &record.id)?;
    #[cfg(tisty_flag = "plugin_api_next")]
    crate::plugins::kept::synced::turned(now, &was, record)
        .map_err(|_| Refusal::of("unwritable"))?;
    let swapped = swap::swapped(cache, record, judged.backing.as_ref());
    #[cfg(tisty_flag = "plugin_api_next")]
    if swapped.is_err() {
        let _ = crate::plugins::kept::synced::turned(now, record, &was);
    }
    swapped.map_err(|why| failed(&why))?;
    #[cfg(tisty_flag = "plugin_api_next")]
    crate::plugins::kept::drafts::turned(&now.paths, &was, record);
    Ok(())
}

fn replaced(
    session: &Mutex<Session>,
    open: &Open<'_>,
    judged: &Judged,
    marked: &Marked,
) -> Answer<()> {
    let _alone = crate::plugins::running::bundled::alone();
    let cache = held(session).paths.plugins();
    let id = &judged.admission.manifest().id;
    let part = swap::part(&cache, id).map_err(|why| failed(&why))?;
    let done = copied(&part, judged)
        .map_err(|why| failed(&why))
        .and_then(|()| {
            // Held to the end, so a permission changed or a list opened meanwhile never meets half of each version.
            let now = held(session);
            let record = answered(judged, marked, community_on(&now), &cache, &now.state)?;
            if taken_back(&record, judged, &Keyring::at(&cache)) {
                return Err(Refusal::of(match judged.backing {
                    Some(_) => "sealRevoked",
                    None => "sealTakenBack",
                }));
            }
            #[cfg(all(tisty_flag = "plugin_api_next", tisty_flag = "plugin_talks"))]
            let had = crate::plugin_next::talks::replaced(
                &now.paths.private(),
                &record_of(&cache, id)?,
                &record,
            )
            .map_err(|_| Refusal::of("unwritable"))?;
            open.approved.close(id);
            if let Some(live) = open.live {
                live.close(id);
            }
            let went = put_in_place(&now, &cache, &record, judged);
            #[cfg(all(tisty_flag = "plugin_api_next", tisty_flag = "plugin_talks"))]
            if went.is_err() {
                crate::plugin_next::talks::stayed(&now.paths.private(), id, &had);
            }
            went?;
            let _ = crate::plugins::running::health::paused(&cache, id, false);
            Ok(())
        });
    let _ = std::fs::remove_dir_all(&part);
    done
}
