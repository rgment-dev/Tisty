use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Mutex;

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde::Serialize;
use tisty_core::config::CloudAt;
use tisty_core::event::DeviceId;
use tisty_core::witness::{self, Fact, channel};
use tisty_core::{Op, Paths, api::syncing::person};
use tisty_share_proto::cloud::CloudKey;
use tisty_share_proto::identity::Person;
use tisty_share_proto::phrase::{self, Words};
use tisty_share_proto::seed::Seed;
use zeroize::Zeroizing;

use crate::reaching::{Keyed, Locked, Tried};
use crate::{Answer, Refusal, Session, blamed, elsewhere, held};

const SEED: &str = "seed";
const CHECKED: usize = 3;
const THIRD: usize = phrase::WORDS / CHECKED;

/// Named after the store and not its folder, so moving it keeps the seed and a sandbox never meets it.
fn scope(paths: &Paths) -> Result<String, String> {
    tisty_core::store::peek_identity(paths.store())
        .map(|store| format!("identity-{store}"))
        .ok_or_else(|| "this store has no name yet".to_string())
}

// Joining stores renames this one, so a seed kept under a store it took in is brought under its name now.
pub fn kept(
    paths: &Paths,
    forebears: &BTreeSet<String>,
    fits: &dyn Fn(&Seed) -> bool,
) -> Result<Option<Seed>, String> {
    let Ok(here) = scope(paths) else {
        return Ok(None);
    };
    let own = kept_at(&here)?;
    if own.as_ref().is_some_and(fits) {
        return Ok(own);
    }
    for was in forebears
        .iter()
        .map(|store| format!("identity-{store}"))
        .filter(|was| *was != here)
    {
        let found = kept_at(&was).unwrap_or_else(|why| {
            unread(why);
            None
        });
        if let Some(seed) = found.filter(|seed| fits(seed)) {
            if let Err(why) = keep_at(&here, &seed) {
                witness::warn(
                    channel::STORE,
                    "the identity's seed was found under a store this one took in, and could not be kept under its name",
                    &[("why", Fact::Why(why))],
                );
            }
            return Ok(Some(seed));
        }
    }
    Ok(own)
}

fn fitting(
    persons: tisty_core::api::syncing::person::Persons,
    here: DeviceId,
) -> impl Fn(&Seed) -> bool {
    move |seed| persons.names(&seed.root().person(), &here)
}

fn kept_at(scope: &str) -> Result<Option<Seed>, String> {
    let secrets = crate::reaching::seed_secrets(scope).map_err(|e| format!("{e:?}"))?;
    let Some(said) = secrets.read(SEED).map_err(|e| format!("{e:?}"))? else {
        return Ok(None);
    };
    let said = Zeroizing::new(said);
    let bytes = Zeroizing::new(URL_SAFE_NO_PAD.decode(said.as_bytes()).unwrap_or_default());
    let mut seed = Zeroizing::new([0u8; 32]);
    if bytes.len() != seed.len() {
        witness::warn(
            channel::STORE,
            "what was kept as the identity's seed is not one, so it counts as none",
            &[],
        );
        return Ok(None);
    }
    seed.copy_from_slice(&bytes);
    Ok(Some(Seed::from_bytes(&seed)))
}

fn keep(paths: &Paths, seed: &Seed) -> Answer<()> {
    let refused = |why: String| {
        witness::error(
            channel::STORE,
            "the identity's seed could not be kept on this computer",
            &[("why", Fact::Why(why))],
        );
        Refusal::of("identityNotKept")
    };
    let scope = scope(paths).map_err(refused)?;
    keep_at(&scope, seed).map_err(refused)
}

fn keep_at(scope: &str, seed: &Seed) -> Result<(), String> {
    let secrets = crate::reaching::seed_secrets(scope).map_err(|e| format!("{e:?}"))?;
    let said = Zeroizing::new(URL_SAFE_NO_PAD.encode(seed.to_bytes().as_ref()));
    secrets.write(SEED, &said).map_err(|e| format!("{e:?}"))
}

