use std::path::Path;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};

use tauri::AppHandle;
use tisty_carrier::{Hitch, Remote, SealedAs, Sealing, Turn, Turning, Wiped};
use tisty_core::DeviceId;
use tisty_core::config::CloudAt;
use tisty_core::witness::{self, Fact, channel};
use tisty_share_proto::cloud::CloudKey;

use crate::answers::relocating::Halted;
use crate::sealing::{
    Room, Turns, key_of, others_called, plain_kept, plain_of, refused_by, word_here,
};
use crate::{Answer, Refusal, Session, elsewhere, held};

/// Only a cloud more than one computer was let into may have had its key handed over without ML-KEM.
pub(crate) fn worth_it(session: &Session) -> bool {
    let state = &session.state;
    let gone = state.dropped.difference(&state.assistants).count();
    tisty_core::api::syncing::person::machines(state).len() + gone > 1
}

pub(crate) fn heard_left(turns: &Turns, now: SealedAs, left: usize) {
    if let Ok(mut held) = turns.key_left.lock() {
        *held = Some((now, left));
    }
}

pub(crate) fn left_heard(turns: &Turns, now: &SealedAs) -> Option<usize> {
    let held = turns.key_left.lock().ok()?;
    held.as_ref()
        .filter(|(heard, _)| heard == now)
        .map(|(_, left)| *left)
}

fn sealed_now(home: &Path) -> Answer<SealedAs> {
    match tisty_carrier::sealing_in(&word_here(home)) {
        Sealing::Sealed(said) => Ok(said),
        _ => Err(Refusal::of("sealingNoCloud")),
    }
}

/// These take themselves for the release that turns a key and know nothing of it: they would only wait for ever.
const TOO_EARLY: [&str; 2] = ["1.61.0-rc.1", "1.61.0-rc.2"];

/// The other computers that have to be updated before the key of this cloud is turned.
pub(crate) fn behind_a_rekey(session: &Session) -> Vec<String> {
    let state = &session.state;
    let too_early = |device: &&DeviceId| {
        state
            .runs
            .get(*device)
            .and_then(|runs| runs.split('+').next())
            .is_some_and(|runs| TOO_EARLY.contains(&runs))
    };
    let mut behind = state.not_yet_on(tisty_carrier::REKEYS);
    let machines = state.devices.difference(&state.assistants);
    behind.extend(machines.filter(too_early).cloned());
    others_called(session, behind)
}

/// The cloud, once every computer knows how to follow and none has to sync what it wrote late in the clear. What stays
/// readable there for any other reason holds nothing back: a key is turned from what is sealed to what is sealed.
pub(crate) fn turning_from(session: &Session, home: &Path) -> Answer<SealedAs> {
    if !behind_a_rekey(session).is_empty() {
        return Err(Refusal::of("sealingBehind"));
    }
    let now = sealed_now(home)?;
    match plain_kept(home, &now.cloud) {
        None => Err(Refusal::of("sealingPlainFirst")),
        Some(_) => Ok(now),
    }
}

#[tauri::command(async)]
pub async fn rekey_room(session: tauri::State<'_, Mutex<Session>>) -> Answer<Room> {
    let (plain, home, at) = plain_of(&session)?;
    let turned = sealed_now(&home)?.turned;
    elsewhere(move || {
        let free = plain.room().ok().flatten();
        let needed = tisty_carrier::rekey_size(&*plain, turned)
            .map_err(|hitch| refused_by(hitch, &at.provider))?;
        Ok(Room { free, needed })
    })
    .await?
}

#[tauri::command(async)]
pub async fn rekey_begin(
    app: AppHandle,
    session: tauri::State<'_, Mutex<Session>>,
    turns: tauri::State<'_, Turns>,
) -> Answer<()> {
    let seed =
        crate::identity::confirmed_seed(&session)?.ok_or_else(|| Refusal::of("sealingPhrase"))?;
    let (plain, home, at) = plain_of(&session)?;
    let (now, device) = {
        let session = held(&session);
        (
            turning_from(&session, &home)?,
            session.config.device_id.0.clone(),
        )
    };
    let keys = (
        CloudKey::of_turn(&seed, now.turned),
        CloudKey::of_turn(&seed, now.turned + 1),
    );
    let there = home.clone();
    let begun = elsewhere(move || Turning::rekey(plain, &there, keys, &now.cloud, &device)).await?;
    if let Err(hitch) = begun
        && Turning::left(&home).is_none()
    {
        return Err(refused_by(hitch, &at.provider));
    }
    crate::sealing::set_going(&turns, &home);
    crate::sealing::drive(app);
    Ok(())
}

