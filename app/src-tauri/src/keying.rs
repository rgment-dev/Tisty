//! Which key opens a sealed cloud, whatever account it stands in and whether or not it is the chosen one.

use std::sync::Mutex;

use tisty_carrier::Sealing;
use tisty_core::config::CloudAt;

use crate::reaching::{Keyed, Locked};
use crate::{Answer, Refusal, Session, held};

/// The sealed cloud this store is kept in: the chosen one's own word first, since the log's may not have been read here, and
/// then the log's. Neither counts once a machine it seats said that the cloud went back to plain.
pub(crate) fn sealed_now(session: &Session) -> Option<String> {
    let chosen = tisty_carrier::cloud_of(session.config.sync.as_ref())
        .map(|at| crate::sealing::word_here(&session.reach.home_of(at)))
        .map(|word| tisty_carrier::sealing_in(&word));
    let named = match chosen {
        Some(Sealing::Sealed(cloud)) => Some(cloud),
        _ => sealed_by_the_log(session),
    };
    named.filter(|cloud| crate::unsealing::believed_now(session).as_ref() != Some(cloud))
}

fn sealed_by_the_log(session: &Session) -> Option<String> {
    match session.state.sealed_cloud() {
        Some((cloud, _)) => Some(cloud.to_string()),
        // Stores taken in bring the clouds they were sealed in, and only ours says how ours stands.
        None => tisty_core::store::peek_identity(session.paths.store())
            .filter(|ours| session.state.sealed.contains_key(ours)),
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
        session.state.sealed.contains_key(cloud)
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
            session.state.sealed.get(cloud).cloned(),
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