fn unread(why: String) -> Refusal {
    witness::warn(
        channel::STORE,
        "the identity's seed could not be read on this computer",
        &[("why", Fact::Why(why))],
    );
    Refusal::of("identityUnread")
}

fn ours(seed: &Seed, session: &Session) -> bool {
    let persons = &session.state.persons;
    persons.names(&seed.root().person(), &session.config.device_id)
}

fn keeps_ours(kept: Option<Person>, session: &Session) -> bool {
    kept.is_some_and(|person| {
        session
            .state
            .persons
            .names(&person, &session.config.device_id)
    })
}

type Asked = (
    Paths,
    BTreeSet<String>,
    tisty_core::api::syncing::person::Persons,
    DeviceId,
);

// The one rule for asking the keychain: only what the gate allows, read off the lock so it never holds up a round.
fn gated(session: &Mutex<Session>, gate: impl FnOnce(&Session) -> bool) -> Option<Asked> {
    let session = held(session);
    gate(&session).then(|| {
        (
            session.paths.clone(),
            session.state.forebears.clone(),
            session.state.persons.clone(),
            session.config.device_id.clone(),
        )
    })
}

async fn off_the_lock(
    session: &Mutex<Session>,
    gate: impl FnOnce(&Session) -> bool,
) -> Option<Seed> {
    let (paths, forebears, persons, here) = gated(session, gate)?;
    let fits = fitting(persons, here);
    match elsewhere(move || kept(&paths, &forebears, &fits)).await {
        Ok(Ok(seed)) => seed,
        Ok(Err(why)) => {
            unread(why);
            None
        }
        Err(_) => None,
    }
}

pub async fn for_a_round(session: &tauri::State<'_, Mutex<Session>>) -> Option<Seed> {
    off_the_lock(session, |session| {
        let state = &session.state;
        state.persons.names_a_person()
            && state.devices.contains(&session.config.device_id)
            && state.persons.awaits_the_seed(&state.devices)
    })
    .await
}

