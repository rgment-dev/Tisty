//! Whether a cloud is opened with its key or in the clear. Every way into a cloud asks here, and only here is the leave
//! to write in the clear ever given.

use std::collections::BTreeMap;
use std::sync::Mutex;

use tisty_carrier::{SealedAs, Sealing, Turn, Turning};
use tisty_core::Paths;
use tisty_core::config::CloudAt;
use tisty_core::witness::channel;
use tisty_share_proto::cloud::{CloudKey, turn_named};
use tisty_share_proto::notice::Unsealed;

use crate::reaching::{Keyed, Locked};
use crate::{Answer, Refusal, Session, held};

const KNOWN: &str = "sealed.json";

/// The leave to send copies in the clear to one account. Nothing outside this file can make one.
#[derive(Debug, Clone)]
pub(crate) struct InTheClear {
    at: CloudAt,
}

impl InTheClear {
    pub(crate) fn covers(&self, at: &CloudAt) -> bool {
        self.at.same_account(at)
    }
}

/// How a cloud is opened.
#[derive(Clone)]
pub(crate) enum Opening {
    Keyed(Keyed),
    /// Left with a key from before the one this machine knows it by: read, emptied and left with a word, never sealed again.
    Outdated(Keyed),
    InTheClear(InTheClear),
    /// Read, emptied and left with a word, and never given a copy.
    Withheld,
}

impl Opening {
    pub(crate) fn keyed(&self) -> Option<&Keyed> {
        match self {
            Opening::Keyed(keyed) => Some(keyed),
            _ => None,
        }
    }
}

/// A cloud this machine knows to hold the person's copies sealed, with the name of its key and when that was so.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct Known {
    pub(crate) cloud: String,
    /// Empty where the key was never in use here.
    pub(crate) named: String,
    /// When it was said sealed, which a notice that it went back to plain has to be later than.
    pub(crate) at: i64,
    /// When it was last left sealed, which only a word that it was plain read from elsewhere is held against.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) left: Option<i64>,
}

impl Known {
    fn said(cloud: &str, named: &str, at: i64) -> Self {
        Self {
            cloud: cloud.to_string(),
            named: named.to_string(),
            at,
            left: None,
        }
    }
}

/// Given only where this machine never knew its copies sealed, where a notice it believes says they went back to plain,
/// or in the cloud in use while it is still being sealed, whose rounds stay plain until that ends. While that one turns,
/// no other cloud is given it: the log may not have brought the word that the copies are to be sealed.
pub(crate) fn in_the_clear(
    session: &Session,
    at: &CloudAt,
    notice: Option<&Unsealed>,
) -> Option<InTheClear> {
    let never = word_in_use(session, notice).is_none() && known(session, notice).is_empty();
    let elsewhere = turning_now(session).is_some_and(|turning| !turning.at.same_account(at));
    ((never && !elsewhere) || being_sealed(session, at)).then(|| InTheClear { at: at.clone() })
}

/// The sealed cloud this store is kept in: what the one in use says of itself first, since the log may not have been
/// read here, then the store's own, and then whichever a store taken in brought.
pub(crate) fn sealed_now(session: &Session) -> Option<String> {
    word_in_use(session, None).or_else(|| expected(session).map(|one| one.cloud))
}

/// The sealed cloud a place that says nothing of a seal is held against.
pub(crate) fn expected(session: &Session) -> Option<Known> {
    let mut all = known(session, None);
    let ours = tisty_core::store::peek_identity(session.paths.store());
    let own = all.iter().position(|one| Some(&one.cloud) == ours.as_ref());
    (!all.is_empty()).then(|| all.swap_remove(own.unwrap_or(0)))
}

/// The turn of the key this machine knows that cloud by, from what was said of it and what is in use here.
pub(crate) fn turn_known(session: &Session, cloud: &str) -> u32 {
    let said = said_of(session, cloud).and_then(|(named, _)| turn_named(&named));
    let in_use = session
        .reach
        .keyed()
        .filter(|one| one.locked.cloud == cloud)
        .map(|one| one.key.turned());
    said.max(in_use).unwrap_or_default()
}

