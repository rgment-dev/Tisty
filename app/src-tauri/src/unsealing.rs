use std::path::Path;
use std::sync::Mutex;

use tauri::AppHandle;
use tisty_carrier::{Remote, Sealing, knock};
use tisty_core::event::DeviceId;
use tisty_core::witness::{self, Fact, channel};
use tisty_share_proto::notice::Unsealed;

use crate::handed::Knocking;
use crate::to_window::ToWindow;
use crate::{Session, held};

// Left in the plain root, since the machines still reading the sealed side can never pull the log's own word of it.
pub fn say(session: &Mutex<Session>, plain: &dyn Remote, home: &Path, cloud: &str, named: &str) {
    let (paths, device) = {
        let session = held(session);
        (session.paths.clone(), session.config.device_id.clone())
    };
    let Some(signer) = tisty_core::signing::mine(&paths, &device) else {
        return;
    };
    let notice = Unsealed::signed(
        cloud,
        named,
        &device.0,
        &signer,
        jiff::Timestamp::now().as_second(),
    );
    if let Err(why) = knock::said_unsealed(plain, home, &notice) {
        witness::warn(
            channel::CLOUD,
            "the cloud went back to plain and the notice for the other machines could not be left",
            &[("why", Fact::Why(why.code().to_string()))],
        );
    }
}

// Believed only from a machine the log seats, retiring the very key the log names, and later than the word here that it was sealed.
pub(crate) fn believed(session: &Session, notice: &Unsealed) -> bool {
    let state = &session.state;
    let Some((named, at)) = crate::keying::said_of(session, &notice.cloud) else {
        return false;
    };
    let by = DeviceId(notice.by.clone());
    notice.holds()
        && state.devices.contains(&by)
        && !state.assistants.contains(&by)
        && notice
            .key()
            .is_some_and(|key| state.keys.get(&by) == Some(&tisty_core::signing::shown_of(&key)))
        && named == notice.named
        && notice.at > at
}

pub fn believed_now(session: &Session) -> Option<String> {
    let (cloud, at) = session.reach.unsealed()?;
    let later = crate::keying::said_of(session, &cloud).is_some_and(|(_, sealed)| at > sealed);
    later.then_some(cloud)
}

pub(crate) fn heard(session: &Session, notice: &Unsealed) -> bool {
    let took = believed(session, notice);
    if took {
        session
            .reach
            .unsealed_is(Some((notice.cloud.clone(), notice.at)));
        crate::keying::heard_plain(&session.paths, &notice.cloud);
        session.reach.tried_for(None);
    }
    took
}

fn hears(session: &Session) -> bool {
    let Some(at) = tisty_carrier::cloud_of(session.config.sync.as_ref()) else {
        return false;
    };
    if believed_now(session).is_some() || !crate::keying::knows_a_seal(session) {
        return false;
    }
    let home = session.reach.home_of(at);
    if tisty_carrier::Turning::left(&home).is_some() {
        return false;
    }
    let said_plain = matches!(
        tisty_carrier::sealing_of(&tisty_carrier::mirrored_at(&home)),
        Sealing::Plain | Sealing::Unsaid
    );
    said_plain || session.reach.tried().is_some()
}

/// True when this round was spent on the notice of a cloud turned back to plain, so the rest of the knocking waits.
pub fn looked_for(app: &AppHandle, session: &Mutex<Session>, knocking: &Knocking) -> bool {
    let (at, home) = {
        let session = held(session);
        if !hears(&session) {
            return false;
        }
        let Some(at) = tisty_carrier::cloud_of(session.config.sync.as_ref()).cloned() else {
            return false;
        };
        let home = session.reach.home_of(&at);
        (at, home)
    };
    if !crate::handed::due(knocking, crate::handed::ASKED_EVERY) {
        return true;
    }
    let Ok(plain) = crate::handed::reached(knocking, &home, &at) else {
        return true;
    };
    match noticed(session, &*plain, &home) {
        true => {
            tauri::async_runtime::block_on(crate::identity::seal_the_cloud(session));
            let _ = ToWindow::Stirred(None).everywhere(app);
            true
        }
        false => !goes_on(knocking, &home),
    }
}

// Whether a notice stood up there that this machine believes.
fn noticed(session: &Mutex<Session>, plain: &dyn Remote, home: &Path) -> bool {
    let notice = match knock::unsealed_of(plain, home) {
        Ok(Some(notice)) => notice,
        Ok(None) => return false,
        Err(why) => {
            witness::note(
                channel::CLOUD,
                "the notice of a cloud turned back to plain could not be read",
                &[("why", Fact::Why(why.code().to_string()))],
            );
            return false;
        }
    };
    heard(&held(session), &notice)
}

// While the place still says it is sealed what is missing is its key, so this same look goes on to ask for it.
fn goes_on(knocking: &Knocking, home: &Path) -> bool {
    let sealed = matches!(
        tisty_carrier::sealing_of(&tisty_carrier::mirrored_at(home)),
        Sealing::Sealed(_)
    );
    if sealed {
        knocking.look_now();
    }
    sealed
}

#[cfg(test)]
#[path = "unsealing_test.rs"]
mod tests;