/// Read only when the sealed cloud this place names is not the one this machine already reads, so the keychain is seldom asked.
pub async fn seal_the_cloud(session: &Mutex<Session>) {
    let (at, home) = {
        let session = held(session);
        let Some(at) = tisty_carrier::cloud_of(session.config.sync.as_ref()).cloned() else {
            session.reach.tried_for(None);
            session.reach.seal_with(None);
            return;
        };
        let home = session.reach.home_of(&at);
        (at, home)
    };
    let sealing_here = tisty_carrier::Turning::left(&home).is_some_and(|left| left.on);
    // Only a copy still being sealed, here or up there, is read plain on the log's word; a place that says plain never is.
    let said = match tisty_carrier::sealing_of(&tisty_carrier::mirrored_at(&home)) {
        _ if sealing_here => None,
        tisty_carrier::Sealing::Sealed(said) => Some(Some(said)),
        tisty_carrier::Sealing::Copying(tisty_carrier::Turn::On) => None,
        _ => Some(None),
    };
    let heard = said.iter().flatten().map(|said| said.turned).next();
    let said = said.map(|said| said.map(|said| said.cloud));
    let (paths, forebears, persons, here, handed, locked, turned, plain_at) = {
        let session = held(session);
        let handed = session.config.key_handed.clone();
        let unsealed = crate::unsealing::believed_now(&session);
        let said = match said {
            Some(Some(cloud)) if unsealed.as_deref() == Some(cloud.as_str()) => Some(None),
            other => other,
        };
        let says_sealed = matches!(said, Some(Some(_)));
        let wanted = match said {
            // A machine that never read `cloud.sealed` tries its own phrase, and the mark says whether it is this cloud's.
            Some(Some(cloud)) => match crate::keying::said_of(&session, &cloud) {
                Some((named, _)) => Some((cloud, named)),
                None if handed.as_deref() == Some(cloud.as_str())
                    || session.state.persons.names_a_person() =>
                {
                    Some((cloud, String::new()))
                }
                None => None,
            },
            Some(None) => crate::keying::expected(&session).map(|one| (one.cloud, one.named)),
            None => None,
        }
        .map(|(cloud, named)| Locked {
            at: at.clone(),
            cloud,
            named,
        });
        // Nothing wanted is settled before anything is compared, so a try left from a sealed log never outlives it.
        let Some(locked) = wanted else {
            session.reach.tried_for(None);
            session.reach.seal_with(None);
            return;
        };
        // The word heard may be behind what this machine did itself, and it never goes back to an earlier key.
        let used = tisty_carrier::key_turn(&home, &locked.cloud);
        let turned = heard.max((used > 0).then_some(used));
        let looked = Tried {
            locked: locked.clone(),
            turned,
            forebears: session.state.forebears.len(),
            settled: true,
        };
        // A place that says nothing of a seal is never sealed with a key only guessed at.
        if locked.named.is_empty()
            && !says_sealed
            && handed.as_deref() != Some(&*locked.cloud)
            && !session.state.persons.names_a_person()
        {
            session.reach.tried_for(Some(looked));
            session.reach.seal_with(None);
            return;
        }
        let keyed_already = session
            .reach
            .keyed()
            .is_some_and(|now| still_reads(&now, &locked, turned));
        if keyed_already || session.reach.tried().as_ref() == Some(&looked) {
            return;
        }
        // A key the cloud went on from is let go of at once, whether or not the next one is at hand yet.
        let gone_on = session
            .reach
            .keyed()
            .is_some_and(|now| turned.is_some_and(|turned| now.key.turned() != turned));
        if gone_on {
            session.reach.tried_for(Some(Tried {
                settled: false,
                ..looked
            }));
            session.reach.seal_with(None);
        }
        (
            session.paths.clone(),
            session.state.forebears.clone(),
            session.state.persons.clone(),
            session.config.device_id.clone(),
            handed,
            locked,
            turned,
            (home, at),
        )
    };
    let (looking, wanted) = (locked.cloud.clone(), locked.named.clone());
    let asks_the_seed = persons.names_a_person() || !locked.named.is_empty();
    let opens = move |seed: &Seed| match wanted.is_empty() {
        true => persons.names(&seed.root().person(), &here),
        false => CloudKey::of_named(seed, &looking, &wanted).is_some(),
    };
    let known = forebears.len();
    // A phrase guessed rather than named comes only from this store, never one it took in.
    let forebears = match locked.named.is_empty() {
        true => BTreeSet::new(),
        false => forebears,
    };
    let fits = |key: &CloudKey| {
        turned.is_none_or(|turned| key.turned() == turned)
            && (locked.named.is_empty() || key.follows(&locked.cloud, &locked.named))
    };
    // A handed key opened this cloud's mark when it came, while a phrase is only a guess until the log names its key.
    let from_handed = match handed.as_deref() == Some(locked.cloud.as_str()) {
        true => handed_key(locked.cloud.clone()).await.filter(fits),
        false => None,
    };
    // Only where the log names a person or this cloud's key, so a machine only handed the key never reads a seed.
    let seed = match asks_the_seed && from_handed.is_none() {
        false => None,
        true => match elsewhere(move || kept(&paths, &forebears, &opens)).await {
            Ok(Ok(seed)) => seed,
            Ok(Err(why)) => {
                unread(why);
                None
            }
            Err(_) => None,
        },
    };
    let picked = match (&from_handed, &seed) {
        (Some(key), _) => Picked::Fits(key.clone()),
        (None, Some(seed)) => picked(seed, &locked, turned),
        (None, None) => Picked::Nothing,
    };
    let key = match picked {
        Picked::Fits(key) => Some(key),
        Picked::Nothing => None,
        Picked::Later(key) => match went_on(session, plain_at, &locked.cloud, &key).await {
            true => Some(key),
            false => {
                let session = held(session);
                session.reach.tried_for(Some(Tried {
                    locked,
                    turned,
                    forebears: known,
                    settled: false,
                }));
                session.reach.seal_with(None);
                return;
            }
        },
    };
    let session = held(session);
    match key {
        Some(key) => {
            let named = key.named_for(&locked.cloud);
            crate::keying::named_now(&session, &locked.cloud, &named);
            session.reach.tried_for(None);
            session.reach.seal_with(Some(Keyed {
                locked: Locked { named, ..locked },
                key,
            }));
        }
        None => {
            witness::note(
                channel::CLOUD,
                "the cloud is sealed with a phrase this machine does not hold, so it is read as it stands",
                &[],
            );
            session.reach.tried_for(Some(Tried {
                locked,
                turned,
                forebears: known,
                settled: true,
            }));
            session.reach.seal_with(None);
        }
    }
}

