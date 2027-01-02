use tisty_plugin::bridge::{Fits, LINKED, Method, holds, missing, missing_of, still};
use tisty_plugin::calls::Refused;
pub use tisty_plugin::calls::{Ask, By, Lacks};
use tisty_plugin::permission::rule_of;
use tisty_plugin::record::Installed;

use crate::platform::{Current, Distros};
use crate::wiring::places::Os;

pub fn person(record: &Installed, method: Method) -> Option<Lacks> {
    person_of(record, method, &|_| true)
}

/// The same, counting only some of what the plugin asks for: its manifest may ask for one permission more than once.
pub fn person_of(record: &Installed, method: Method, fits: Fits<'_>) -> Option<Lacks> {
    if method.is_free() {
        return None;
    }
    let given = |one: &str| gives(record, one, fits);
    let ways = || std::iter::once(method.permission()).chain(method.beside().iter().copied());
    let held = match method {
        Method::LinkedAsk | Method::LinkedCheck => LINKED.iter().any(|one| given(one)),
        _ => ways().any(given),
    };
    let offered = |one: &str| record.off().iter().any(|off| off.id == one && fits(off));
    if held {
        let also = method.also().filter(|one| !holds(record, one))?;
        return Some(missing(record, also));
    }
    let askable = ways().find(|one| offered(one));
    let can = match method {
        Method::LinkedAsk | Method::LinkedCheck => LINKED.iter().any(|one| offered(one)),
        _ => askable.is_some(),
    };
    Some(Lacks {
        by: By::Person,
        permission: askable.unwrap_or(method.permission()),
        ask: match can {
            true => still(record, askable, fits),
            false => Ask::Never,
        },
    })
}

/// The same by the name of a method. `permission` is the one the window knows of a method that Rust never sees.
pub fn of_one(
    record: &Installed,
    method: &str,
    permission: Option<&str>,
    fits: Fits<'_>,
) -> Result<Option<Lacks>, Refused> {
    if let Some(method) = Method::named(method) {
        return Ok(person_of(record, method, fits));
    }
    let rule = permission.and_then(rule_of).ok_or(Refused::Unknown)?;
    Ok((!gives(record, rule.id, fits)).then(|| missing_of(record, rule.id, fits)))
}

/// What a call that needs one more permission than its own says when that one is missing.
pub fn of(record: &Installed, permission: &'static str) -> Refused {
    Refused::Lacks(missing(record, permission))
}

pub fn gives(record: &Installed, permission: &str, fits: Fits<'_>) -> bool {
    let mut all = record.granted.iter().filter(|one| one.id == permission);
    all.any(|one| record.within_ceiling(one) && fits(one))
}

pub fn nowhere(method: Method) -> Option<Lacks> {
    nowhere_on(method, Current::OS)
}

fn nowhere_on(method: Method, os: Os) -> Option<Lacks> {
    (method == Method::PlatformListWsl && os != Os::Windows).then_some(Lacks {
        by: By::Nowhere,
        permission: method.permission(),
        ask: Ask::Never,
    })
}

pub fn taken_back(now: Option<&Installed>, method: Method) -> Refused {
    match now.map(|now| person(now, method)) {
        Some(Some(lacks)) => Refused::Lacks(lacks),
        Some(None) if method.permission().starts_with("linked.") => Refused::Unapproved,
        _ => Refused::Stopped,
    }
}

#[cfg(test)]
#[path = "lacks_testing.rs"]
pub mod testing;
#[cfg(test)]
#[path = "lacks_test.rs"]
mod tests;
