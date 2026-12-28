use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Manager};
use tisty_carrier::{Hitch, Left, Remote, SealedAs, Sealing, Stepped, Turn, Turning};
use tisty_core::config::CloudAt;
use tisty_core::witness::{self, Fact, channel};
use tisty_core::{DeviceId, Op};
use tisty_share_proto::cloud::CloudKey;

use crate::to_window::ToWindow;
use crate::{Answer, Refusal, Session, elsewhere, held};

const ORPHANED_AFTER: u64 = 7 * 24 * 60 * 60;
const PLAIN_WIPED: &str = "plain-wiped";
const SETTLING_FOR: Duration = Duration::from_secs(30);
const LOOKING_EVERY: Duration = Duration::from_secs(5);
const BROKE_TRIES: u32 = 3;
const BROKE_AGAIN: Duration = Duration::from_secs(20);

/// Every drive or cancel moves `driven` on, so a thread left from before sees it no longer carries the turn.
/// `keying` keeps the key named at a claim from landing after a cancel has taken it back.
#[derive(Default)]
pub struct Turns {
    driven: AtomicU64,
    last: Mutex<Option<Told>>,
    keying: Mutex<()>,
    pub(crate) wiping: AtomicBool,
    /// How much of the copy of the key before is still up there, as last heard, for the word it was heard under.
    pub(crate) key_left: Mutex<Option<(SealedAs, usize)>>,
}

