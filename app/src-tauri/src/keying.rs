//! Whether a cloud is opened with its key or in the clear. Every way into a cloud asks here, and only here is the leave
//! to write in the clear ever given.

use std::collections::BTreeMap;
use std::sync::Mutex;

use tisty_carrier::{Sealing, Turn, Turning};
use tisty_core::Paths;
use tisty_core::config::CloudAt;
use tisty_core::witness::channel;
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
    pub(crate) at: i64,
}

/// Given only where this machine never knew its copies sealed, where a notice it believes says they went back to plain,
/// or in the cloud in use while it is still being sealed, whose rounds stay plain until that ends.
pub(crate) fn in_the_clear(
    session: &Session,
    at: &CloudAt,
    notice: Option<&Unsealed>,
) -> Option<InTheClear> {
    let never = word_in_use(session, notice).is_none() && known(session, notice).is_empty();
    (never || being_sealed(session, at)).then(|| InTheClear { at: at.clone() })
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

/// The key's name and when it was so, for a cloud the log names or this machine wrote down.
pub(crate) fn said_of(session: &Session, cloud: &str) -> Option<(String, i64)> {
    if let Some(named) = session.state.sealed.get(cloud) {
        let at = session.state.sealed_at.get(cloud).copied();
        return Some((named.clone(), at.unwrap_or_default()));
    }
    written(&session.paths)
        .into_iter()
        .find(|one| one.cloud == cloud && !one.named.is_empty())
        .map(|one| (one.named, one.at))
}

fn word_in_use(session: &Session, notice: Option<&Unsealed>) -> Option<String> {
    let at = tisty_carrier::cloud_of(session.config.sync.as_ref())?;
    let word = crate::sealing::word_here(&session.reach.home_of(at));
    let Sealing::Sealed(cloud) = tisty_carrier::sealing_in(&word) else {
        return None;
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
        && (Turning::left(&home).is_some_and(|left| left.on)
            || tisty_carrier::sealing_in(&crate::sealing::word_here(&home))
                == Sealing::Copying(Turn::On))
}

// The log, what was written down here and a key handed here, less what went back to plain later than each was said sealed.
fn known(session: &Session, notice: Option<&Unsealed>) -> Vec<Known> {
    let state = &session.state;
    let ours = tisty_core::store::peek_identity(session.paths.store());
    // What a store given up or restored over left written says nothing of the copies kept here now.
    let of_ours = |cloud: &str| ours.as_deref() == Some(cloud) || state.forebears.contains(cloud);
    let mut all: BTreeMap<String, Known> = BTreeMap::new();
    let mut knows = |one: Known| {
        all.entry(one.cloud.clone()).or_insert(one);
    };
    for (cloud, named) in &state.sealed {
        knows(Known {
            cloud: cloud.clone(),
            named: named.clone(),
            at: state.sealed_at.get(cloud).copied().unwrap_or_default(),
        });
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
        knows(Known {
            cloud: cloud.clone(),
            named: String::new(),
            at: 0,
        });
    }
    let believed = notice.filter(|one| crate::unsealing::believed(session, one));
    let plain_since = |cloud: &str| {
        let heard = session.reach.unsealed().filter(|one| one.0 == cloud);
        let told = believed.filter(|one| one.cloud == cloud).map(|one| one.at);
        let logged = state.unsealed_at.get(cloud).copied();
        [logged, heard.map(|one| one.1), told]
            .into_iter()
            .flatten()
            .max()
    };
    // The store's own cloud holds what every store taken in brought, so its going back to plain answers for them too.
    let ours_plain = ours.as_deref().and_then(plain_since);
    all.into_values()
        .filter(|one| {
            plain_since(&one.cloud)
                .max(ours_plain)
                .is_none_or(|plain| plain < one.at)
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

fn unread(paths: &Paths) -> Vec<Known> {
    let cloud = tisty_core::store::peek_identity(paths.store());
    cloud
        .map(|cloud| Known {
            cloud,
            named: String::new(),
            at: i64::MAX,
        })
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
            // An unnamed one adds nothing to what is known already.
            Some(_) if one.named.is_empty() => {}
            Some(was) => all[was] = one,
            None => all.push(one),
        }
    })
}

pub(crate) fn noted(paths: &Paths, cloud: &str, named: &str, at: i64) {
    let one = Known {
        cloud: cloud.to_string(),
        named: named.to_string(),
        at,
    };
    if let Err(why) = written_down(paths, one) {
        crate::blamed(
            channel::CLOUD,
            "that the cloud is sealed could not be written down here",
            why,
        );
    }
}

pub(crate) fn now() -> i64 {
    jiff::Timestamp::now().as_second()
}

/// Written before a sealed cloud is left, and the cloud is not left where it cannot be.
pub(crate) fn noted_on_leaving(session: &Session) -> Answer<()> {
    let Some(cloud) = word_in_use(session, None) else {
        return Ok(());
    };
    let in_use = session
        .reach
        .keyed()
        .filter(|one| one.locked.cloud == cloud)
        .map(|one| (one.locked.named, now()));
    let (named, at) = said_of(session, &cloud)
        .or(in_use)
        .unwrap_or_else(|| (String::new(), now()));
    written_down(&session.paths, Known { cloud, named, at }).map_err(|why| {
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

/// The key a place not used yet is sealed with: a phrase nothing here vouches for would seal it with the wrong one.
pub(crate) fn key_for_a_new_place(
    session: &Mutex<Session>,
    at: &CloudAt,
    cloud: &str,
) -> Answer<Option<Keyed>> {
    let vouched = {
        let session = held(session);
        said_of(&session, cloud).is_some()
            || session
                .reach
                .keyed()
                .is_some_and(|one| one.locked.cloud == cloud)
    };
    match vouched {
        true => key_of(session, at, cloud),
        false => Ok(None),
    }
}

/// The key in use where this machine reads that cloud already, and else the one it was handed or its phrase makes.
pub(crate) fn key_of(session: &Mutex<Session>, at: &CloudAt, cloud: &str) -> Answer<Option<Keyed>> {
    let (said, in_use) = {
        let session = held(session);
        (
            said_of(&session, cloud).map(|one| one.0),
            session
                .reach
                .keyed()
                .filter(|one| one.locked.cloud == cloud)
                .map(|one| one.key),
        )
    };
    let key = match in_use {
        Some(key) => Some(key),
        None => crate::identity::cloud_key(session, cloud)?,
    };
    let Some(key) = key else {
        return Ok(None);
    };
    let named = key.named_for(cloud);
    if said.is_some_and(|said| said != named) {
        return Err(Refusal::of("cloudOtherPhrase"));
    }
    Ok(Some(Keyed {
        locked: Locked {
            at: at.clone(),
            cloud: cloud.to_string(),
            named,
        },
        key,
    }))
}

/// A cloud left sealed opens only with its key: read in the clear it is refused, and nothing there can be changed.
pub(crate) fn key_left(session: &Mutex<Session>, at: &CloudAt) -> Answer<Option<Keyed>> {
    let home = held(session).reach.home_of(at);
    let Sealing::Sealed(cloud) = tisty_carrier::sealing_in(&crate::sealing::word_here(&home))
    else {
        return Ok(None);
    };
    key_of(session, at, &cloud)?
        .map(Some)
        .ok_or_else(|| Refusal::of("cloudSealed"))
}

/// How a cloud already left is opened, to tell its machines or to empty it.
pub(crate) fn opening_left(session: &Mutex<Session>, at: &CloudAt) -> Answer<Opening> {
    if let Some(keyed) = key_left(session, at)? {
        return Ok(Opening::Keyed(keyed));
    }
    Ok(in_the_clear(&held(session), at, None).map_or(Opening::Withheld, Opening::InTheClear))
}

#[cfg(test)]
#[path = "keying_test.rs"]
mod tests;