fn still_reads(now: &Keyed, wanted: &Locked, turned: Option<u32>) -> bool {
    now.locked.at.same_account(&wanted.at)
        && now.locked.cloud == wanted.cloud
        && turned.is_none_or(|turned| now.key.turned() == turned)
        && (wanted.named.is_empty() || now.key.follows(&wanted.cloud, &wanted.named))
}

enum Picked {
    Fits(CloudKey),
    /// Later than the one the log names: the place has to prove it went on to it.
    Later(CloudKey),
    Nothing,
}

fn picked(seed: &Seed, locked: &Locked, turned: Option<u32>) -> Picked {
    if locked.named.is_empty() {
        return Picked::Fits(CloudKey::of_turn(seed, turned.unwrap_or(0)));
    }
    let Some(logged) = CloudKey::of_named(seed, &locked.cloud, &locked.named) else {
        return Picked::Nothing;
    };
    match turned {
        Some(turned) if turned > logged.turned() => Picked::Later(CloudKey::of_turn(seed, turned)),
        Some(turned) if turned < logged.turned() => Picked::Nothing,
        _ => Picked::Fits(logged),
    }
}

// Only a mark this very phrase could make tells the place went on, and then the log says so for the other machines. False
// is asked again at the next round: a provider may still show the word from before.
async fn went_on(
    session: &Mutex<Session>,
    (home, at): (PathBuf, CloudAt),
    cloud: &str,
    key: &CloudKey,
) -> bool {
    let (asked, named) = (key.clone(), cloud.to_string());
    let stands = elsewhere(move || {
        let there = crate::reaching::looked_at(&home, &at)?;
        tisty_carrier::stands(&*there, &home, &asked, &named).map_err(|e| e.code().to_string())
    })
    .await;
    match stands {
        Ok(Ok(true)) => {
            if let Err(why) = crate::sealing::keyed(session, cloud, &key.named_for(cloud)) {
                witness::warn(
                    channel::CLOUD,
                    "the cloud went on to another key and the log could not name it",
                    &[("why", Fact::Why(why.code.to_string()))],
                );
            }
            true
        }
        Ok(Ok(false)) | Err(_) => false,
        Ok(Err(why)) => {
            witness::note(
                channel::CLOUD,
                "the cloud says it went on to another key and it could not be checked yet",
                &[("why", Fact::Why(why))],
            );
            false
        }
    }
}

async fn handed_key(cloud: String) -> Option<CloudKey> {
    match elsewhere(move || crate::handed::kept(&cloud)).await {
        Ok(Ok(key)) => key,
        Ok(Err(why)) => {
            crate::handed::unread(why);
            None
        }
        Err(_) => None,
    }
}

pub async fn for_removing(session: &tauri::State<'_, Mutex<Session>>) -> Option<Seed> {
    off_the_lock(session, |session| session.state.persons.names_a_person()).await
}

// Asked before sharing: until its first round a machine has no seat, and what it would sign answers to nobody.
pub async fn seated_to_sign(session: &tauri::State<'_, Mutex<Session>>) {
    if let Err(e) = held(session).take_a_seat() {
        witness::warn(
            channel::STORE,
            "this machine could not take its seat to sign",
            &[("why", Fact::Why(e.to_string()))],
        );
    }
    let seed = for_a_round(session).await;
    after_a_round(&mut held(session), seed.as_ref());
}