impl Turns {
    /// Whether files are changing in the cloud now; a turn stopped or waiting for it loses nothing if Tisty goes.
    pub(crate) fn moving(&self) -> bool {
        let last = self.last.lock().unwrap_or_else(PoisonError::into_inner);
        self.wiping.load(Ordering::Acquire)
            || last
                .as_ref()
                .is_some_and(|said| !said.stopped && said.waiting.is_none())
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Told {
    pub turn: &'static str,
    pub step: &'static str,
    pub done: usize,
    pub left: usize,
    pub refused: usize,
    pub damaged: usize,
    pub stopped: bool,
    pub why: Option<String>,
    /// Whom or what the reason is about.
    pub about: Option<String>,
    /// The damaged documents this computer has no last text of.
    pub missing: Vec<crate::damaged::Damaged>,
    /// The computers whose history was not read here yet, when that is all that holds it back.
    pub unread: Option<Vec<String>>,
    pub waiting: Option<&'static str>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Shown {
    pub cloud: Option<String>,
    pub state: &'static str,
    pub joined: bool,
    pub held: bool,
    pub confirmed: bool,
    pub phrase_elsewhere: bool,
    pub behind: Vec<String>,
    pub turning: Option<Told>,
    pub orphan: bool,
    pub wiping: bool,
    pub plain_left: bool,
    /// Files still unencrypted after a wipe that no computer has to finish; null until one ends so.
    pub plain_kept: Option<usize>,
    pub reading: Option<tisty_carrier::Reading>,
    pub turned: u32,
    /// The other computers whose Tisty does not know how a key turns, or none where turning it is not offered.
    pub rekey: Option<Vec<String>>,
    pub key_left: Option<usize>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Room {
    pub free: Option<u64>,
    pub needed: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Cleared {
    pub gone: usize,
    pub left: usize,
    /// Whether what is left waits on a computer that wrote unencrypted after the cloud was encrypted.
    pub late: bool,
}

pub(crate) fn turned_at(session: &Session) -> Option<(CloudAt, PathBuf)> {
    let at = tisty_carrier::cloud_of(session.config.sync.as_ref())?.clone();
    let home = session.reach.home_of(&at);
    Some((at, home))
}

pub(crate) fn word_here(home: &Path) -> String {
    std::fs::read_to_string(tisty_carrier::mirrored_at(home).join("tisty.toml")).unwrap_or_default()
}

// This machine runs a build that knows how a cloud turns, so only the others are waited for.
pub(crate) fn behind(session: &Session, release: &str) -> Vec<String> {
    others_called(session, session.state.not_yet_on(release))
}

pub(crate) fn others_called(session: &Session, devices: Vec<DeviceId>) -> Vec<String> {
    let here = &session.config.device_id;
    devices
        .into_iter()
        .filter(|device| device != here)
        .map(|device| session.state.called(&device))
        .collect()
}

fn said_of(turn: Turn) -> &'static str {
    match turn {
        Turn::On => "on",
        Turn::Off => "off",
        Turn::Rekey => "rekey",
    }
}

fn told_last(turns: &Turns, turn: Turn) -> Option<Told> {
    turns
        .last
        .lock()
        .ok()
        .and_then(|last| last.clone())
        .filter(|told| told.turn == said_of(turn))
}

#[tauri::command(async)]
pub fn sealing_shown(
    session: tauri::State<'_, Mutex<Session>>,
    turns: tauri::State<'_, Turns>,
) -> Answer<Shown> {
    let (kept, confirmed) = crate::identity::standing(&session)?;
    let session = held(&session);
    let phrase_elsewhere = !kept && session.state.persons.names_a_person();
    let Some((at, home)) = turned_at(&session) else {
        return Ok(Shown {
            cloud: None,
            state: "none",
            joined: false,
            held: kept,
            confirmed,
            phrase_elsewhere,
            behind: Vec::new(),
            turning: None,
            orphan: false,
            wiping: false,
            plain_left: false,
            plain_kept: None,
            reading: None,
            turned: 0,
            rekey: None,
            key_left: None,
        });
    };
    let word = word_here(&home);
    let sealed_as = match tisty_carrier::sealing_in(&word) {
        Sealing::Sealed(said) => Some(said),
        _ => None,
    };
    let ours = Turning::left(&home);
    let state = match (tisty_carrier::sealing_in(&word), &ours) {
        (_, Some(_)) => "turning",
        (Sealing::Sealed(said), None)
            if session
                .reach
                .keyed()
                .is_none_or(|keyed| !keyed.reads(&said)) =>
        {
            "locked"
        }
        (Sealing::Sealed(_), None) => "sealed",
        (Sealing::Copying(_) | Sealing::Closed, None) => "elsewhere",
        (Sealing::Plain | Sealing::Unsaid, None) => "plain",
    };
    let turning =
        ours.map(|left| told_last(&turns, left.turn).unwrap_or_else(|| standing_of(&left)));
    let orphan = state == "elsewhere"
        && tisty_carrier::idle_for(&word).is_some_and(|idle| idle >= ORPHANED_AFTER);
    let named = tisty_carrier::sealed_in(&word);
    let turned = named.as_ref().map_or(0, |said| said.turned);
    let rekey = (state == "sealed" && turned == 0 && crate::rekeying::worth_it(&session))
        .then(|| crate::rekeying::behind_a_rekey(&session));
    Ok(Shown {
        cloud: Some(at.provider),
        state,
        joined: crate::handed::joined_here(&session, &home),
        held: kept,
        confirmed,
        phrase_elsewhere,
        behind: behind(&session, tisty_carrier::TURNS),
        turning,
        orphan,
        wiping: turns.wiping.load(Ordering::Acquire),
        plain_left: sealed_as
            .as_ref()
            .is_some_and(|said| plain_left(&home, &said.cloud)),
        plain_kept: sealed_as.and_then(|said| plain_kept(&home, &said.cloud)),
        reading: tisty_carrier::reading(&home),
        turned,
        rekey,
        key_left: named.and_then(|said| crate::rekeying::left_heard(&turns, &said)),
    })
}

// Built off the session's lock, since reaching the provider reads its secrets and may wait on the keychain.
pub(crate) fn reached(home: &Path, at: &CloudAt) -> Answer<Arc<dyn Remote>> {
    crate::reaching::plain_at(home, at).map_err(|why| {
        witness::warn(
            channel::CLOUD,
            "the cloud could not be reached to turn it",
            &[("why", Fact::Why(why))],
        );
        Refusal::of("cloudNotNow")
    })
}

pub(crate) fn plain_of(session: &Mutex<Session>) -> Answer<(Arc<dyn Remote>, PathBuf, CloudAt)> {
    let (at, home) = turned_at(&held(session)).ok_or_else(|| Refusal::of("sealingNoCloud"))?;
    Ok((reached(&home, &at)?, home, at))
}

pub(crate) fn refused_by(hitch: Hitch, provider: &str) -> Refusal {
    if matches!(hitch, Hitch::Busy { .. }) {
        return Refusal::of("sealingBusy");
    }
    match tisty_carrier::pause_for(hitch, provider) {
        Err(trouble) => crate::said(trouble),
        Ok(_) => Refusal::of("cloudNotNow"),
    }
}

fn said_sealed(session: &Mutex<Session>, cloud: String, named: Option<String>) -> Answer<()> {
    held(session)
        .commit(Op::CloudSealed { s: cloud, k: named })
        .map_err(|e| {
            crate::blamed(
                channel::STORE,
                "the turn of the cloud could not be written",
                e,
            )
        })
}

pub(crate) fn keyed(session: &Mutex<Session>, cloud: &str, named: &str) -> Answer<()> {
    let known = held(session).state.sealed.get(cloud).cloned();
    match known.as_deref() == Some(named) {
        true => Ok(()),
        false => said_sealed(session, cloud.to_string(), Some(named.to_string())),
    }
}

pub(crate) fn key_of(session: &Mutex<Session>, sealed: &SealedAs) -> Answer<CloudKey> {
    crate::identity::cloud_key(session, sealed)?.ok_or_else(|| Refusal::of("sealingPhrase"))
}

// While the key turns both are needed: the one before opens what is copied, and the next one seals it.
fn resumed(
    session: &Mutex<Session>,
    plain: Arc<dyn Remote>,
    home: &Path,
    left: &Left,
) -> Answer<(Turning, CloudKey)> {
    let other = || Refusal::of("cloudOtherPhrase");
    let key = crate::identity::key_named(session, &left.cloud, &left.named)?.ok_or_else(other)?;
    let copies = left.turn == Turn::Rekey && !left.switched && !left.giving_up;
    let turning = match (copies, left.turned.checked_sub(1)) {
        (true, Some(before)) => {
            let was = key_of(session, &SealedAs::of(left.cloud.as_str(), before))?;
            Turning::resume_rekey(plain, home, (was, key.clone()))
        }
        _ => Turning::resume(plain, home, key.clone()),
    };
    Ok((turning.ok_or_else(other)?, key))
}

#[tauri::command(async)]
pub async fn sealing_room(session: tauri::State<'_, Mutex<Session>>) -> Answer<Room> {
    let (plain, _, at) = plain_of(&session)?;
    elsewhere(move || {
        let free = plain.room().ok().flatten();
        let needed =
            tisty_carrier::turn_size(&*plain).map_err(|hitch| refused_by(hitch, &at.provider))?;
        Ok(Room { free, needed })
    })
    .await?
}

fn chosen_cloud(session: &Session, on: bool) -> Answer<String> {
    if !behind(session, tisty_carrier::TURNS).is_empty() {
        return Err(Refusal::of("sealingBehind"));
    }
    let (_, home) = turned_at(session).ok_or_else(|| Refusal::of("sealingNoCloud"))?;
    match (on, tisty_carrier::sealing_in(&word_here(&home))) {
        (true, _) => tisty_core::store::peek_identity(session.paths.store()),
        (false, Sealing::Sealed(said)) if said.turned > 0 => {
            return Err(Refusal::of("sealingTurned"));
        }
        (false, Sealing::Sealed(said)) => Some(said.cloud),
        (false, _) => None,
    }
    .ok_or_else(|| Refusal::of("sealingNoCloud"))
}

// Turning on names the key once the claim stands, while every machine still reads plain; a cancel since keeps it unsaid.
fn claim_keyed(app: &AppHandle, home: &Path, cloud: &str, named: &str) {
    let turns = app.state::<Turns>();
    let _keying = turns.keying.lock().unwrap_or_else(PoisonError::into_inner);
    if !Turning::left(home).is_some_and(|left| left.on && !left.giving_up) {
        return;
    }
    let session = app.state::<Mutex<Session>>();
    let paths = held(&session).paths.clone();
    crate::keying::noted(&paths, cloud, named, crate::keying::now());
    if let Err(why) = keyed(&session, cloud, named) {
        witness::warn(
            channel::CLOUD,
            "the key of a cloud being sealed could not be named yet",
            &[("why", Fact::Why(why.code.to_string()))],
        );
    }
}

// An emptied cloud may have lost every sign of the keys done with, and the signed log still names the last one.
fn turn_to_seal(
    (plain, home, cloud): (Arc<dyn Remote>, PathBuf, String),
    logged: Option<&CloudKey>,
) -> Result<u32, Hitch> {
    if let Some(logged) = logged {
        tisty_carrier::key_used(&home, &SealedAs::of(cloud.as_str(), logged.turned()))?;
    }
    tisty_carrier::turn_to_seal(&*plain, &home, &cloud)
}

#[tauri::command(async)]
pub async fn sealing_begin(
    app: AppHandle,
    session: tauri::State<'_, Mutex<Session>>,
    turns: tauri::State<'_, Turns>,
    on: bool,
) -> Answer<()> {
    let (cloud, device) = {
        let session = held(&session);
        (
            chosen_cloud(&session, on)?,
            session.config.device_id.0.clone(),
        )
    };
    let seed =
        crate::identity::confirmed_seed(&session)?.ok_or_else(|| Refusal::of("sealingPhrase"))?;
    let (plain, home, at) = plain_of(&session)?;
    let turned = match on {
        true => {
            let known = crate::keying::said_of(&held(&session), &cloud);
            let asked = (plain.clone(), home.clone(), cloud.clone());
            let past = known.and_then(|(named, _)| CloudKey::of_named(&seed, &cloud, &named));
            elsewhere(move || turn_to_seal(asked, past.as_ref()))
                .await?
                .map_err(|hitch| refused_by(hitch, &at.provider))?
        }
        false => 0,
    };
    let key = CloudKey::of_turn(&seed, turned);
    let named = key.named_for(&cloud);
    let turn = if on { Turn::On } else { Turn::Off };
    let (said, there) = (cloud.clone(), home.clone());
    let begun = elsewhere(move || Turning::begin(plain, &there, key, &said, &device, turn)).await?;
    if let Err(hitch) = begun {
        if Turning::left(&home).is_some() {
            drive(app);
        }
        return Err(refused_by(hitch, &at.provider));
    }
    let unmarked = home.clone();
    let _ = elsewhere(move || unmark_wiped(&unmarked)).await;
    set_going(&turns, &home);
    if on {
        let keying = app.clone();
        elsewhere(move || claim_keyed(&keying, &home, &cloud, &named)).await?;
    }
    drive(app);
    Ok(())
}

#[tauri::command(async)]
pub fn sealing_resume(app: AppHandle) {
    drive(app);
}

// The key is taken back under the turn's lock and before anything is undone, so a plain place is never left with it named.
fn given_up(
    app: &AppHandle,
    plain: Arc<dyn Remote>,
    home: &Path,
    store: &str,
    provider: &str,
) -> Answer<bool> {
    let session = app.state::<Mutex<Session>>();
    let turns = app.state::<Turns>();
    let _keying = turns.keying.lock().unwrap_or_else(PoisonError::into_inner);
    let mut refused = None;
    let mut unkeyed = |on: bool, cloud: &str| -> Result<(), Hitch> {
        if !on {
            return Ok(());
        }
        said_sealed(&session, cloud.to_string(), None).map_err(|refusal| {
            refused = Some(refusal);
            Hitch::Broke("the key could not be taken back".into())
        })?;
        let paths = held(&session).paths.clone();
        crate::keying::let_be_plain(&paths, cloud);
        Ok(())
    };
    let done = match Turning::left(home) {
        Some(left) => resumed(&session, plain, home, &left)?
            .0
            .abort(|| unkeyed(left.on, &left.cloud)),
        None => {
            let turned = tisty_carrier::sealed_in(&word_here(home)).map_or(0, |said| said.turned);
            let key = key_of(&session, &SealedAs::of(store, turned))?;
            Turning::orphaned(plain, home, key, store, ORPHANED_AFTER, |turn| {
                unkeyed(turn == Turn::On, store)
            })
            .map(|turn| turn.is_some())
        }
    };
    done.map_err(|hitch| {
        refused
            .take()
            .unwrap_or_else(|| refused_by(hitch, provider))
    })
}

#[tauri::command(async)]
pub async fn sealing_cancel(
    app: AppHandle,
    session: tauri::State<'_, Mutex<Session>>,
    turns: tauri::State<'_, Turns>,
) -> Answer<()> {
    turns.driven.fetch_add(1, Ordering::AcqRel);
    let cancelled = cancelled(&app, &session).await;
    // Whatever stopped short of giving the turn up leaves it to be carried on, so it is driven again.
    if !matches!(cancelled, Ok(true)) {
        drive(app.clone());
    }
    if cancelled? {
        told(&app, &turns, None);
        let cloud = turned_at(&held(&session));
        if let Some((_, home)) = cloud {
            brought_in(&app, &home);
        }
    }
    Ok(())
}

async fn cancelled(app: &AppHandle, session: &Mutex<Session>) -> Answer<bool> {
    let (plain, home, at) = plain_of(session)?;
    let store = tisty_core::store::peek_identity(held(session).paths.store())
        .ok_or_else(|| Refusal::of("sealingNoCloud"))?;
    let app = app.clone();
    elsewhere(move || given_up(&app, plain, &home, &store, &at.provider)).await?
}

#[tauri::command(async)]
pub async fn sealing_wipe(
    app: AppHandle,
    session: tauri::State<'_, Mutex<Session>>,
    turns: tauri::State<'_, Turns>,
) -> Answer<Cleared> {
    if turns.wiping.swap(true, Ordering::AcqRel) {
        return Err(Refusal::of("sealingWiping"));
    }
    witness::note(
        channel::CLOUD,
        "deleting the old unencrypted copy began",
        &[],
    );
    let wiped = wiped_behind(app, &session).await;
    turns.wiping.store(false, Ordering::Release);
    match &wiped {
        Ok(cleared) => witness::note(
            channel::CLOUD,
            "the old unencrypted copy was deleted",
            &[
                ("gone", Fact::Count(cleared.gone)),
                ("left", Fact::Count(cleared.left)),
            ],
        ),
        Err(refusal) => witness::warn(
            channel::CLOUD,
            "the old unencrypted copy could not be deleted",
            &[("why", Fact::Code(refusal.code))],
        ),
    }
    wiped
}

/// The documents the log says were deleted for good and nothing names any more, or none where it was not read whole.
pub(crate) fn deleted_for_good(session: &Mutex<Session>) -> Option<BTreeSet<String>> {
    let (state, store) = {
        let mut session = held(session);
        session.reload().ok()?;
        if session.set_aside || session.stale() {
            return None;
        }
        (session.state.clone(), session.paths.store())
    };
    let named = |file: &String| {
        tisty_core::api::documents::trash::holds_file(&state, file)
            || state.docs.values().any(|one| one.file == *file)
    };
    let gone: BTreeSet<String> = state
        .shed
        .iter()
        .filter(|file| !named(file))
        .cloned()
        .collect();
    (gone.is_empty() || understood_whole(&store).unwrap_or(false)).then_some(gone)
}

// An optional event of a later Tisty is skipped as the log is read, and it could be what names a document again.
fn understood_whole(store: &Path) -> std::io::Result<bool> {
    use std::io::BufRead;
    use tisty_core::event::{KNOWN_OPS, RETIRED_OPS};
    #[derive(serde::Deserialize)]
    struct Said {
        #[serde(default)]
        op: String,
    }
    let known = |line: &str| {
        line.trim().is_empty()
            || !matches!(
                tisty_core::seal::read(line.as_bytes()),
                tisty_core::seal::Line::Other
            )
            || serde_json::from_str::<Said>(line).is_ok_and(|said| {
                KNOWN_OPS.contains(&said.op.as_str()) || RETIRED_OPS.contains(&said.op.as_str())
            })
    };
    for device in std::fs::read_dir(store)? {
        let device = device?;
        if !device.file_type()?.is_dir() {
            continue;
        }
        for one in std::fs::read_dir(device.path())? {
            let one = one?;
            if !one
                .file_name()
                .to_str()
                .is_some_and(tisty_core::store::is_segment)
            {
                continue;
            }
            for line in std::io::BufReader::new(std::fs::File::open(one.path())?).lines() {
                if !known(&line?) {
                    return Ok(false);
                }
            }
        }
    }
    Ok(true)
}

async fn wiped_behind(app: AppHandle, session: &Mutex<Session>) -> Answer<Cleared> {
    let (plain, home, at) = plain_of(session)?;
    let sealed = match tisty_carrier::sealing_in(&word_here(&home)) {
        Sealing::Sealed(said) => said,
        _ => return Err(Refusal::of("sealingNoCloud")),
    };
    let key = key_of(session, &sealed)?;
    let cloud = sealed.cloud;
    let marked = (home.clone(), cloud.clone());
    let data = held(session).paths.data().to_path_buf();
    let wiped = elsewhere(move || {
        let said = || deleted_for_good(&app.state::<Mutex<Session>>());
        let deleted = tisty_carrier::Deleted {
            data: &data,
            said: &said,
        };
        tisty_carrier::wipe_behind_knowing(plain, &home, key, &cloud, &deleted)
    })
    .await?
    .map_err(|hitch| refused_by(hitch, &at.provider))?;
    let _ = elsewhere(move || remembered(&marked.0, &marked.1, &wiped)).await;
    Ok(Cleared {
        gone: wiped.gone,
        left: wiped.left,
        late: wiped.late,
    })
}

// What can only stay unencrypted holds no change of key back, but a computer that wrote late still has to be heard.
fn remembered(home: &Path, cloud: &str, wiped: &tisty_carrier::Wiped) {
    match wiped.late {
        true => unmark_wiped(home),
        false => mark_wiped(&home.join(PLAIN_WIPED), cloud, wiped.left),
    }
}

/// A place come to sealed, with nothing in the clear beside it, has no copy to wipe before its key is changed. One that
/// cannot be told stays as it was.
pub(crate) fn arrived_sealed(session: &Mutex<Session>, at: &CloudAt, born: Option<String>) {
    let home = held(session).reach.home_of(at);
    let there = crate::reaching::looked_at(&home, at).ok();
    let sealed = there.and_then(|there| {
        tisty_carrier::only_sealed_in(&*there, &home, born)
            .ok()
            .flatten()
    });
    if let Some(cloud) = sealed
        && std::fs::create_dir_all(&home).is_ok()
    {
        mark_wiped(&home.join(PLAIN_WIPED), &cloud, 0);
    }
}

fn mark_wiped(at: &Path, cloud: &str, left: usize) {
    let said = match left {
        0 => cloud.to_string(),
        left => format!("{cloud}\n{left}"),
    };
    let _ = std::fs::write(at, said);
}

fn unmark_wiped(home: &Path) {
    let _ = std::fs::remove_file(home.join(PLAIN_WIPED));
}

// Asking the provider whether old files are left would list the whole cloud, so this computer remembers it wiped them.
pub(crate) fn plain_left(home: &Path, cloud: &str) -> bool {
    plain_kept(home, cloud) != Some(0)
}

/// How much stayed when this computer wiped it, or none where it did not or another one has to sync first.
pub(crate) fn plain_kept(home: &Path, cloud: &str) -> Option<usize> {
    let said = std::fs::read_to_string(home.join(PLAIN_WIPED)).ok()?;
    let mut lines = said.lines();
    lines.next().filter(|said| said.trim() == cloud)?;
    lines
        .next()
        .map_or(Some(0), |left| left.trim().parse().ok())
}

fn told(app: &AppHandle, turns: &Turns, said: Option<Told>) {
    if let Ok(mut last) = turns.last.lock() {
        last.clone_from(&said);
    }
    let _ = ToWindow::Sealing(said).everywhere(app);
}

// Until a round reads the word again, the last one heard here still says that some computer is turning the cloud.
fn brought_in(app: &AppHandle, home: &Path) {
    tisty_carrier::stirred_here(home);
    let _ = ToWindow::Told.everywhere(app);
}

fn standing_of(left: &Left) -> Told {
    Told {
        turn: said_of(left.turn),
        step: match (left.switched, left.closed) {
            (true, _) => "wiping",
            (false, true) => "closed",
            (false, false) => "copying",
        },
        done: 0,
        left: 0,
        refused: 0,
        damaged: 0,
        stopped: true,
        why: None,
        about: None,
        missing: Vec::new(),
        unread: None,
        waiting: None,
    }
}

// Said at once, so a card looked at before the first step never takes the turn for a stopped one.
pub(crate) fn set_going(turns: &Turns, home: &Path) {
    if let (Some(left), Ok(mut last)) = (Turning::left(home), turns.last.lock()) {
        *last = Some(going_from(&left));
    }
}

fn going_from(left: &Left) -> Told {
    Told {
        stopped: false,
        ..standing_of(left)
    }
}

fn retold(
    app: &AppHandle,
    turns: &Turns,
    turn: Turn,
    stopped: bool,
    why: Option<Refusal>,
    waiting: Option<&'static str>,
) {
    let said = said_again(turns, turn, stopped, why, waiting);
    told(app, turns, Some(said));
}

fn said_again(
    turns: &Turns,
    turn: Turn,
    stopped: bool,
    why: Option<Refusal>,
    waiting: Option<&'static str>,
) -> Told {
    let mut said = told_last(turns, turn).unwrap_or(Told {
        turn: said_of(turn),
        step: "copying",
        done: 0,
        left: 0,
        refused: 0,
        damaged: 0,
        stopped,
        why: None,
        about: None,
        missing: Vec::new(),
        unread: None,
        waiting: None,
    });
    said.stopped = stopped;
    (said.why, said.about) = why.map_or((None, None), |why| (Some(why.code.to_string()), why.name));
    said.waiting = waiting;
    (said.missing, said.unread) = (Vec::new(), None);
    said
}

pub fn stopped_here(app: &AppHandle, home: &Path) -> Option<bool> {
    let left = Turning::left(home)?;
    Some(told_last(&app.state::<Turns>(), left.turn).is_none_or(|said| said.stopped))
}

fn waiting_on(hitch: &Hitch) -> &'static str {
    match hitch {
        Hitch::Unreachable(Some(cause), _) => cause.code(),
        Hitch::Unreachable(None, _) => "offline",
        Hitch::Busy { .. } => "busy",
        Hitch::Spent => "budget",
        Hitch::Paused => "paused",
        _ => "cloud",
    }
}

fn told_of(turning: &Turning, stepped: &Stepped) -> Told {
    let (step, done, left) = match stepped {
        Stepped::Claimed => ("claimed", 0, 0),
        Stepped::Copying { done, left } => ("copying", *done, *left),
        Stepped::Closed | Stepped::Settled => ("closed", 0, 0),
        Stepped::Settling { left } => ("settling", 0, *left),
        Stepped::Switched => ("wiping", 0, 0),
        Stepped::Wiping { gone, left } => ("wiping", *gone, *left),
        Stepped::Done | Stepped::GaveUp => ("done", 0, 0),
    };
    Told {
        turn: said_of(turning.turn()),
        step,
        done,
        left,
        refused: turning.refused().len(),
        damaged: turning.damaged(),
        stopped: false,
        why: None,
        about: None,
        missing: Vec::new(),
        unread: None,
        waiting: None,
    }
}

pub fn drive(app: AppHandle) {
    let ours = app.state::<Turns>().driven.fetch_add(1, Ordering::AcqRel) + 1;
    std::thread::spawn(move || driven(&app, ours));
}

fn still(turns: &Turns, ours: u64) -> bool {
    turns.driven.load(Ordering::Acquire) == ours
}

fn rested(turns: &Turns, ours: u64, wait: Duration) -> bool {
    let mut left = wait;
    while !left.is_zero() {
        if !still(turns, ours) {
            return false;
        }
        let nap = left.min(LOOKING_EVERY);
        std::thread::sleep(nap);
        left -= nap;
    }
    still(turns, ours)
}

fn driven(app: &AppHandle, ours: u64) {
    let session = app.state::<Mutex<Session>>();
    let turns = app.state::<Turns>();
    let Some((at, home)) = turned_at(&held(&session)) else {
        return;
    };
    let Some(left) = Turning::left(&home) else {
        return;
    };
    match told_last(&turns, left.turn) {
        None => told(app, &turns, Some(going_from(&left))),
        Some(_) => retold(app, &turns, left.turn, false, None, None),
    }
    let halted = |why: Refusal| retold(app, &turns, left.turn, true, Some(why), None);
    let stopped = |trouble| match trouble {
        tisty_carrier::Trouble::DamagedPapers { files, unread } => {
            let (missing, unread) = {
                let session = held(&session);
                let names = |who: Vec<String>| crate::damaged::named(&session.state, who);
                let missing = crate::damaged::stopping(&session, &files);
                (missing, unread.map(names))
            };
            let names: Vec<&str> = missing.iter().map(|one| one.name.as_str()).collect();
            let why = Refusal::about("cloudDamagedPapers", names.join(", "));
            let said = said_again(&turns, left.turn, true, Some(why), None);
            let said = Told {
                missing,
                unread,
                ..said
            };
            told(app, &turns, Some(said));
        }
        trouble => halted(crate::said(trouble)),
    };
    let plain = match reached(&home, &at) {
        Ok(plain) => plain,
        Err(refusal) => return halted(refusal),
    };
    let (mut turning, key) = match resumed(&session, plain.clone(), &home, &left) {
        Ok(both) => both,
        Err(refusal) => return halted(refusal),
    };
    turning = turning.knowing(crate::damaged::lasts(app));
    // Cut between the switch and the log: said now, as nothing else would say it.
    if left.switched {
        now_reads(&session, &turning, &at, &key);
    }
    let mut broken = 0;
    while still(&turns, ours) {
        let stepped = turning.step();
        if stepped.is_ok() {
            broken = 0;
        }
        match stepped {
            Ok(Stepped::Done) => {
                told(app, &turns, Some(told_of(&turning, &Stepped::Done)));
                ended(
                    &session,
                    &app.state::<crate::handed::Knocking>(),
                    &turning,
                    plain,
                    &home,
                    key,
                    at,
                );
                if turning.turn() == Turn::Rekey {
                    let now = SealedAs::of(left.cloud.as_str(), left.turned);
                    crate::rekeying::heard_left(&turns, now, turning.unswept());
                }
                brought_in(app, &home);
                return;
            }
            Ok(Stepped::GaveUp) => {
                told(app, &turns, None);
                brought_in(app, &home);
                return;
            }
            Ok(stepped @ Stepped::Settling { left: 0 }) => {
                told(app, &turns, Some(told_of(&turning, &stepped)));
                if !rested(&turns, ours, SETTLING_FOR) {
                    return;
                }
            }
            Ok(stepped) => {
                if stepped == Stepped::Switched {
                    now_reads(&session, &turning, &at, &key);
                }
                told(app, &turns, Some(told_of(&turning, &stepped)));
            }
            Err(Hitch::Broke(why)) if broken < BROKE_TRIES => {
                broken += 1;
                witness::note(
                    channel::CLOUD,
                    "a step of the turn failed and is tried again",
                    &[("why", Fact::Why(why))],
                );
                retold(app, &turns, left.turn, false, None, Some("local"));
                if !rested(&turns, ours, BROKE_AGAIN * broken) {
                    return;
                }
            }
            Err(hitch) => {
                let on_what = waiting_on(&hitch);
                match tisty_carrier::pause_for(hitch, &at.provider) {
                    Ok(wait) => {
                        retold(app, &turns, left.turn, false, None, Some(on_what));
                        if !rested(&turns, ours, wait) {
                            return;
                        }
                    }
                    Err(trouble) => return stopped(trouble),
                }
            }
        }
    }
}

// The carrier is built from the turn itself, since the mirror only learns the new word at its next pull.
fn now_reads(session: &Mutex<Session>, turning: &Turning, at: &CloudAt, key: &CloudKey) {
    let (cloud, named) = turning.said();
    // A claim whose key could not be named then is named now, since the place is sealed whatever happens next.
    if let Err(why) = keyed(session, cloud, named) {
        witness::warn(
            channel::CLOUD,
            "the cloud was sealed and the log could not name its key",
            &[("why", Fact::Why(why.code.to_string()))],
        );
    }
    let session = held(session);
    crate::keying::noted(&session.paths, cloud, named, crate::keying::now());
    session.reach.tried_for(None);
    session.reach.seal_with(Some(crate::reaching::Keyed {
        locked: crate::reaching::Locked {
            at: at.clone(),
            cloud: cloud.to_string(),
            named: named.to_string(),
        },
        key: key.clone(),
    }));
}

fn ended(
    session: &Mutex<Session>,
    knocking: &crate::handed::Knocking,
    turning: &Turning,
    plain: Arc<dyn Remote>,
    home: &Path,
    key: CloudKey,
    at: CloudAt,
) {
    if turning.turn() != Turn::Off {
        return now_reads(session, turning, &at, &key);
    }
    let (cloud, named) = {
        let (cloud, named) = turning.said();
        (cloud.to_string(), named.to_string())
    };
    if let Err(why) = said_sealed(session, cloud.clone(), None) {
        witness::warn(
            channel::CLOUD,
            "the cloud went back to plain and the log could not say so",
            &[("why", Fact::Why(why.code.to_string()))],
        );
    }
    crate::unsealing::say(session, &*plain, home, &cloud, &named);
    {
        let session = held(session);
        crate::keying::let_be_plain(&session.paths, &cloud);
        session.reach.tried_for(None);
        session.reach.seal_with(None);
    }
    crate::handed::let_go(session, knocking);
    // The sealed copy holds nothing a plain cloud reads, so it goes at once rather than doubling the room.
    if let Err(why) = tisty_carrier::wipe_behind(plain, home, key, &cloud) {
        witness::warn(
            channel::CLOUD,
            "the sealed copy a plain cloud left behind could not be wiped yet",
            &[("why", Fact::Why(why.code().to_string()))],
        );
    }
}

#[cfg(test)]
#[path = "sealing_test.rs"]
mod tests;
