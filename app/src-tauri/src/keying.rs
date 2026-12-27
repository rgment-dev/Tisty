//! Which key opens a sealed cloud, whatever account it stands in and whether or not it is the chosen one.

use std::sync::Mutex;

use tisty_carrier::Sealing;
use tisty_core::config::CloudAt;

use crate::reaching::{Keyed, Locked};
use crate::{Answer, Refusal, Session, held};

/// The sealed cloud the log names for this store, unless a machine it seats said since that it went back to plain.
pub(crate) fn sealed_by_the_log(session: &Session) -> Option<String> {
    let sealed = &session.state.sealed;
    let named = match session.state.sealed_cloud() {
        Some((cloud, _)) => Some(cloud.to_string()),
        // Stores taken in bring the clouds they were sealed in, and only ours says how ours stands.
        None => tisty_core::store::peek_identity(session.paths.store())
            .filter(|ours| sealed.contains_key(ours)),
    };
    named.filter(|cloud| crate::unsealing::believed_now(session).as_ref() != Some(cloud))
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