/// The key's name and when it was last said so, for a cloud the log names or this machine wrote down.
pub(crate) fn said_of(session: &Session, cloud: &str) -> Option<(String, i64)> {
    let noted = noted_of(session, cloud);
    let seen = noted.as_ref().map_or(i64::MIN, |one| one.at);
    if let Some(named) = session.state.sealed.get(cloud) {
        let at = session.state.sealed_at.get(cloud).copied();
        let named = match noted {
            Some(one) if comes_later(&one.named, named) => one.named,
            _ => named.clone(),
        };
        return Some((named, at.unwrap_or_default().max(seen)));
    }
    noted
        .filter(|one| !one.named.is_empty())
        .map(|one| (one.named, one.at))
}

// A backup put back brings the log it had, which may name a key this machine already saw done with.
fn comes_later(named: &str, than: &str) -> bool {
    turn_named(named)
        .zip(turn_named(than))
        .is_some_and(|(named, than)| named > than)
}

fn noted_of(session: &Session, cloud: &str) -> Option<Known> {
    written(&session.paths)
        .into_iter()
        .find(|one| one.cloud == cloud)
}

/// The cloud in use while it goes from plain to sealed or back, here or on another machine.
pub(crate) struct TurningNow {
    at: CloudAt,
    /// What it will hold once it ends, as far as is known here.
    sealing: bool,
}

pub(crate) fn turning_now(session: &Session) -> Option<TurningNow> {
    let at = tisty_carrier::cloud_of(session.config.sync.as_ref())?;
    let home = session.reach.home_of(at);
    let sealing = match (
        Turning::left(&home),
        tisty_carrier::sealing_in(&crate::sealing::word_here(&home)),
    ) {
        (Some(left), _) => match left.turn {
            Turn::On => !left.giving_up,
            Turn::Off => false,
            Turn::Rekey => true,
        },
        (None, Sealing::Copying(turn)) => turn != Turn::Off,
        (None, Sealing::Closed) => true,
        (None, _) => return None,
    };
    Some(TurningNow {
        at: at.clone(),
        sealing,
    })
}

fn word_in_use(session: &Session, notice: Option<&Unsealed>) -> Option<String> {
    let at = tisty_carrier::cloud_of(session.config.sync.as_ref())?;
    let word = crate::sealing::word_here(&session.reach.home_of(at));
    let cloud = match tisty_carrier::sealing_in(&word) {
        Sealing::Sealed(said) => said.cloud,
        // It goes from one key to the next and is sealed all the way.
        _ if tisty_carrier::turn_of(&word) == Some(Turn::Rekey) => {
            tisty_carrier::sealed_in(&word)?.cloud
        }
        _ => return None,
    };
    let told =
        notice.is_some_and(|one| one.cloud == cloud && crate::unsealing::believed(session, one));
    let heard = crate::unsealing::believed_now(session).as_ref() == Some(&cloud);
    (!told && !heard).then_some(cloud)
}

fn being_sealed(session: &Session, at: &CloudAt) -> bool {
    let in_use = tisty_carrier::cloud_of(session.config.sync.as_ref())
        .is_some_and(|now| now.same_account(at));
    let home = session.reach.home_of(at);
    in_use
        && (Turning::left(&home).is_some_and(|left| left.turn == Turn::On)
            || tisty_carrier::sealing_in(&crate::sealing::word_here(&home))
                == Sealing::Copying(Turn::On))
}

// When that cloud was last said plain, by the log or by a notice heard before.
fn plain_since(session: &Session, cloud: &str) -> Option<i64> {
    let logged = session.state.unsealed_at.get(cloud).copied();
    let heard = session.reach.unsealed().filter(|one| one.0 == cloud);
    logged.max(heard.map(|one| one.1))
}

