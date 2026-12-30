//! Records for a plugin, in a window of Tisty's: the plugin learns of a file only once the person accepts it.

use std::io::ErrorKind;
use std::sync::{Mutex, PoisonError};

use serde_json::{Value, json};
use tauri::Manager;
use tisty_core::Error;
use tisty_core::api::documents::attach::{self, Kept, Via};
use tisty_plugin::calls::device::{DeviceRecord, LONGEST_SECONDS, Recorded};
use tisty_plugin::calls::things::{Outcome, Settled};
use tisty_plugin::calls::{Fault, Refused, read};

use super::Asked;
use crate::answers::attaching::Keeping;
use crate::answers::pasting::{Part, Uploads, taken};
use crate::answers::plugins::name_of;
use crate::plugin_bridge::why::failed;
use crate::plugin_bridge::{caught_up, json as said};
use crate::recording::{self, Ended, Kind, LARGEST, Taken};
use crate::{Session, held};

pub fn answer(asked: &Asked<'_>) -> Result<Value, Fault> {
    let DeviceRecord { kind, seconds } = read(asked.args)?;
    let kind = match kind {
        Recorded::Sound => Kind::Sound,
        Recorded::Photo => Kind::Photo,
    };
    let session = asked.app.state::<Mutex<Session>>();
    // Before the person records anything, or what they accept may have nowhere to go.
    caught_up(&session)?;
    let window = recording::begin(
        asked.app,
        recording::Asked {
            who: name_of(asked.app, &session, asked.record),
            kind,
            seconds: seconds.0.map_or(LONGEST_SECONDS, |most| most.0) as u32,
        },
    )
    .ok_or(Refused::Busy)?;
    let ended = window.ended(asked.stopped);
    if (asked.stopped)() {
        return Err(Refused::Cancelled.into());
    }
    let settled = accepted(ended)?.map(|taken| {
        let _asked = crate::UNFINISHED.after();
        let lang = crate::viewing::lang_of(asked.app);
        let name = crate::native::text(lang, called(kind));
        let turn = asked.app.state::<Keeping>().turn();
        kept(&session, &turn, &asked.record.id, (name, &taken))
    });
    Ok(said(&settled_as(settled.transpose()?)?)?)
}

fn called(kind: Kind) -> &'static str {
    match kind {
        Kind::Sound => "recordedSound",
        Kind::Photo => "recordedPhoto",
    }
}

/// Nothing when the person said no.
fn accepted(ended: Ended) -> Result<Option<Taken>, Refused> {
    match ended {
        Ended::Taken(taken) => Ok(Some(taken)),
        Ended::Declined => Ok(None),
        Ended::Barred => Err(Refused::Barred),
        Ended::Absent => Err(Refused::Absent),
        Ended::Failed => Err(Refused::Failed),
    }
}

fn settled_as(kept: Option<Kept>) -> Result<Settled, Refused> {
    let things = kept
        .iter()
        .map(|one| serde_json::from_value(json!({ "attached": one.at })))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| Refused::Failed)?;
    Ok(Settled {
        answer: match kept {
            Some(_) => Outcome::Done,
            None => Outcome::Declined,
        },
        things,
        print: None,
        review: None,
    })
}

fn kept(
    session: &Mutex<Session>,
    turn: &Mutex<()>,
    plugin: &str,
    (name, what): (&str, &Taken),
) -> Result<Kept, Fault> {
    let root = held(session).paths.data().to_path_buf();
    let most = LARGEST as u64;
    let whole = Part {
        upload: String::new(),
        name: format!("{name}.{}", what.form.ending()),
        at: 0,
        last: true,
        bytes: &what.bytes,
    };
    let laid = taken(&Uploads::default(), whole, most, |source, _| {
        let _alone = turn.lock().unwrap_or_else(PoisonError::into_inner);
        Ok(attach::keep(source, &root, most))
    });
    let (kept, _) = laid.ok().flatten().ok_or(Refused::Failed)?;
    let kept = kept.map_err(unkept)?;
    held(session)
        .as_plugin(plugin, |now| now.commit(kept.told(Via::Plugin)))
        .map_err(unkept)?;
    Ok(kept)
}

fn unkept(why: Error) -> Fault {
    match why {
        Error::Io(why) if why.kind() == ErrorKind::StorageFull => Refused::Full.into(),
        why => failed(why),
    }
}

#[cfg(test)]
#[path = "device_test.rs"]
mod tests;