fn finished(
    session: &Mutex<Session>,
    turns: &Turns,
    (plain, home): (Arc<dyn Remote>, &Path),
    asked: bool,
) -> Answer<Result<Wiped, Hitch>> {
    let now = sealed_now(home)?;
    if now.turned == 0 {
        return Ok(Ok(Wiped {
            gone: 0,
            left: 0,
            late: false,
        }));
    }
    let key = key_of(session, &now)?;
    let wiped = tisty_carrier::finish_rekey(plain, home, &key, &now.cloud, asked);
    if let Ok(wiped) = &wiped {
        heard_left(turns, now, wiped.left);
    }
    Ok(wiped)
}

/// Asked when the card opens, as only the provider tells what of the key before is still there.
#[tauri::command(async)]
pub async fn rekey_left(app: AppHandle) -> Answer<usize> {
    finishing(app, false).await.map(|wiped| wiped.left)
}

#[tauri::command(async)]
pub async fn rekey_finish(app: AppHandle, turns: tauri::State<'_, Turns>) -> Answer<usize> {
    if turns.wiping.swap(true, Ordering::AcqRel) {
        return Err(Refusal::of("sealingWiping"));
    }
    let wiped = finishing(app, true).await;
    turns.wiping.store(false, Ordering::Release);
    match &wiped {
        Ok(wiped) => witness::note(
            channel::CLOUD,
            "the copy of the key before was deleted",
            &[
                ("gone", Fact::Count(wiped.gone)),
                ("left", Fact::Count(wiped.left)),
            ],
        ),
        Err(refusal) => witness::warn(
            channel::CLOUD,
            "the copy of the key before could not be deleted",
            &[("why", Fact::Code(refusal.code))],
        ),
    }
    wiped.map(|wiped| wiped.gone)
}

async fn finishing(app: AppHandle, asked: bool) -> Answer<Wiped> {
    use tauri::Manager;
    elsewhere(move || {
        let session = app.state::<Mutex<Session>>();
        let (plain, home, at) = plain_of(&session)?;
        finished(&session, &app.state::<Turns>(), (plain, &home), asked)?
            .map_err(|hitch| refused_by(hitch, &at.provider))
    })
    .await?
}

/// A round that heard the cloud went on to another key lets go of this one at once and asks for the next, rather than
/// waiting for the round after.
pub(crate) async fn let_go_of_the_past(app: &AppHandle, session: &Mutex<Session>) {
    use tauri::Manager;
    if dropped(session).await {
        app.state::<crate::handed::Knocking>().look_now();
        crate::handed::tend(app.clone());
    }
}

/// Whether this machine held a key and now holds none.
async fn dropped(session: &Mutex<Session>) -> bool {
    let had = held(session).reach.keyed().is_some();
    crate::identity::seal_the_cloud(session).await;
    had && held(session).reach.keyed().is_none()
}

/// Refuses while the key of the cloud in use turns, here or on another machine.
pub(crate) fn not_turning(home: &Path) -> Answer<()> {
    if Turning::left(home).is_some_and(|left| left.turn == Turn::Rekey) {
        return Err(Refusal::of("cloudSealingHere"));
    }
    match tisty_carrier::turn_of(&word_here(home)) {
        Some(Turn::Rekey) => Err(Refusal::of("cloudSealing")),
        _ => Ok(()),
    }
}

/// Asked before a cloud is left: once the word is there nobody can turn its key any more, nor empty it with a copy of
/// the key before still in it. One deleted whole has nothing left to say, and holds nobody back.
pub(crate) fn ready_to_leave(
    session: &Mutex<Session>,
    turns: &Turns,
    at: &CloudAt,
) -> Result<(), Halted> {
    let home = held(session).reach.home_of(at);
    not_turning(&home)?;
    if tisty_carrier::sealed_in(&word_here(&home)).is_none_or(|now| now.turned == 0) {
        return Ok(());
    }
    let plain = crate::sealing::reached(&home, at)?;
    if tisty_carrier::deleted_whole(&*plain, &home)
        .map_err(|hitch| Halted::by(hitch, &at.provider))?
    {
        return Ok(());
    }
    let left = finished(session, turns, (plain, &home), false)?
        .map_err(|hitch| Halted::by(hitch, &at.provider))?
        .left;
    match left {
        0 => Ok(()),
        _ => Err(Refusal::of("cloudKeyLeft").into()),
    }
}

#[cfg(test)]
#[path = "rekeying_test.rs"]
mod tests;