pub fn after_a_round(session: &mut Session, seed: Option<&Seed>) {
    vouched_round(session, seed);
}

fn vouched_round(session: &mut Session, seed: Option<&Seed>) {
    let device = session.config.device_id.clone();
    if !session.state.persons.names_a_person() || !session.state.devices.contains(&device) {
        return;
    }
    let mine = person::introduced(&session.paths, &device, &session.state.persons);
    if let Some(op) = mine
        && let Err(e) = session.commit(op)
    {
        said_nothing(&e);
        return;
    }
    let seed = seed.filter(|seed| ours(seed, session));
    let rooted = match seed {
        Some(seed) => person::rooted(&device, &session.state.persons, &seed.root().person()),
        None => person::adopted(
            &device,
            &session.state.persons,
            &person::machines(&session.state),
        ),
    };
    if let Some(op) = rooted
        && let Err(e) = session.commit(op)
    {
        said_nothing(&e);
        return;
    }
    let Some(seed) = seed else {
        return;
    };
    let machines = person::machines(&session.state);
    let now = jiff::Timestamp::now();
    let mut ops = person::certified(
        seed,
        &session.state.persons,
        &machines,
        &session.config.device_id,
        now,
    );
    ops.extend(person::left(
        seed,
        &session.state.persons,
        &session.state.devices,
        now,
    ));
    if !ops.is_empty()
        && let Err(e) = session.commit_all(ops)
    {
        said_nothing(&e);
    }
}

fn said_nothing(e: &tisty_core::Error) {
    witness::warn(
        channel::STORE,
        "this machine could not say its share key or vouch for the others",
        &[("why", Fact::Why(e.to_string()))],
    );
}

pub fn removing(session: &Session, device: DeviceId, seed: Option<&Seed>) -> Vec<Op> {
    let mut ops = match seed.filter(|seed| ours(seed, session)) {
        Some(seed) => person::revoked(
            seed,
            &session.state.persons,
            &device,
            jiff::Timestamp::now(),
        ),
        None => Vec::new(),
    };
    ops.push(Op::DeviceRemove { d: device });
    ops
}

#[derive(Serialize)]
pub struct Shown {
    pub held: bool,
    pub elsewhere: bool,
    pub fingerprint: Option<String>,
    pub suffix: Option<String>,
    pub confirmed: bool,
    pub alias: Option<String>,
    pub machines: Vec<Machine>,
}

#[derive(Serialize)]
pub struct Machine {
    pub id: String,
    pub name: String,
    pub here: bool,
    pub ours: bool,
}

fn words(session: &Session) -> Words {
    match crate::native::is_es(crate::native::lang(session.locale.as_deref())) {
        true => Words::Spanish,
        false => Words::English,
    }
}

fn current(session: &Session) -> Answer<Option<Seed>> {
    Ok(counted(
        kept(&session.paths, &session.state.forebears, &|seed| {
            fits(seed, session)
        })
        .map_err(unread)?,
        session,
    ))
}

/// While the log names nobody, a seed kept here is one that began and never reached it.
fn counted(seed: Option<Seed>, session: &Session) -> Option<Seed> {
    seed.filter(|seed| fits(seed, session))
}

pub(crate) fn fits(seed: &Seed, session: &Session) -> bool {
    !session.state.persons.names_a_person() || ours(seed, session)
}

pub(crate) fn seed_here(session: &Mutex<Session>) -> Answer<Option<Seed>> {
    let Some((paths, forebears, persons, here)) =
        gated(session, |session| session.state.persons.names_a_person())
    else {
        return Ok(None);
    };
    kept(&paths, &forebears, &fitting(persons, here)).map_err(unread)
}

fn seed_person(session: &Mutex<Session>) -> Answer<Option<Person>> {
    seed_person_by(session, || {
        Ok(seed_here(session)?.map(|seed| seed.root().person()))
    })
}

