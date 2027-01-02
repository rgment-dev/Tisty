//! Whether all that goes to a place stands still, said by the person from a window.

use std::sync::Mutex;

use serde::Serialize;
use serde_json::json;
use tisty_plugin::calls::Refused;
use tisty_plugin::calls::things::Outcome;
use tisty_plugin::record::Installed;
use tisty_plugin::watching::MIRROR;

use crate::answers::agents_switched::{self, LetGo};
use crate::plugins::door::mirrors::StandsNow;
use crate::plugins::kept::approved::Approved;
use crate::plugins::kept::mirrors::list::Looked;
use crate::plugins::kept::mirrors::pausing::{Who, pause, place_paused};
use crate::plugins::kept::watches::moved;
use crate::{Answer, Refusal, Session};

/// All that goes to one place, as the menu of a card offers to pause it.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Going {
    /// What the person knows the place by.
    pub(crate) title: String,
    pub(crate) paused: bool,
}

/// Nothing where no mirror of the plugin goes, or while the person has not chosen where that is.
pub(crate) fn going(session: &Mutex<Session>, record: &Installed, place: &str) -> Option<Going> {
    let paused = place_paused(session, &StandsNow::of(record), place)?;
    let private = Looked::of(session).paths.private();
    let all = crate::plugins::kept::placed::read(&private, &record.id).ok()?;
    let title = all.get(place)?.title.clone();
    Some(Going { title, paused })
}

pub(crate) fn turned(
    session: &Mutex<Session>,
    record: &Installed,
    place: &str,
    on: bool,
) -> Answer<()> {
    let asked = serde_json::from_value(json!({ "place": place, "paused": on }))
        .map_err(|_| Refusal::of("invalid"))?;
    let plugin = StandsNow::of(record);
    match pause(session, &plugin, &asked, Who::Person).map_err(|why| why.why) {
        Ok(Outcome::Done) => Ok(()),
        // It goes on only once what holds more than this place does.
        Ok(_) => Err(Refusal::of("pluginPlaceHeld")),
        Err(Refused::Missing) => Err(Refusal::of("gone")),
        Err(_) => Err(Refusal::of("unwritable")),
    }
}

#[tauri::command(async)]
pub fn plugin_placed_going(
    session: tauri::State<'_, Mutex<Session>>,
    approved: tauri::State<'_, Approved>,
    id: String,
    place: String,
) -> Answer<Option<Going>> {
    let record = approved.record(&id).ok_or_else(|| Refusal::of("stopped"))?;
    crate::plugins::kept::found::caught_up(&session).map_err(|_| Refusal::of("unreadable"))?;
    Ok(going(&session, &record, &place))
}

/// The person's own pause, which the plugin does not take back.
#[tauri::command(async)]
pub fn plugin_placed_pause(
    app: tauri::AppHandle,
    session: tauri::State<'_, Mutex<Session>>,
    approved: tauri::State<'_, Approved>,
    id: String,
    place: String,
    paused: bool,
) -> Answer<()> {
    let record = approved.record(&id).ok_or_else(|| Refusal::of("stopped"))?;
    crate::plugins::kept::found::caught_up(&session).map_err(|_| Refusal::of("unreadable"))?;
    let told = turned(&session, &record, &place, paused);
    let (mirror, place) = (None, Some(place.as_str()));
    let switched = match paused {
        true => Ok(()),
        false => agents_switched::resumed(&app, &session, &id, &LetGo { mirror, place }),
    };
    moved(&app, MIRROR, Some(&id));
    crate::plugins::kept::mirrors::waking::noted(&app);
    told.and(switched)
}
