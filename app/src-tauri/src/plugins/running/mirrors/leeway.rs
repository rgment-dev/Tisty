//! How much a mirror asks the person on this computer, and whose words go in it without asking. Only the person says it,
//! from Settings: no plugin reaches this.

use std::collections::BTreeSet;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use tisty_core::api::syncing::mirror::{Asking, Book, Grant, Union, named as mirror_of, signed};
use tisty_core::event::Whose;
use tisty_core::model::Hand;
use tisty_plugin::record::Installed;
use tisty_plugin::watching::MIRROR;

use crate::plugins::kept::from_window::{self, record_of};
use crate::plugins::kept::mirrors::list::Looked;
use crate::plugins::kept::synced::whose;
use crate::plugins::kept::watches::moved;
use crate::{Answer, Refusal, Session};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Leeway {
    /// Nothing for one that asks in one of its two ways alone, while the person chooses no other.
    pub asking: Option<Asking>,
    pub offers: &'static [Asking],
    pub lets: Vec<Let>,
    /// Its plugin asks that what comes from another computer waits here, however much the rest does.
    pub elsewhere: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Let {
    pub what: Whom,
    pub on: bool,
}

/// Whose words may go without asking. Each is let out apart, and those of anybody else always wait.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Whom {
    /// The person's, typed in a sheet of the plugin.
    Sheet,
    /// The plugin's own.
    Plugin,
    /// What came in from one folder of this very mirror, to go on to its others.
    Mirror,
}

impl Whom {
    fn hands(self, by: &Whose, key: &str, union: &Union) -> BTreeSet<Hand> {
        let sign = |place: &str| Hand::Mirror(signed(&mirror_of(by, key), place));
        match self {
            Self::Sheet => [Hand::Sheet(by.plugin.clone())].into(),
            Self::Plugin => [Hand::Plugin(by.plugin.clone())].into(),
            Self::Mirror => union.to.iter().map(|one| sign(&one.place)).collect(),
        }
    }
}

fn loosened(union: &Union) -> Vec<Whom> {
    let places: BTreeSet<&str> = union.to.iter().map(|one| one.place.as_str()).collect();
    let mut all = Vec::new();
    if union.ways.out {
        if union.picks() {
            all.push(Whom::Sheet);
        }
        all.push(Whom::Plugin);
        if union.ways.back && places.len() > 1 {
            all.push(Whom::Mirror);
        }
    }
    all
}

pub(super) fn of(by: &Whose, key: &str, union: &Union, grant: &Grant) -> Leeway {
    let lets = loosened(union).into_iter().map(|what| Let {
        what,
        on: what.hands(by, key, union).is_subset(&grant.hands),
    });
    Leeway {
        asking: grant.asking.or_else(|| Asking::of(union)),
        offers: Asking::offered(union),
        lets: lets.collect(),
        elsewhere: union.elsewhere && union.ways.out,
    }
}

/// The person's word over their yes to it. Without one there is nothing to loosen nor to tighten.
fn said(
    session: &Mutex<Session>,
    record: &Installed,
    key: &str,
    how: impl FnOnce(&mut Grant, &Whose, &Union) -> bool,
) -> Answer<()> {
    let unwritable = || Refusal::of("unwritable");
    crate::session::caught_up(session).map_err(|_| unwritable())?;
    let looked = Looked::of(session);
    let by = whose(record);
    let mut all = looked.state.mirrors();
    let set = all.find(|one| *one.whose == by && one.key == key);
    let set = set.ok_or_else(|| Refusal::of("gone"))?;
    let machine = looked.machine().ok_or_else(unwritable)?;
    let done = Book::change(&looked.home(), machine, |book| {
        let union = set.union.as_ref()?;
        let mut grant = book.granted(&set.name(), &set.print())?.clone();
        how(&mut grant, &by, union).then(|| book.grant(&set.name(), Some(grant)))
    });
    done.map_err(|_| unwritable())?
        .ok_or_else(|| Refusal::of("gone"))
}

pub(super) fn asks(
    session: &Mutex<Session>,
    record: &Installed,
    key: &str,
    asking: Asking,
) -> Answer<()> {
    said(session, record, key, |grant, _, union| {
        grant.asking = Some(asking);
        Asking::offered(union).contains(&asking)
    })
}

pub(super) fn lets(
    session: &Mutex<Session>,
    record: &Installed,
    key: &str,
    (what, on): (Whom, bool),
) -> Answer<()> {
    said(session, record, key, |grant, by, union| {
        let hands = what.hands(by, key, union);
        match on {
            true => grant.hands.extend(hands),
            false => grant.hands.retain(|one| !hands.contains(one)),
        }
        loosened(union).contains(&what)
    })
}

fn told(app: &tauri::AppHandle, id: &str) {
    moved(app, MIRROR, Some(id));
    crate::plugins::kept::mirrors::waking::noted(app);
}

#[tauri::command(async)]
pub fn plugin_mirror_asks(
    window: tauri::WebviewWindow,
    app: tauri::AppHandle,
    id: String,
    mirror: String,
    asking: Asking,
    session: tauri::State<'_, Mutex<Session>>,
) -> Answer<()> {
    from_window::main_or_its_own(&window, &id)?;
    asks(&session, &record_of(&session, &id)?, &mirror, asking)?;
    told(&app, &id);
    Ok(())
}

#[tauri::command(async)]
pub fn plugin_mirror_lets(
    window: tauri::WebviewWindow,
    app: tauri::AppHandle,
    id: String,
    mirror: String,
    what: Whom,
    on: bool,
    session: tauri::State<'_, Mutex<Session>>,
) -> Answer<()> {
    from_window::main_or_its_own(&window, &id)?;
    lets(&session, &record_of(&session, &id)?, &mirror, (what, on))?;
    told(&app, &id);
    Ok(())
}

#[cfg(test)]
#[path = "leeway_test.rs"]
mod tests;