fn seed_person_by(
    session: &Mutex<Session>,
    read: impl FnOnce() -> Answer<Option<Person>>,
) -> Answer<Option<Person>> {
    let (known, forebears, began) = {
        let session = held(session);
        let forebears = session.state.forebears.len();
        let reach = &session.reach;
        (reach.seed_of(forebears), forebears, reach.seed_drops())
    };
    if let Some(known) = known {
        return Ok(known);
    }
    let person = read()?;
    let session = held(session);
    if session.state.persons.names_a_person() {
        session.reach.seed_is(person, forebears, began);
    }
    Ok(person)
}

pub(crate) fn cloud_key(
    session: &Mutex<Session>,
    sealed: &tisty_carrier::SealedAs,
) -> Answer<Option<CloudKey>> {
    if let Some(key) = handed_for(session, sealed) {
        return Ok(Some(key));
    }
    Ok(seed_here(session)?.map(|seed| CloudKey::of_turn(&seed, sealed.turned)))
}

/// As `cloud_key`, and only with the phrase that makes the key that cloud is known by: a later turn alone says nothing of
/// whose key it is.
pub(crate) fn cloud_key_after(
    session: &Mutex<Session>,
    sealed: &tisty_carrier::SealedAs,
    named: &str,
) -> Answer<Option<CloudKey>> {
    if let Some(key) = handed_for(session, sealed) {
        return Ok(Some(key));
    }
    let Some(seed) = seed_here(session)? else {
        return Ok(None);
    };
    if CloudKey::of_named(&seed, &sealed.cloud, named).is_none() {
        return Err(Refusal::of("cloudOtherPhrase"));
    }
    Ok(Some(CloudKey::of_turn(&seed, sealed.turned)))
}

// Kept only once it opened that very cloud.
fn handed_for(session: &Mutex<Session>, sealed: &tisty_carrier::SealedAs) -> Option<CloudKey> {
    if held(session).config.key_handed.as_deref() != Some(sealed.cloud.as_str()) {
        return None;
    }
    match crate::handed::kept(&sealed.cloud) {
        Ok(key) => key.filter(|key| key.turned() == sealed.turned),
        Err(why) => {
            crate::handed::unread(why);
            None
        }
    }
}

/// The key that goes by this name, whichever its turn.
pub(crate) fn key_named(
    session: &Mutex<Session>,
    cloud: &str,
    named: &str,
) -> Answer<Option<CloudKey>> {
    if held(session).config.key_handed.as_deref() == Some(cloud) {
        match crate::handed::kept(cloud) {
            Ok(Some(key)) if key.named_for(cloud) == named => return Ok(Some(key)),
            Ok(_) => {}
            Err(why) => crate::handed::unread(why),
        }
    }
    Ok(seed_here(session)?.and_then(|seed| CloudKey::of_named(&seed, cloud, named)))
}

pub(crate) fn confirmed_seed(session: &Mutex<Session>) -> Answer<Option<Seed>> {
    let began = held(session).reach.seed_drops();
    let Some(seed) = seed_here(session)? else {
        return Ok(None);
    };
    let person = seed.root().person();
    let session = held(session);
    session
        .reach
        .seed_is(Some(person), session.state.forebears.len(), began);
    let confirmed = session
        .state
        .persons
        .names(&person, &session.config.device_id)
        && Some(person.fingerprint()) == session.config.phrase_confirmed;
    Ok(confirmed.then_some(seed))
}

pub(crate) fn standing(session: &Mutex<Session>) -> Answer<(bool, bool)> {
    let kept = seed_person(session)?;
    let session = held(session);
    let held = keeps_ours(kept, &session);
    let confirmed =
        held && kept.map(|person| person.fingerprint()) == session.config.phrase_confirmed;
    Ok((held, confirmed))
}

