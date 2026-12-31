use std::collections::BTreeMap;

use serde::Serialize;
use tisty_plugin::locale::{self, Locales};
use tisty_plugin::manifest::{Manifest, Permission, Reach};
use tisty_plugin::permission::{Class, Narrowing, is_delicate, rule_of};
use tisty_plugin::record::{Grant, Installed};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Asked {
    pub(crate) key: String,
    id: String,
    required: bool,
    class: &'static str,
    changes_tisty: bool,
    /// Told and given apart, never at install.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    delicate: bool,
    reach: Reach,
    chosen: Option<&'static str>,
    within: Option<String>,
    /// It came with an update, and the person has not been asked for it yet.
    unasked: bool,
    /// Why it asks, in its author's own words; none on what the person already gave it.
    why: Option<String>,
    /// The same by language, where its package says it: the window shows it in the one it speaks.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    whys: BTreeMap<String, String>,
    /// With it a plugin opens the links of texts it writes, and not only those of a document.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    own_links: bool,
}

pub(crate) const fn class_name(class: Class) -> &'static str {
    match class {
        Class::Minimal => "minimal",
        Class::Medium => "medium",
        Class::Risky => "risky",
        Class::Critical => "critical",
    }
}

fn own_links(id: &str, speaks_next: bool) -> bool {
    speaks_next && id == "ui.open"
}

pub(crate) fn chosen_as(id: &str, reach: &Reach) -> Option<&'static str> {
    if matches!(reach, Reach::Diary | Reach::Root(_)) {
        return None;
    }
    match rule_of(id)?.narrowing {
        Narrowing::OptionalList => Some("list"),
        Narrowing::OptionalFolder => Some("folder"),
        Narrowing::Nothing
        | Narrowing::RequiredHosts
        | Narrowing::RequiredAccounts
        | Narrowing::RequiredPrograms
        | Narrowing::RequiredEvent
        | Narrowing::RequiredType => None,
    }
}

// A manifest may ask one permission twice with another reach, so the window names each by both.
pub fn key_of(id: &str, reach: &Reach) -> String {
    format!("{id} {}", serde_json::to_string(reach).unwrap_or_default())
}

pub(crate) fn asked(permission: &Permission, manifest: &Manifest, locales: &Locales) -> Asked {
    let (id, reach) = (permission.rule.id, &permission.reach);
    Asked {
        key: key_of(id, reach),
        id: id.to_owned(),
        required: permission.required,
        class: class_name(permission.rule.class),
        changes_tisty: permission.rule.changes_tisty,
        delicate: is_delicate(id),
        reach: reach.clone(),
        chosen: chosen_as(id, reach),
        within: None,
        unasked: false,
        why: Some(permission.why.clone()),
        whys: locale::whys(locales, id, reach, manifest.asks_once(id)),
        own_links: own_links(id, manifest.speaks_next()),
    }
}

pub(crate) fn granted(grant: &Grant, record: &Installed) -> Asked {
    let rule = rule_of(&grant.id);
    Asked {
        key: key_of(&grant.id, &grant.reach),
        id: grant.id.clone(),
        required: grant.required,
        class: rule.map_or("critical", |rule| class_name(rule.class)),
        changes_tisty: rule.is_some_and(|rule| rule.changes_tisty),
        delicate: is_delicate(&grant.id),
        reach: grant.reach.clone(),
        chosen: chosen_as(&grant.id, &grant.reach),
        within: grant.within.clone(),
        unasked: false,
        why: None,
        whys: BTreeMap::new(),
        own_links: own_links(&grant.id, record.speaks_next()),
    }
}

pub(crate) fn offered(grant: &Grant, record: &Installed, locales: &Locales) -> Asked {
    let stated = &record.stated;
    let once = stated.asks_once(&grant.id);
    Asked {
        unasked: record.is_unasked(grant),
        why: stated.why(grant).map(str::to_owned),
        whys: locale::whys(locales, &grant.id, &grant.reach, once),
        ..granted(grant, record)
    }
}

#[cfg(test)]
#[path = "asked_test.rs"]
mod tests;
