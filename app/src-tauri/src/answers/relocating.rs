use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use tauri::Manager;
use tisty_core::config::{CloudAt, Leaving, Sync};
use tisty_core::witness::channel;
use tisty_share_proto::notice::Unsealed;

use super::choosing::{folder_way, restored_store, went_back_on};
use super::storing::{
    After, Joins, Telling, catching_up, changed_with, cloud_joined, forget_word_in, joined_on,
};
use crate::keying::Opening;
use crate::reaching::GOOGLE;
use crate::to_window::ToWindow;
use crate::{Answer, Erasing, OneAtATime, Refusal, Session, elsewhere, held, said};
use tisty_core::api::documents::attach;
use tisty_core::api::syncing::moved;

const PENDING: &str = "moving.json";
const WORD_FOUND: &str = "word-found";
const WAITED: std::time::Duration = std::time::Duration::from_secs(30);

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Toward {
    Alone,
    Folder {
        at: String,
    },
    Cloud {
        account: String,
        email: String,
        // A move written down by 1.30 named no provider, and Google was the only one then.
        #[serde(default = "google")]
        provider: String,
    },
}

impl Toward {
    fn kind(&self) -> &'static str {
        match self {
            Toward::Alone => "alone",
            Toward::Folder { .. } => "folder",
            Toward::Cloud { .. } => "cloud",
        }
    }
}

fn google() -> String {
    GOOGLE.to_string()
}