#[tauri::command(async)]
pub fn identity_shown(session: tauri::State<'_, Mutex<Session>>) -> Answer<Shown> {
    let kept = seed_person(&session)?;
    let session = held(&session);
    let held = keeps_ours(kept, &session);
    let person = match kept.filter(|_| held) {
        Some(person) => Some(person),
        None => person::person_of(&session.state, &session.config.device_id),
    };
    let fingerprint = person.map(|one| one.fingerprint());
    let signed = &session.state.signed;
    Ok(Shown {
        held,
        elsewhere: session.state.persons.names_a_person() && !held,
        confirmed: held && fingerprint.is_some() && session.config.phrase_confirmed == fingerprint,
        fingerprint,
        suffix: person.map(|one| one.suffix()),
        alias: signed.alias.clone().or_else(|| signed.name.clone()),
        machines: person::machines(&session.state)
            .into_iter()
            .filter(|device| !session.state.dropped.contains(device))
            .map(|device| Machine {
                name: session
                    .state
                    .named
                    .get(&device)
                    .map(|one| one.name.clone())
                    .unwrap_or_else(|| tisty_core::config::nicknamed(&device.0)),
                here: device == session.config.device_id,
                ours: person.is_some() && session.state.persons.person(&device) == person,
                id: device.0,
            })
            .collect(),
    })
}

// Held whole under the session lock: two quick asks, or a round in between, must never make two roots.
#[tauri::command(async)]
pub fn identity_begin(session: tauri::State<'_, Mutex<Session>>) -> Answer<String> {
    let mut session = held(&session);
    if session.state.persons.names_a_person() {
        return Err(Refusal::of(match current(&session)? {
            Some(_) => "identityExists",
            None => "identityElsewhere",
        }));
    }
    let seed = match current(&session)? {
        Some(unfinished) => unfinished,
        None => {
            let fresh = Seed::minted().ok_or_else(|| Refusal::of("identityNotKept"))?;
            keep(&session.paths, &fresh)?;
            fresh
        }
    };
    let shown =
        phrase::phrase(&seed, words(&session)).ok_or_else(|| Refusal::of("identityNotKept"))?;
    session.reach.tried_for(None);
    session.reach.seed_dropped();
    begun(&mut session, &seed)?;
    Ok(shown.to_string())
}

#[tauri::command(async)]
pub fn identity_phrase(session: tauri::State<'_, Mutex<Session>>) -> Answer<String> {
    let seed = seed_here(&session)?;
    let session = held(&session);
    let seed = counted(seed, &session).ok_or_else(|| Refusal::of("identityNone"))?;
    phrase::phrase(&seed, words(&session))
        .map(|said| said.to_string())
        .ok_or_else(|| Refusal::of("identityNone"))
}

#[tauri::command(async)]
pub fn identity_confirm(
    session: tauri::State<'_, Mutex<Session>>,
    said: Vec<(usize, String)>,
) -> Answer<Vec<usize>> {
    let said: Vec<(usize, Zeroizing<String>)> = said
        .into_iter()
        .map(|(at, word)| (at, Zeroizing::new(word)))
        .collect();
    let seed = seed_here(&session)?;
    let mut session = held(&session);
    let seed = seed
        .filter(|seed| ours(seed, &session))
        .ok_or_else(|| Refusal::of("identityNone"))?;
    let spoken = [Words::Spanish, Words::English]
        .into_iter()
        .map(|words| phrase::phrase(&seed, words))
        .collect::<Option<Vec<_>>>()
        .ok_or_else(|| Refusal::of("identityNone"))?;
    // Either language opens the same seed, so a phrase written down in the other one still counts.
    let right = |at: usize, typed: &str| {
        at.checked_sub(1).is_some_and(|at| {
            spoken.iter().any(|one| {
                one.split(' ')
                    .nth(at)
                    .is_some_and(|word| phrase::same_word(typed, word))
            })
        })
    };
    let thirds: BTreeSet<usize> = said
        .iter()
        .filter_map(|(at, _)| at.checked_sub(1))
        .filter(|at| *at < phrase::WORDS)
        .map(|at| at / THIRD)
        .collect();
    if thirds.len() < CHECKED {
        return Ok(said.iter().map(|(at, _)| *at).collect());
    }
    let wrong: Vec<usize> = said
        .iter()
        .filter(|(at, typed)| !right(*at, typed))
        .map(|(at, _)| *at)
        .collect();
    if wrong.is_empty() {
        let fingerprint = seed.root().person().fingerprint();
        session.keep(|config| config.phrase_confirmed = Some(fingerprint))?;
    }
    Ok(wrong)
}