// The log, what was written down here and a key handed here, less what went back to plain later than each was said sealed.
fn known(session: &Session, notice: Option<&Unsealed>) -> Vec<Known> {
    let state = &session.state;
    let ours = tisty_core::store::peek_identity(session.paths.store());
    // What a store given up or restored over left written says nothing of the copies kept here now.
    let of_ours = |cloud: &str| ours.as_deref() == Some(cloud) || state.forebears.contains(cloud);
    let mut all: BTreeMap<String, Known> = BTreeMap::new();
    let mut knows = |one: Known| {
        let was = all.entry(one.cloud.clone()).or_insert_with(|| one.clone());
        was.at = was.at.max(one.at);
        was.left = was.left.max(one.left);
        if comes_later(&one.named, &was.named) {
            was.named = one.named;
        }
    };
    for (cloud, named) in &state.sealed {
        let at = state.sealed_at.get(cloud).copied();
        knows(Known::said(cloud, named, at.unwrap_or_default()));
    }
    written(&session.paths)
        .into_iter()
        .filter(|one| of_ours(&one.cloud))
        .for_each(&mut knows);
    if let Some(cloud) = session
        .config
        .key_handed
        .as_ref()
        .filter(|one| of_ours(one))
    {
        knows(Known::said(cloud, "", 0));
    }
    // The store's own cloud holds what every store taken in brought, so its going back to plain answers for them too.
    let ours_plain = ours.as_deref().and_then(|ours| plain_since(session, ours));
    let told = notice.filter(|one| crate::unsealing::believed(session, one));
    let told_of = |cloud: &str| {
        told.is_some_and(|one| one.cloud == cloud || Some(&one.cloud) == ours.as_ref())
    };
    all.into_values()
        .filter(|one| {
            let sealed = one.left.map_or(one.at, |left| left.max(one.at));
            let plain = plain_since(session, &one.cloud).max(ours_plain);
            !told_of(&one.cloud) && plain.is_none_or(|plain| plain < sealed)
        })
        .collect()
}

pub(crate) fn knows_a_seal(session: &Session) -> bool {
    !known(session, None).is_empty()
}

static WRITING: Mutex<()> = Mutex::new(());

// No file means this machine never knew a seal; one that does not read is told apart and never taken for that.
fn written(paths: &Paths) -> Vec<Known> {
    match std::fs::read(paths.private().join(KNOWN)) {
        Err(why) if why.kind() == std::io::ErrorKind::NotFound => Vec::new(),
        read => read
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_else(|| unread(paths)),
    }
}

// Known sealed when it was last written, so that a later word that the cloud is plain still undoes it.
fn unread(paths: &Paths) -> Vec<Known> {
    let at = std::fs::metadata(paths.private().join(KNOWN))
        .and_then(|file| file.modified())
        .ok()
        .and_then(|when| jiff::Timestamp::try_from(when).ok())
        .map_or_else(now, jiff::Timestamp::as_second);
    let cloud = tisty_core::store::peek_identity(paths.store());
    cloud
        .map(|cloud| Known::said(&cloud, "", at))
        .into_iter()
        .collect()
}

fn rewritten(paths: &Paths, change: impl FnOnce(&mut Vec<Known>)) -> tisty_core::Result<()> {
    let _one = WRITING
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut all = written(paths);
    let before = all.clone();
    change(&mut all);
    if all == before {
        return Ok(());
    }
    std::fs::create_dir_all(paths.private())?;
    let bytes = serde_json::to_vec(&all).map_err(std::io::Error::other)?;
    tisty_core::store::write_atomic(&paths.private().join(KNOWN), &bytes)
}

/// Kept here so that leaving that cloud, or a log that never names it, does not make this machine forget.
pub(crate) fn written_down(paths: &Paths, one: Known) -> tisty_core::Result<()> {
    rewritten(paths, |all| {
        let was = all.iter().position(|was| was.cloud == one.cloud);
        match was {
            // Never named less, nor by a key from before, nor said earlier than it was.
            Some(was) => {
                let was = &mut all[was];
                was.at = was.at.max(one.at);
                was.left = was.left.max(one.left);
                if !one.named.is_empty() && !comes_later(&was.named, &one.named) {
                    was.named = one.named;
                }
            }
            None => all.push(one),
        }
    })
}

pub(crate) fn noted(paths: &Paths, cloud: &str, named: &str, at: i64) {
    if let Err(why) = written_down(paths, Known::said(cloud, named, at)) {
        crate::blamed(
            channel::CLOUD,
            "that the cloud is sealed could not be written down here",
            why,
        );
    }
}