impl Toward {
    fn cloud(&self) -> Option<CloudAt> {
        match self {
            Toward::Cloud {
                account,
                email,
                provider,
            } => Some(CloudAt {
                provider: provider.clone(),
                account: account.clone(),
                email: email.clone(),
            }),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize)]
pub struct Weight {
    files: usize,
    bytes: u64,
}

impl From<tisty_carrier::Owed> for Weight {
    fn from(owed: tisty_carrier::Owed) -> Self {
        Self {
            files: owed.files,
            bytes: owed.bytes,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    down: Weight,
    up: Weight,
    from_cloud: bool,
    to_cloud: bool,
    /// Machines still writing in the place left: only those that confirmed this one follow its word.
    others: usize,
    /// What the cloud can still take, where it says, and how much of the upload would not fit.
    free: Option<u64>,
    short: u64,
    /// What becomes of copies that are encrypted now: they stay so in another cloud, and not in a folder or a cloud decrypted since.
    #[serde(skip_serializing_if = "Option::is_none")]
    sealing: Option<&'static str>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum Moving {
    #[serde(rename_all = "camelCase")]
    Done {
        left_cloud: Option<CloudAt>,
        told: bool,
    },
    #[serde(rename_all = "camelCase")]
    Waiting {
        stage: &'static str,
        left: Weight,
        reason: Option<&'static str>,
        /// Seconds the provider asked to wait, so a short pause goes on by itself.
        wait: Option<u64>,
        #[serde(skip_serializing_if = "Option::is_none")]
        cause: Option<&'static str>,
    },
}

fn way_of(data: &std::path::Path, toward: &Toward) -> Answer<Sync> {
    match toward {
        Toward::Alone => Ok(Sync::alone()),
        Toward::Folder { at } => folder_way(data, at.trim()),
        Toward::Cloud {
            account,
            email,
            provider,
        } => Ok(Sync::cloud(CloudAt {
            provider: provider.clone(),
            account: account.clone(),
            email: email.clone(),
        })),
    }
}

/// The carrier a way would use, only to ask whether a store stands there.
pub(crate) fn carrier_toward(session: &Session, toward: &Toward) -> Answer<tisty_carrier::Shared> {
    let way = way_of(session.paths.data(), toward)?;
    match tisty_carrier::cloud_of(Some(&way)) {
        Some(at) => session.reach.apart(at, &Opening::Withheld),
        None => tisty_carrier::chosen(Some(&way)).carrier,
    }
    .ok_or_else(|| Refusal::of("moveToUnreachable"))
}

struct Ends {
    from: Option<tisty_carrier::Shared>,
    to: Option<tisty_carrier::Shared>,
    way: Sync,
    left: Option<CloudAt>,
    opened: Opened,
    here: tisty_carrier::Here,
    alive: Vec<String>,
    joins: Joins,
    /// Whether a copy went up in the clear yet.
    sent: Arc<AtomicBool>,
}

/// Why a move did not set out: refused, or only put off by something that passes by itself.
#[derive(Debug)]
pub(crate) enum Halted {
    Refused(Refusal),
    PutOff(tisty_carrier::Deferred),
}

impl Halted {
    pub(crate) fn by(hitch: tisty_carrier::Hitch, provider: &str) -> Self {
        match tisty_carrier::put_off(hitch, provider) {
            Ok(deferred) => Self::PutOff(deferred),
            Err(trouble) => Self::Refused(said(trouble)),
        }
    }
}

impl From<Refusal> for Halted {
    fn from(refusal: Refusal) -> Self {
        Self::Refused(refusal)
    }
}

impl From<Halted> for Refusal {
    fn from(halted: Halted) -> Self {
        match halted {
            Halted::Refused(refusal) => refusal,
            Halted::PutOff(_) => Refusal::of("moveToUnreachable"),
        }
    }
}

/// How a new place is opened, and the notice that let it be so where its own machines decrypted it.
#[derive(Clone)]
struct Opened {
    how: Opening,
    unsealed: Option<Unsealed>,
}

impl Opened {
    fn by(how: Opening) -> Self {
        Self {
            how,
            unsealed: None,
        }
    }
}

async fn ends_of(app: &tauri::AppHandle, toward: &Toward) -> Result<Ends, Halted> {
    let (app, toward) = (app.clone(), toward.clone());
    elsewhere(move || ends(&app.state::<Mutex<Session>>(), &toward)).await?
}

fn ends(session: &Mutex<Session>, toward: &Toward) -> Result<Ends, Halted> {
    let data = held(session).paths.data().to_path_buf();
    let way = way_of(&data, toward)?;
    {
        let mut session = held(session);
        session.refresh_settings();
        elsewhere_than(session.config.sync.as_ref(), &way)?;
    }
    let opened = match tisty_carrier::cloud_of(Some(&way)) {
        Some(at) => opened_toward(session, at)?,
        None => Opened::by(Opening::Withheld),
    };
    let (end, restored) = {
        let mut session = held(session);
        (
            ends_now(&mut session, &way, opened.clone())?,
            restored_store(&session),
        )
    };
    let Some((restored, to)) = restored.zip(end.to.clone()) else {
        return Ok(coming_back(session, end));
    };
    if went_back_on(Some(&restored), || to.theirs()) {
        return Err(Refusal::about("restoredApart", towards(toward)).into());
    }
    // The answer may have taken as long as a whole history, so the rest is read as it stands now.
    let end = ends_now(&mut held(session), &way, opened)?;
    Ok(coming_back(
        session,
        Ends {
            to: Some(to),
            ..end
        },
    ))
}

fn coming_back(session: &Mutex<Session>, mut end: Ends) -> Ends {
    if let Some(at) = tisty_carrier::cloud_of(Some(&end.way)) {
        end.joins.rejoined = end.joins.rejoined || comes_back_to(session, at);
    }
    end
}

/// Emptying a cloud takes away here what tells that this machine was ever in it, so the word that the others moved would
/// stop whoever comes back.
pub(crate) fn comes_back_to(session: &Mutex<Session>, at: &CloudAt) -> bool {
    let home = held(session).reach.home_of(at);
    crate::reaching::looked_at(&home, at).is_ok_and(|there| emptied_there(&home, &*there))
}

// Which word it was is kept beside the mirror, as a move that goes on after a cut finds its own copies there.
fn emptied_there(home: &std::path::Path, there: &dyn tisty_carrier::Remote) -> bool {
    let mut word = Vec::new();
    if there.fetch(moved::NAMED, 0, &mut word).is_err() {
        return false;
    }
    let kept = home.join(WORD_FOUND);
    if tisty_carrier::only_word_in(there) {
        let _ = std::fs::create_dir_all(home).and_then(|()| {
            tisty_core::store::write_atomic(&kept, &word).map_err(std::io::Error::other)
        });
        return true;
    }
    std::fs::read(&kept).is_ok_and(|was| was == word)
}

fn elsewhere_than(now: Option<&Sync>, way: &Sync) -> Answer<()> {
    let same = now.map_or(*way == Sync::alone(), |now| {
        crate::leaving::same_place(now, way)
    });
    match same {
        true => Err(Refusal::of("moveSamePlace")),
        false => Ok(()),
    }
}

fn home_and_machines(
    session: &Mutex<Session>,
    at: &CloudAt,
) -> (std::path::PathBuf, std::collections::BTreeSet<String>) {
    let session = held(session);
    let machines = session.state.devices.iter().map(|one| one.0.clone());
    (session.reach.home_of(at), machines.collect())
}

/// The cloud in use began to turn. What this move had sent by then is in the clear at the new one, and the person is told.
fn while_turning(session: &Mutex<Session>, at: &CloudAt, halfway: bool) -> Refusal {
    let (home, machines) = home_and_machines(session, at);
    let nothing_there = || {
        crate::reaching::looked_at(&home, at)
            .ok()
            .and_then(|there| tisty_carrier::clear_copies_in(&*there, &machines).ok())
            == Some(false)
    };
    // A place that does not answer may well hold some, so that is what is said.
    match halfway && !nothing_there() {
        true if at.provider == GOOGLE => Refusal::of("moveStoppedSealingHidden"),
        true => Refusal::about("moveStoppedSealing", at.shown().to_string()),
        false => Refusal::of("moveWhileSealing"),
    }
}

/// A sealed store goes sealed wherever it goes, and is turned away before a byte is copied where it cannot.
fn opened_toward(session: &Mutex<Session>, at: &CloudAt) -> Result<Opened, Halted> {
    if let Some(clear) = crate::keying::in_the_clear(&held(session), at, None) {
        return Ok(Opened::by(Opening::InTheClear(clear)));
    }
    let (sealed, turning, halfway) = {
        let session = held(session);
        (
            crate::keying::sealed_now(&session),
            crate::keying::turning_now(&session).is_some(),
            pending_cloud(&session.paths).is_some_and(|toward| toward.same_account(at)),
        )
    };
    let Some(cloud) = sealed else {
        return Err(match turning {
            true => while_turning(session, at, halfway),
            false => Refusal::of("moveNeedsKey"),
        }
        .into());
    };
    let (home, machines) = home_and_machines(session, at);
    let there =
        crate::reaching::looked_at(&home, at).map_err(|_| Refusal::of("moveToUnreachable"))?;
    let halted = |hitch| Halted::by(hitch, &at.provider);
    if tisty_carrier::clear_copies_in(&*there, &machines).map_err(halted)? {
        // Another machine may have turned that very cloud back to plain while this one was away.
        let unsealed = tisty_carrier::knock::unsealed_of(&*there, &home).map_err(halted)?;
        return match crate::keying::in_the_clear(&held(session), at, unsealed.as_ref()) {
            Some(clear) => Ok(Opened {
                how: Opening::InTheClear(clear),
                unsealed,
            }),
            None if at.provider == GOOGLE => Err(Refusal::of("moveToClearHidden").into()),
            None => Err(Refusal::about("moveToClear", at.shown().to_string()).into()),
        };
    }
    // Another machine may have gone there first and changed its key since, or emptied it with that key done with.
    let heard = crate::keying::turn_known(&held(session), &cloud);
    let turned = tisty_carrier::turn_there(&*there, &home, &cloud, heard).map_err(halted)?;
    let sealed = tisty_carrier::SealedAs::of(cloud, turned);
    if crate::keying::outdated(session, &sealed) {
        return Err(emptied_first(at).into());
    }
    let keyed = crate::keying::key_for_a_new_place(session, at, &sealed)?
        .ok_or_else(|| Refusal::of("moveNeedsKey"))?;
    Ok(Opened::by(Opening::Keyed(keyed)))
}

/// Nothing more is ever sealed with a key from before, so a place still sealed with one is emptied before it is used again.
fn emptied_first(at: &CloudAt) -> Refusal {
    match at.provider == GOOGLE {
        true => Refusal::of("moveToKeyBeforeHidden"),
        false => Refusal::about("moveToKeyBefore", at.shown().to_string()),
    }
}

/// As a move refuses it, for a cloud left before and chosen again without one. A place that does not answer is left to
/// the round, which never seals with a key from before.
pub(crate) fn not_from_before(session: &Mutex<Session>, at: &CloudAt) -> Answer<()> {
    let in_use = tisty_carrier::cloud_of(held(session).config.sync.as_ref())
        .is_some_and(|now| now.same_account(at));
    if in_use {
        return Ok(());
    }
    let home = held(session).reach.home_of(at);
    let Some(heard) = tisty_carrier::sealed_in(&crate::sealing::word_here(&home)) else {
        return Ok(());
    };
    if !crate::keying::outdated(session, &heard) {
        return Ok(());
    }
    // One emptied since says no key, and is new again: it takes the key this machine knows.
    let known = crate::keying::turn_known(&held(session), &heard.cloud);
    let turned = crate::reaching::looked_at(&home, at)
        .ok()
        .and_then(|there| tisty_carrier::turn_there(&*there, &home, &heard.cloud, known).ok());
    match turned.is_some_and(|turned| turned < known) {
        true => Err(emptied_first(at)),
        false => Ok(()),
    }
}

fn ends_now(session: &mut Session, way: &Sync, opened: Opened) -> Answer<Ends> {
    session.refresh_settings();
    let now = session.config.sync.clone();
    elsewhere_than(now.as_ref(), way)?;
    if now.as_ref().map(Sync::leaving) == Some(Leaving::Later) {
        return Err(Refusal::of("syncLaterToLeave"));
    }
    if tisty_carrier::cloud_of(now.as_ref()).is_some() && !cloud_joined(session) {
        return Err(Refusal::of("moveFromUnused"));
    }
    if let Some(at) = tisty_carrier::cloud_of(now.as_ref()) {
        crate::rekeying::not_turning(&session.reach.home_of(at))?;
    }
    let from = session.carrier();
    if from.is_none() && tisty_carrier::cloud_of(now.as_ref()).is_some() {
        return Err(Refusal::of("moveFromUnreachable"));
    }
    let clear = matches!(opened.how, Opening::InTheClear(_)) && opened.unsealed.is_none();
    let sent = Arc::new(AtomicBool::new(false));
    let may = tisty_carrier::cloud_of(now.as_ref())
        .filter(|_| clear)
        .map(|from| still_plain(session, from, sent.clone()))
        .transpose()?;
    let to = match tisty_carrier::cloud_of(Some(way)) {
        Some(at) => session.reach.apart_while(at, &opened.how, may),
        None => tisty_carrier::chosen(Some(way)).carrier,
    };
    if *way != Sync::alone() && to.is_none() {
        return Err(Refusal::of("moveToUnreachable"));
    }
    let joins = Joins {
        rejoined: joined_on(session, Some(way)),
        left: true,
    };
    Ok(Ends {
        from,
        to,
        way: way.clone(),
        left: tisty_carrier::cloud_of(now.as_ref()).cloned(),
        opened,
        here: session.here(),
        alive: session.alive(),
        joins,
        sent,
    })
}

// The word of the cloud being left, asked again while a long move sends in the clear: another machine may begin to seal it.
const LOOKED_AT_EVERY: std::time::Duration =
    std::time::Duration::from_secs(if cfg!(test) { 0 } else { 30 });

fn still_plain(
    session: &Session,
    from: &CloudAt,
    sent: Arc<AtomicBool>,
) -> Answer<tisty_carrier::May> {
    let there = crate::reaching::looked_at(&session.reach.home_of(from), from)
        .map_err(|_| Refusal::of("moveFromUnreachable"))?;
    let looked = Mutex::new(None::<std::time::Instant>);
    Ok(Box::new(move || {
        let mut looked = looked
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if looked.is_some_and(|when| when.elapsed() < LOOKED_AT_EVERY) {
            return Ok(());
        }
        let mut word = Vec::new();
        match there.fetch(tisty_carrier::NAMED, 0, &mut word) {
            Ok(_) | Err(tisty_carrier::Hitch::Missing(_)) => {}
            Err(hitch) => return Err(hitch),
        }
        match tisty_carrier::sealing_in(&String::from_utf8_lossy(&word)) {
            tisty_carrier::Sealing::Plain | tisty_carrier::Sealing::Unsaid => {
                *looked = Some(std::time::Instant::now());
                sent.store(true, Ordering::Release);
                Ok(())
            }
            _ => Err(tisty_carrier::Hitch::Barred(
                tisty_carrier::Trouble::Sealing(there.root().to_string()),
            )),
        }
    }))
}

fn why_stopped(
    session: &Mutex<Session>,
    way: &Sync,
    trouble: tisty_carrier::Trouble,
    sent: bool,
) -> Refusal {
    match (trouble, tisty_carrier::cloud_of(Some(way))) {
        (tisty_carrier::Trouble::Sealing(_), Some(at)) => while_turning(session, at, sent),
        (other, _) => said(other),
    }
}

async fn accessible(toward: &Toward) -> Answer<()> {
    let Some(at) = toward.cloud() else {
        return Ok(());
    };
    tauri::async_runtime::spawn_blocking(move || super::clouding::has_access(&at))
        .await
        .map_err(|_| Refusal::of("internal"))?
}

fn towards(toward: &Toward) -> String {
    match toward {
        Toward::Alone => String::new(),
        Toward::Folder { at } => at.clone(),
        Toward::Cloud { email, .. } => email.clone(),
    }
}

fn sealing_after(session: &Session, ends: &Ends) -> Option<&'static str> {
    if tisty_carrier::cloud_of(Some(&ends.way)).is_some() {
        return match (&ends.opened.how, &ends.opened.unsealed) {
            (Opening::Keyed(_), _) => Some("kept"),
            (_, Some(_)) => Some("opened"),
            (_, None) => None,
        };
    }
    let folder = ends.way != Sync::alone();
    (folder && crate::keying::sealed_now(session).is_some()).then_some("lost")
}

#[tauri::command(async)]
pub async fn move_plan(app: tauri::AppHandle, toward: Toward) -> Answer<Plan> {
    accessible(&toward).await?;
    let ends = ends_of(&app, &toward).await?;
    let sealing = sealing_after(&held(&app.state::<Mutex<Session>>()), &ends);
    tauri::async_runtime::spawn_blocking(move || {
        let down = ends
            .from
            .as_deref()
            .map(|from| tisty_carrier::homing(from, &ends.here))
            .unwrap_or_default();
        let up = ends
            .to
            .as_deref()
            .map(|to| tisty_carrier::filling(to, &ends.here))
            .unwrap_or_default();
        let also = match (&ends.from, &ends.to) {
            (Some(from), Some(to)) if to.frees_space() => {
                tisty_carrier::homing_up_to(&**from, &ends.here, attach::HELD_UP_TO)
            }
            (_, Some(_)) => down,
            _ => tisty_carrier::Owed::default(),
        };
        let up = Weight {
            files: up.files + also.files,
            bytes: up.bytes + also.bytes,
        };
        let free = ends
            .to
            .as_deref()
            .filter(|to| to.frees_space() && up.files > 0)
            .and_then(|to| to.room());
        Plan {
            down: down.into(),
            up,
            free,
            short: free.map_or(0, |free| up.bytes.saturating_sub(free)),
            sealing,
            from_cloud: ends.from.as_ref().is_some_and(|from| from.frees_space()),
            to_cloud: ends.to.as_ref().is_some_and(|to| to.frees_space()),
            others: ends
                .from
                .as_deref()
                .map_or(0, |from| from.others(&ends.here).len()),
        }
    })
    .await
    .map_err(|_| Refusal::of("internal"))
}

#[tauri::command(async)]
pub async fn move_to(
    app: tauri::AppHandle,
    session: tauri::State<'_, Mutex<Session>>,
    alone: tauri::State<'_, OneAtATime>,
    erasing: tauri::State<'_, Erasing>,
    toward: Toward,
) -> Answer<Moving> {
    let kind = toward.kind();
    let answer = moving(app, &session, &alone, &erasing, toward).await;
    noted(&answer, kind);
    answer
}

// Every try of a move leaves a line, so a report says why one waits without anyone reading the code.
fn noted(answer: &Answer<Moving>, toward: &'static str) {
    use tisty_core::witness::{self, Fact};
    match answer {
        Ok(Moving::Done { told, .. }) => witness::note(
            channel::SYNC,
            "a move ended",
            &[
                ("toward", Fact::Word(toward)),
                ("told", Fact::Word(if *told { "yes" } else { "no" })),
            ],
        ),
        Ok(Moving::Waiting {
            stage,
            left,
            reason,
            cause,
            ..
        }) => witness::standing(
            channel::SYNC,
            "a move waits",
            &[
                ("toward", Fact::Word(toward)),
                ("stage", Fact::Word(stage)),
                ("reason", Fact::Word(reason.unwrap_or("none"))),
                ("cause", Fact::Word(cause.unwrap_or("none"))),
                ("files", Fact::Count(left.files)),
                ("bytes", Fact::Bytes(left.bytes)),
            ],
        ),
        Err(refusal) => witness::warn(
            channel::SYNC,
            "a move stopped",
            &[
                ("toward", Fact::Word(toward)),
                ("code", Fact::Code(refusal.code)),
            ],
        ),
    }
}

async fn moving(
    app: tauri::AppHandle,
    session: &tauri::State<'_, Mutex<Session>>,
    alone: &tauri::State<'_, OneAtATime>,
    erasing: &tauri::State<'_, Erasing>,
    toward: Toward,
) -> Answer<Moving> {
    let _done = alone.inner().waited(WAITED).await?;
    // Asked holding the round: a cloud being emptied is let go of when that ends, so no move may lean on one.
    if let Toward::Cloud { account, .. } = &toward
        && erasing.of(account)
    {
        return Err(Refusal::of("wipeGoing"));
    }
    accessible(&toward).await?;
    let paths = held(session).paths.clone();
    let mut end = match ends_of(&app, &toward).await {
        Ok(end) => end,
        Err(halted) => return put_off(&paths, &toward, halted),
    };
    if let Err(halted) = may_leave(&app, &end).await {
        return put_off(&paths, &toward, halted);
    }
    pending_kept(&paths, Some(&toward));

    let mut shifted = match (end.from.clone(), end.to.clone()) {
        (Some(from), Some(_)) => match shifting(&app, &end, Some(from), None).await? {
            Ok(tisty_carrier::Shift::Ready) => {
                end = match known_again(&app, session, &toward).await {
                    Ok(end) => end,
                    Err(halted) => {
                        pending_kept(&paths, None);
                        return put_off(&paths, &toward, halted);
                    }
                };
                // What came home may say its key changed since, and the copy with the one before goes before it is left.
                if let Err(halted) = may_leave(&app, &end).await {
                    pending_kept(&paths, None);
                    return put_off(&paths, &toward, halted);
                }
                shifting(&app, &end, None, end.to.clone()).await?
            }
            short => short,
        },
        (from, to) => {
            let shifted = shifting(&app, &end, from, to).await?;
            if matches!(shifted, Ok(tisty_carrier::Shift::Ready))
                && let Err(halted) = may_leave(&app, &end).await
            {
                pending_kept(&paths, None);
                return put_off(&paths, &toward, halted);
            }
            shifted
        }
    };
    // Only a machine syncing nowhere yet is new enough to take the place's history without asking.
    let apart = match (&end.from, &shifted) {
        (None, Err(trouble)) => Some(said(trouble.clone())),
        _ => None,
    };
    if let Some(refusal) = apart
        && let Some(theirs) =
            super::joining::will_adopt(session, end.to.clone(), refusal.code, refusal.name).await
        && super::joining::adopted_quietly(session, theirs).await
    {
        end = match ends_of(&app, &toward).await {
            Ok(end) => end,
            Err(halted) => return put_off(&paths, &toward, halted),
        };
        shifted = shifting(&app, &end, end.from.clone(), end.to.clone()).await?;
    }
    let Ends {
        from,
        to,
        way,
        left,
        opened,
        joins,
        sent,
        ..
    } = end;
    let sent = sent.load(Ordering::Acquire);
    let caught = catching_up(
        session,
        &paths,
        "the store would not project after a move brought things home",
        channel::SYNC,
    )
    .await;
    let shifted = match shifted {
        Ok(shifted) => shifted,
        Err(trouble) => {
            pending_kept(&paths, None);
            let session = app.clone();
            return Err(elsewhere(move || {
                why_stopped(&session.state::<Mutex<Session>>(), &way, trouble, sent)
            })
            .await?);
        }
    };
    caught?;
    match shifted {
        tisty_carrier::Shift::Homing { owed, deferred } => Ok(waiting("homing", owed, deferred)),
        tisty_carrier::Shift::Filling { owed, deferred } => Ok(waiting("filling", owed, deferred)),
        tisty_carrier::Shift::Fetching { owed } => Ok(Moving::Waiting {
            stage: "homing",
            left: owed.into(),
            reason: Some("fetching"),
            wait: None,
            cause: None,
        }),
        tisty_carrier::Shift::Unsettled => Ok(Moving::Waiting {
            stage: "homing",
            left: Weight::default(),
            reason: Some("unsettled"),
            wait: None,
            cause: None,
        }),
        tisty_carrier::Shift::Ready => {
            let after = moved_in(&mut held(session), &way, to, opened, joins)?;
            pending_kept(&paths, None);
            let (moved, there) = (app.clone(), way.clone());
            let told = elsewhere(move || {
                settled_in(&moved.state::<Mutex<Session>>(), &there, after, from)
            })
            .await?;
            let _ = ToWindow::Unstuck.everywhere(&app);
            let left_cloud = left.filter(|was| tisty_carrier::cloud_of(Some(&way)) != Some(was));
            Ok(Moving::Done { left_cloud, told })
        }
    }
}

async fn may_leave(app: &tauri::AppHandle, end: &Ends) -> Result<(), Halted> {
    let Some(at) = end.left.clone() else {
        return Ok(());
    };
    let app = app.clone();
    elsewhere(move || {
        let (session, turns) = (
            app.state::<Mutex<Session>>(),
            app.state::<crate::sealing::Turns>(),
        );
        crate::rekeying::ready_to_leave(&session, &turns, &at)
    })
    .await?
}

/// What came home may say that the cloud being left is now sealed, so how the new place is opened is asked again once that
/// is known here, and before a byte goes up.
async fn known_again(
    app: &tauri::AppHandle,
    session: &tauri::State<'_, Mutex<Session>>,
    toward: &Toward,
) -> Result<Ends, Halted> {
    let paths = held(session).paths.clone();
    catching_up(
        session,
        &paths,
        "the store would not project what a move brought home before it was sent on",
        channel::SYNC,
    )
    .await?;
    ends_of(app, toward).await
}

// A move already under way goes on by itself after a blip, and is still pending if the window closes meanwhile.
fn put_off(paths: &tisty_core::Paths, toward: &Toward, halted: Halted) -> Answer<Moving> {
    match halted {
        Halted::Refused(refusal) => Err(refusal),
        Halted::PutOff(deferred) => {
            pending_kept(paths, Some(toward));
            Ok(waiting(
                "homing",
                tisty_carrier::Owed::default(),
                Some(deferred),
            ))
        }
    }
}

// The new place is read with its key from this moment on, and a word left there is taken away through the way already open.
fn moved_in(
    session: &mut Session,
    way: &Sync,
    to: Option<tisty_carrier::Shared>,
    opened: Opened,
    joins: Joins,
) -> Answer<After> {
    // Heard before the old place is written down as left sealed, which is later than any notice the new one carries.
    let heard = session.reach.unsealed();
    if let Some(notice) = &opened.unsealed {
        crate::unsealing::heard(session, notice);
    }
    let changed = changed_with(session, way.clone(), moving_in, joins);
    if changed.is_err() {
        session.reach.unsealed_is(heard);
    }
    let mut after = changed?;
    if after.unword.is_some() {
        after.unword = to;
    }
    if tisty_carrier::cloud_of(Some(way)).is_some() {
        session.reach.tried_for(None);
        session.reach.seal_with(opened.how.keyed().cloned());
    }
    Ok(after)
}

async fn shifting(
    app: &tauri::AppHandle,
    end: &Ends,
    from: Option<tisty_carrier::Shared>,
    to: Option<tisty_carrier::Shared>,
) -> Answer<Result<tisty_carrier::Shift, tisty_carrier::Trouble>> {
    let mut telling = Telling::new(app.clone(), false);
    let (here, alive) = (end.here.clone(), end.alive.clone());
    tauri::async_runtime::spawn_blocking(move || {
        let mut saying = |far| telling.hear(far);
        let done = tisty_carrier::shift(from.as_deref(), to.as_deref(), &here, &alive, &mut saying);
        telling.flush();
        done
    })
    .await
    .map_err(|_| Refusal::of("internal"))
}

// What the new place holds is told apart once the old one was told, as neither needs the other.
fn settled_in(
    session: &Mutex<Session>,
    way: &Sync,
    after: After,
    from: Option<tisty_carrier::Shared>,
) -> bool {
    let paths = held(session).paths.clone();
    let told = delivered(&paths, after, from);
    if let Some(at) = tisty_carrier::cloud_of(Some(way)) {
        crate::sealing::arrived_sealed(session, at, None);
    }
    told
}

fn delivered(paths: &tisty_core::Paths, after: After, from: Option<tisty_carrier::Shared>) -> bool {
    let told = match after.word {
        Some((left, said, _)) => crate::leaving::left_said(paths, &left, &said, from),
        None => !after.owes_word,
    };
    if let Some(now) = after.unword {
        forget_word_in(&now);
    }
    told
}

fn waiting(
    stage: &'static str,
    owed: tisty_carrier::Owed,
    deferred: Option<tisty_carrier::Deferred>,
) -> Moving {
    Moving::Waiting {
        stage,
        left: owed.into(),
        wait: deferred
            .as_ref()
            .and_then(|one| one.retry_after)
            .map(|wait| wait.as_secs()),
        cause: deferred
            .as_ref()
            .and_then(|one| one.cause)
            .map(tisty_carrier::Cause::code),
        reason: deferred.map(|one| match one.reason {
            tisty_carrier::Reason::Budget => "budget",
            tisty_carrier::Reason::Limit => "limit",
            tisty_carrier::Reason::Offline => "offline",
            tisty_carrier::Reason::Busy => "busy",
            tisty_carrier::Reason::Paused => "paused",
            tisty_carrier::Reason::Changed => "changed",
            tisty_carrier::Reason::Troubled => "troubled",
            tisty_carrier::Reason::Unsent => "unsent",
        }),
    }
}

pub(crate) fn moving_in(chosen: Sync) -> impl FnOnce(&mut tisty_core::Config) -> Option<Refusal> {
    move |config| match config.sync.as_ref().map(Sync::leaving) {
        Some(Leaving::Later) => Some(Refusal::of("syncLaterToLeave")),
        _ => {
            config.sync = Some(chosen);
            None
        }
    }
}

pub(crate) fn pending_cloud(paths: &tisty_core::Paths) -> Option<CloudAt> {
    let toward: Toward =
        serde_json::from_slice(&std::fs::read(paths.private().join(PENDING)).ok()?).ok()?;
    toward.cloud()
}

pub(crate) fn pending_kept(paths: &tisty_core::Paths, toward: Option<&Toward>) {
    let at = paths.private().join(PENDING);
    let written = match toward {
        Some(toward) => serde_json::to_vec(toward)
            .map_err(std::io::Error::other)
            .and_then(|bytes| {
                std::fs::create_dir_all(paths.private())?;
                tisty_core::store::write_atomic(&at, &bytes).map_err(std::io::Error::other)
            }),
        None => match std::fs::remove_file(&at) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        },
    };
    if let Err(why) = written {
        tisty_core::witness::warn(
            channel::SYNC,
            "where a move was going could not be written down",
            &[("why", tisty_core::witness::Fact::Why(why.to_string()))],
        );
    }
}

#[tauri::command]
pub fn move_pending(session: tauri::State<'_, Mutex<Session>>) -> Option<Toward> {
    let at = held(&session).paths.private().join(PENDING);
    std::fs::read(at)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
}

#[tauri::command]
pub fn move_dropped(session: tauri::State<'_, Mutex<Session>>) {
    let session = held(&session);
    let dropped = pending_cloud(&session.paths).filter(|at| {
        tisty_carrier::cloud_of(session.config.sync.as_ref())
            .is_none_or(|now| now.provider != at.provider || now.account != at.account)
            && !crate::leaving::owed_to(&session.paths, &at.account)
    });
    pending_kept(&session.paths, None);
    if let Some(at) = dropped {
        super::clouding::let_go_of(&at);
    }
}

#[derive(Clone, serde::Serialize)]
pub(crate) struct Wiping {
    gone: usize,
    of: usize,
}

#[tauri::command(async)]
pub async fn cloud_wipe(
    app: tauri::AppHandle,
    session: tauri::State<'_, Mutex<Session>>,
    alone: tauri::State<'_, OneAtATime>,
    erasing: tauri::State<'_, Erasing>,
    account: String,
    email: String,
    provider: Option<String>,
) -> Answer<tisty_carrier::Wiped> {
    let _erasing = erasing
        .claim(&account)
        .ok_or_else(|| Refusal::of("wipeGoing"))?;
    let done = alone.inner().waited(WAITED).await?;
    let at = CloudAt {
        provider: provider.unwrap_or_else(google),
        account,
        email,
    };
    if tisty_carrier::cloud_of(held(&session).config.sync.as_ref())
        .is_some_and(|now| now.provider == at.provider && now.account == at.account)
    {
        return Err(Refusal::of("wipeChosen"));
    }
    let (asking, left) = (app.clone(), at.clone());
    let opening =
        elsewhere(move || crate::keying::opening_left(&asking.state::<Mutex<Session>>(), &left))
            .await??;
    let (carrier, paths, here, alive) = {
        let session = held(&session);
        (
            session.reach.apart(&at, &opening),
            session.paths.clone(),
            session.here(),
            session.alive(),
        )
    };
    let carrier = carrier.ok_or_else(|| Refusal::about("cloudLost", at.shown().to_string()))?;
    if crate::leaving::owed_to(&paths, &at.account) {
        return Err(Refusal::of("wipeUntold"));
    }
    let checking = carrier.clone();
    let home = tauri::async_runtime::spawn_blocking(move || {
        all_home(&*checking, &here, &alive).map(|()| tisty_carrier::vouched_for(&here))
    })
    .await
    .map_err(|_| Refusal::of("internal"))?;
    catching_up(
        &session,
        &paths,
        "the store would not project after a cloud left behind brought something home",
        channel::SYNC,
    )
    .await?;
    let known = home?;
    // Emptying touches only the cloud left behind, whose own lock keeps it apart, so rounds here go on meanwhile.
    drop(done);
    let wiped = tauri::async_runtime::spawn_blocking(move || {
        let mut told = None;
        emptied(&*carrier, &known, &mut |gone, of| {
            // Told by the hundredth, so thousands of copies do not mean thousands of redraws.
            let now = (gone * 100).checked_div(of);
            if now != told {
                told = now;
                let _ = ToWindow::Wiping(Wiping { gone, of }).everywhere(&app);
            }
        })
    })
    .await
    .map_err(|_| Refusal::of("internal"))??;
    super::clouding::let_go_of(&at);
    Ok(wiped)
}

/// Asked of the cloud itself, never of the mirror here: emptied only once all is home and the word is up there.
pub(crate) fn all_home(
    carrier: &dyn tisty_carrier::Carrier,
    here: &tisty_carrier::Here,
    alive: &[String],
) -> Answer<()> {
    tisty_core::witness::note(
        channel::SYNC,
        "a cloud left behind is checked before it is emptied",
        &[],
    );
    match tisty_carrier::all_home(carrier, here, alive).map_err(said)? {
        true => Ok(()),
        false => Err(damaged(&carrier.home_from_the_clear(here).map_err(said)?)),
    }
}

const DAMAGED_SHOWN: usize = 3;

fn damaged(names: &[String]) -> Refusal {
    if names.is_empty() {
        return Refusal::of("wipeNotHome");
    }
    let leaves: Vec<&str> = names
        .iter()
        .take(DAMAGED_SHOWN)
        .filter_map(|one| one.rsplit('/').next())
        .collect();
    Refusal::about("wipeDamaged", leaves.join(", "))
}

pub(crate) fn emptied(
    carrier: &dyn tisty_carrier::Carrier,
    known: &std::collections::BTreeSet<String>,
    along: &mut dyn FnMut(usize, usize),
) -> Answer<tisty_carrier::Wiped> {
    use tisty_core::witness::{self, Fact};
    let began = std::time::Instant::now();
    let wiped = carrier.wipe_along(known, along);
    let secs = Fact::Count(usize::try_from(began.elapsed().as_secs()).unwrap_or(usize::MAX));
    match &wiped {
        Ok(wiped) => witness::note(
            channel::SYNC,
            "a cloud left behind was emptied",
            &[
                ("gone", Fact::Count(wiped.gone)),
                ("left", Fact::Count(wiped.left)),
                ("secs", secs),
            ],
        ),
        Err(trouble) => witness::warn(
            channel::SYNC,
            "a cloud left behind was not emptied",
            &[("why", Fact::Why(format!("{trouble:?}"))), ("secs", secs)],
        ),
    }
    wiped.map_err(|trouble| match trouble {
        tisty_carrier::Trouble::NotThere(name) if name == moved::NAMED => Refusal::of("wipeUntold"),
        tisty_carrier::Trouble::NotNow(_) => Refusal::of("wipeStopped"),
        other => said(other),
    })
}

/// Only a cloud this build can never reach again is left without bringing everything home first.
fn lost_cloud(session: &Session) -> Answer<CloudAt> {
    let at = tisty_carrier::cloud_of(session.config.sync.as_ref())
        .cloned()
        .ok_or_else(|| Refusal::of("noRemote"))?;
    match super::clouding::lost_for_good_at(&session.reach.home_of(&at), &at) {
        true => Ok(at),
        false => Err(Refusal::of("cloudNotLost")),
    }
}

/// What would stay only in Drive, read off this disk, so the person knows before letting it go.
#[tauri::command(async)]
pub async fn cloud_stranded(session: tauri::State<'_, Mutex<Session>>) -> Answer<Weight> {
    let (home, here) = {
        let session = held(&session);
        let at = lost_cloud(&session)?;
        (session.reach.home_of(&at), session.here())
    };
    tauri::async_runtime::spawn_blocking(move || tisty_carrier::only_up_there(&home, &here).into())
        .await
        .map_err(|_| Refusal::of("internal"))
}

#[tauri::command(async)]
pub async fn cloud_abandon(
    app: tauri::AppHandle,
    session: tauri::State<'_, Mutex<Session>>,
    alone: tauri::State<'_, OneAtATime>,
) -> Answer<()> {
    let _done = alone.inner().waited(WAITED).await?;
    {
        let mut session = held(&session);
        session.refresh_settings();
        lost_cloud(&session)?;
        left_for_alone(&mut session)?;
    }
    let _ = ToWindow::Unstuck.everywhere(&app);
    Ok(())
}

// Nobody up there can be told and its access is let go of: the copy here keeps every task and document.
pub(crate) fn left_for_alone(session: &mut Session) -> Answer<()> {
    let joins = Joins {
        rejoined: false,
        left: false,
    };
    let _untold = changed_with(session, Sync::alone(), moving_in, joins)?;
    pending_kept(&session.paths, None);
    Ok(())
}

#[cfg(test)]
#[path = "relocating_test.rs"]
mod tests;