#[tauri::command(async)]
pub fn identity_recover(session: tauri::State<'_, Mutex<Session>>, said: String) -> Answer<()> {
    let said = Zeroizing::new(said);
    let seed = seed_said(&said)?;
    let mut session = held(&session);
    if session.state.persons.names_a_person() && !ours(&seed, &session) {
        return Err(Refusal::of("phraseOtherPerson"));
    }
    let here = kept(&session.paths, &session.state.forebears, &|_| false).map_err(unread)?;
    match here {
        Some(here) if *here.to_bytes() == *seed.to_bytes() => {}
        Some(here) if ours(&here, &session) => return Err(Refusal::of("identityExists")),
        _ => keep(&session.paths, &seed)?,
    }
    session.reach.tried_for(None);
    session.reach.seed_dropped();
    begun(&mut session, &seed)?;
    let fingerprint = seed.root().person().fingerprint();
    if let Err(why) = session.keep(|config| config.phrase_confirmed = Some(fingerprint)) {
        witness::warn(
            channel::CONFIG,
            "the phrase was typed whole and could not be kept as confirmed",
            &[("why", Fact::Why(format!("{why:?}")))],
        );
    }
    Ok(())
}

pub(crate) fn seed_said(said: &str) -> Answer<Seed> {
    phrase::seed_from(said).map_err(|unread| match unread {
        phrase::Unread::Count(count) => Refusal::about("phraseCount", count.to_string()),
        phrase::Unread::Word(at) => Refusal::about("phraseWord", at.to_string()),
        phrase::Unread::Checksum => Refusal::of("phraseChecksum"),
    })
}

/// Asks the keychain off the lock, once, and only for a machine the log names; a failed read leaves the log's word.
pub(crate) fn phrase_looked(session: &Mutex<Session>) -> &'static str {
    let named = {
        let session = held(session);
        person::person_of(&session.state, &session.config.device_id).is_some()
    };
    if named {
        let _ = seed_person(session);
    }
    phrase_standing(&held(session))
}

/// Read from the log, the config and what is already known of the seed, so it never asks the keychain itself.
pub(crate) fn phrase_standing(session: &Session) -> &'static str {
    if !session.state.persons.names_a_person() {
        return "none";
    }
    let Some(one) = person::person_of(&session.state, &session.config.device_id) else {
        return "elsewhere";
    };
    let known = session.reach.seed_of(session.state.forebears.len());
    if known.is_some_and(|kept| !keeps_ours(kept, session)) {
        return "elsewhere";
    }
    match session.config.phrase_confirmed == Some(one.fingerprint()) {
        true => "ok",
        false => "loose",
    }
}

pub(crate) fn begun(session: &mut Session, seed: &Seed) -> Answer<()> {
    // A machine seats itself at the end of a round, and one made before its first round would answer to nobody.
    session
        .take_a_seat()
        .map_err(|e| blamed(channel::STORE, "this machine could not take its seat", e))?;
    let ops = person::begun(
        &session.paths,
        &session.config.device_id,
        seed,
        &session.state.persons,
        jiff::Timestamp::now(),
    )
    .ok_or_else(|| Refusal::of("identityNotKept"))?;
    if ops.is_empty() {
        return Ok(());
    }
    session
        .commit_all(ops)
        .map_err(|e| blamed(channel::STORE, "the identity could not be written", e))
}

#[cfg(test)]
#[path = "identity_test.rs"]
mod tests;