/// The key was found for a cloud known sealed: its name is written down beside when that was so, or was first seen here.
pub(crate) fn named_now(session: &Session, cloud: &str, named: &str) {
    let logged = session.state.sealed_at.get(cloud).copied();
    let known = logged.max(noted_of(session, cloud).map(|one| one.at));
    let seen = || (word_in_use(session, None).as_deref() == Some(cloud)).then(now);
    if let Some(at) = known.or_else(seen) {
        noted(&session.paths, cloud, named, at);
    }
}

/// The place in use says itself that it went back to plain, so when it was last left sealed no longer counts.
pub(crate) fn heard_plain(paths: &Paths, cloud: &str) {
    let forgotten = rewritten(paths, |all| {
        for one in all.iter_mut().filter(|one| one.cloud == cloud) {
            one.left = None;
        }
    });
    if let Err(why) = forgotten {
        crate::blamed(
            channel::CLOUD,
            "that the cloud is plain again could not be written down here",
            why,
        );
    }
}

pub(crate) fn now() -> i64 {
    jiff::Timestamp::now().as_second()
}

/// Written before a cloud sealed, or being sealed, is left, and the cloud is not left where it cannot be. It was so as it
/// was left, whatever another machine did before or a clock ahead dated later.
pub(crate) fn noted_on_leaving(session: &Session) -> Answer<()> {
    let being = || {
        turning_now(session)
            .filter(|turning| turning.sealing)
            .and_then(|_| tisty_core::store::peek_identity(session.paths.store()))
    };
    let Some(cloud) = word_in_use(session, None).or_else(being) else {
        return Ok(());
    };
    let in_use = session
        .reach
        .keyed()
        .filter(|one| one.locked.cloud == cloud)
        .map(|one| one.locked.named);
    let named = in_use
        .or_else(|| said_of(session, &cloud).map(|one| one.0))
        .unwrap_or_default();
    let logged = session.state.sealed_at.get(&cloud).copied();
    let at = logged
        .max(noted_of(session, &cloud).map(|one| one.at))
        .unwrap_or_else(now);
    let ours = tisty_core::store::peek_identity(session.paths.store());
    let plain = plain_since(session, &cloud)
        .max(ours.as_deref().and_then(|ours| plain_since(session, ours)));
    let left = plain.map_or_else(now, |plain| now().max(plain.saturating_add(1)));
    let one = Known {
        left: Some(left),
        ..Known::said(&cloud, &named, at)
    };
    written_down(&session.paths, one).map_err(|why| {
        crate::blamed(
            channel::CLOUD,
            "that the cloud left is sealed could not be written down here",
            why,
        )
    })
}

/// The cloud went back to plain on this very machine.
pub(crate) fn let_be_plain(paths: &Paths, cloud: &str) {
    if let Err(why) = rewritten(paths, |all| all.retain(|one| one.cloud != cloud)) {
        crate::blamed(
            channel::CLOUD,
            "that the cloud is plain again could not be written down here",
            why,
        );
    }
}

/// The key a place not used yet is sealed with: the log's name for it, the one in use or handed here, or the person the log
/// names has to vouch for it, since any other phrase could be the wrong one.
pub(crate) fn key_for_a_new_place(
    session: &Mutex<Session>,
    at: &CloudAt,
    sealed: &SealedAs,
) -> Answer<Option<Keyed>> {
    let cloud = sealed.cloud.as_str();
    let vouched = {
        let session = held(session);
        said_of(&session, cloud).is_some()
            || session.config.key_handed.as_deref() == Some(cloud)
            || session.state.persons.names_a_person()
            || session
                .reach
                .keyed()
                .is_some_and(|one| one.locked.cloud == cloud)
    };
    match vouched {
        true => key_of(session, at, sealed),
        false => Ok(None),
    }
}

