use std::path::Path;
use std::sync::Mutex;

use serde::Serialize;
use serde_json::Value;
use tisty_plugin::bridge::{Method, missing_of};
use tisty_plugin::calls::narrowed::Narrowed;
use tisty_plugin::calls::{Fault, Lacks, Refused};
use tisty_plugin::manifest::Reach;
use tisty_plugin::permission::rule_of;
use tisty_plugin::record::{Grant, Installed};

use crate::plugin_bridge::lacks;
use crate::plugins::kept::approved::Approved;
use crate::plugins::kept::asked::key_of;
use crate::plugins::kept::record::{record_of, recorded};
use crate::viewing::plugin_setup::{self, Changed};
use crate::{Answer, Session, held};

/// What lacks of one permission, and which row of Settings gives it.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Lacking {
    lacks: Lacks,
    which: Option<Which>,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Which {
    key: String,
    id: String,
    reach: Reach,
}

impl Which {
    fn of(grant: &Grant) -> Self {
        Self {
            key: key_of(&grant.id, &grant.reach),
            id: grant.id.clone(),
            reach: grant.reach.clone(),
        }
    }
}

/// Whether the person gave that one of the permissions a method opens with. `permission` is the one the window knows of a
/// method that Rust never sees.
#[tauri::command(async)]
pub fn plugin_lacks_one(
    approved: tauri::State<'_, Approved>,
    id: String,
    method: String,
    permission: Option<String>,
    reach: Value,
) -> Result<Option<Lacking>, Fault> {
    let record = approved.record(&id).ok_or(Refused::Stopped)?;
    lacking(&record, &method, permission.as_deref(), reach)
}

fn lacking(
    record: &Installed,
    method: &str,
    permission: Option<&str>,
    reach: Value,
) -> Result<Option<Lacking>, Fault> {
    let one = serde_json::from_value::<Narrowed>(reach)
        .ok()
        .filter(|one| one.is_one() && record.speaks_next())
        .ok_or_else(|| Fault::invalid("reach"))?;
    let fits = |grant: &Grant| one.fits(&grant.reach);
    let lacks = match Method::named(method) {
        Some(method) => lacks::person_of(record, method, &fits),
        None => {
            let rule = permission.and_then(rule_of).ok_or(Refused::Unknown)?;
            (!lacks::gives(record, rule.id, &fits)).then(|| missing_of(record, rule.id, &fits))
        }
    };
    Ok(lacks.map(|lacks| Lacking {
        lacks,
        which: record
            .off()
            .into_iter()
            .find(|grant| grant.id == lacks.permission && fits(grant))
            .map(Which::of),
    }))
}

/// The person was asked for one that came with an update and said no: from now on it is off for that no, and not because
/// nobody asked. `permission` is its row of Settings, or its id for all of that name.
#[tauri::command(async)]
pub fn plugin_said_no(
    id: String,
    permission: String,
    window: tauri::WebviewWindow,
    session: tauri::State<'_, Mutex<Session>>,
    approved: tauri::State<'_, Approved>,
) -> Answer<()> {
    use tauri::Manager;
    plugin_setup::main_or_its_blocks(&window, &id)?;
    let now = held(&session);
    let Some(record) = refused(&now.paths.plugins(), &id, &permission)? else {
        return Ok(());
    };
    approved.renew(record);
    drop(now);
    plugin_setup::tell(window.app_handle(), window.label(), Changed::of(&id));
    Ok(())
}

fn refused(cache: &Path, id: &str, permission: &str) -> Answer<Option<Installed>> {
    let mut record = record_of(cache, id)?;
    let before = record.stated.unasked.len();
    let asked = |one: &Grant| one.id == permission || key_of(&one.id, &one.reach) == permission;
    record.stated.unasked.retain(|one| !asked(one));
    match record.stated.unasked.len() == before {
        true => Ok(None),
        false => recorded(cache, record).map(Some),
    }
}

#[cfg(test)]
#[path = "one_permission_test.rs"]
mod tests;
