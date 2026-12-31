//! Records for a plugin, in a window of Tisty's: the plugin learns of a file only once the person accepts it.

use std::sync::{Arc, Mutex, PoisonError};

use serde_json::{Value, json};
use tauri::Manager;
use tisty_core::api::documents::attach::{self, Via};
use tisty_plugin::calls::device::{DeviceRecord, LONGEST_SECONDS, Recorded};
use tisty_plugin::calls::things::{Outcome, Settled};
use tisty_plugin::calls::{Fault, Refused, json as said, read};
use tisty_plugin::record::Installed;

use super::Asked;
use crate::answers::attaching::Keeping;
use crate::plugin_files::with_lent;
use crate::plugins::calls::device::programs;
use crate::plugins::kept::found::caught_up;
use crate::plugins::kept::synced::whose;
use crate::plugins::running::listing::name_of;
use crate::recording::{self, Ended, Keeps, Kind, Taken};
use crate::{Answer, Session, held};

pub fn answer(asked: &Asked<'_>) -> Result<Value, Fault> {
    match asked.door.name {
        "device.findPrograms" => {
            let looking = asked.app.state::<programs::Looking>();
            let all = programs::found(asked.record, asked.args, &looking, asked.stopped)?;
            Ok(said(&all)?)
        }
        "device.record" => record(asked),
        _ => Err(Refused::Unknown.into()),
    }
}

fn record(asked: &Asked<'_>) -> Result<Value, Fault> {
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
        keeps(asked.app.clone(), asked.record.clone(), kind),
    )
    .ok_or(Refused::Busy)?;
    let ended = window.ended(asked.stopped);
    if (asked.stopped)() {
        return Err(Refused::Cancelled.into());
    }
    Ok(said(&settled(ended)?)?)
}

/// In the window's own thread, which the person still has in front if it cannot be.
fn keeps(app: tauri::AppHandle, record: Installed, kind: Kind) -> Keeps {
    Arc::new(move |taken| {
        let _asked = crate::UNFINISHED.after();
        let name = crate::native::text(crate::viewing::lang_of(&app), called(kind));
        let turn = app.state::<Keeping>().turn();
        kept(
            &app.state::<Mutex<Session>>(),
            &turn,
            &record,
            (name, taken),
        )
    })
}

fn called(kind: Kind) -> &'static str {
    match kind {
        Kind::Sound => "recordedSound",
        Kind::Photo => "recordedPhoto",
    }
}

fn settled(ended: Ended) -> Result<Settled, Refused> {
    let (answer, at) = match ended {
        Ended::Kept(at) => (Outcome::Done, Some(at)),
        Ended::Declined => (Outcome::Declined, None),
        Ended::Barred => return Err(Refused::Barred),
        Ended::Absent => return Err(Refused::Absent),
        Ended::Failed => return Err(Refused::Failed),
    };
    let things = at
        .iter()
        .map(|at| serde_json::from_value(json!({ "attached": at })))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| Refused::Failed)?;
    Ok(Settled {
        answer,
        things,
        print: None,
        review: None,
    })
}

fn kept(
    session: &Mutex<Session>,
    turn: &Mutex<()>,
    record: &Installed,
    (name, what): (&str, &Taken),
) -> Answer<String> {
    let _alone = turn.lock().unwrap_or_else(PoisonError::into_inner);
    let (state, root) = {
        let now = held(session);
        (now.state.clone(), now.paths.data().to_path_buf())
    };
    let called = format!("{name}.{}", what.form.ending());
    let brought = with_lent(session, record, |lent| {
        attach::bring(&what.bytes, &called, &root, &state, lent)
    })?;
    if brought.new {
        let via = match whose(record).loose {
            true => Via::LoosePlugin,
            false => Via::Plugin,
        };
        let told = brought.kept.told(via);
        held(session).as_plugin(&record.id, |now| now.commit(told))?;
    }
    Ok(brought.kept.at)
}

#[cfg(test)]
#[path = "device_test.rs"]
mod tests;

#[cfg(test)]
#[path = "device_alone_test.rs"]
mod alone;