/// The key in use where this machine reads that cloud already, and else the one it was handed or its phrase makes. Never
/// one from before the key this machine knows that cloud by.
pub(crate) fn key_of(
    session: &Mutex<Session>,
    at: &CloudAt,
    sealed: &SealedAs,
) -> Answer<Option<Keyed>> {
    let cloud = sealed.cloud.as_str();
    let (said, in_use) = {
        let session = held(session);
        (
            said_of(&session, cloud)
                .map(|one| one.0)
                .filter(|named| !named.is_empty()),
            session
                .reach
                .keyed()
                .filter(|one| one.reads(sealed))
                .map(|one| one.key),
        )
    };
    let key = match (in_use, &said) {
        (Some(key), _) => Some(key),
        (None, Some(said)) => crate::identity::cloud_key_after(session, sealed, said)?,
        (None, None) => crate::identity::cloud_key(session, sealed)?,
    };
    let Some(key) = key else {
        return Ok(None);
    };
    if said.is_some_and(|said| !key.follows(cloud, &said)) {
        return Err(Refusal::of("cloudOtherPhrase"));
    }
    Ok(Some(Keyed {
        locked: Locked {
            at: at.clone(),
            cloud: cloud.to_string(),
            named: key.named_for(cloud),
        },
        key,
    }))
}

/// How a cloud left is sealed now, or none for one that was not left sealed.
fn sealed_there(session: &Mutex<Session>, at: &CloudAt) -> Answer<Option<SealedAs>> {
    let home = held(session).reach.home_of(at);
    let Sealing::Sealed(heard) = tisty_carrier::sealing_in(&crate::sealing::word_here(&home))
    else {
        return Ok(None);
    };
    // Another computer may have changed its key since this one left, so the place itself says which one it is.
    let there = crate::reaching::looked_at(&home, at)
        .map_err(|_| Refusal::about("cloudLost", at.shown().to_string()))?;
    let turned = tisty_carrier::turn_there(&*there, &home, &heard.cloud, heard.turned)
        .map_err(|hitch| crate::sealing::refused_by(hitch, &at.provider))?;
    // A place says a turn it already went past only when its provider brings back what it had.
    if turned < heard.turned {
        return Err(Refusal::of("cloudSealed"));
    }
    Ok(Some(SealedAs::of(heard.cloud, turned)))
}

/// Whether the place is sealed with a key from before the one this machine knows that cloud by.
pub(crate) fn outdated(session: &Mutex<Session>, sealed: &SealedAs) -> bool {
    sealed.turned < turn_known(&held(session), &sealed.cloud)
}

/// A key from before, made only by the phrase that makes the one the log names, and never one to seal with.
fn key_before(session: &Mutex<Session>, at: &CloudAt, sealed: &SealedAs) -> Answer<Keyed> {
    let cloud = sealed.cloud.as_str();
    let said = said_of(&held(session), cloud).map(|one| one.0);
    let seed =
        crate::identity::seed_here(session)?.ok_or_else(|| Refusal::of("wipeNeedsPhrase"))?;
    if said.is_none_or(|said| CloudKey::of_named(&seed, cloud, &said).is_none()) {
        return Err(Refusal::of("cloudOtherPhrase"));
    }
    let key = CloudKey::of_turn(&seed, sealed.turned);
    Ok(Keyed {
        locked: Locked {
            at: at.clone(),
            cloud: cloud.to_string(),
            named: key.named_for(cloud),
        },
        key,
    })
}

/// How a cloud already left is opened, to tell its machines or to empty it. One left sealed opens only with its key: read
/// in the clear it is refused, and nothing there can be changed.
pub(crate) fn opening_left(session: &Mutex<Session>, at: &CloudAt) -> Answer<Opening> {
    match sealed_there(session, at)? {
        None => {
            Ok(in_the_clear(&held(session), at, None)
                .map_or(Opening::Withheld, Opening::InTheClear))
        }
        Some(sealed) if outdated(session, &sealed) => {
            key_before(session, at, &sealed).map(Opening::Outdated)
        }
        Some(sealed) => key_of(session, at, &sealed)?
            .map(Opening::Keyed)
            .ok_or_else(|| Refusal::of("cloudSealed")),
    }
}

#[cfg(test)]
#[path = "keying_test.rs"]
mod tests;
