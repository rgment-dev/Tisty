use serde::{Deserialize, Serialize};

use crate::Refusal;
use crate::around::{DocOption, Panel};
use crate::contributes::{Command, ICONS, bad, entry, keyed, title};
use crate::documents::DocumentType;
use crate::manifest::{Permission, Reach, type_well_formed};
use crate::record::Installed;

pub const OWN: &str = "ui.sheets";
pub const OTHERS: &str = "ui.sheets-others";

const KIND: &str = "sheets";
pub(crate) const MOST: usize = 5;
pub(crate) const MOST_CHOICES: usize = 3;

/// The entry a type has in the sidebar, in the words and the icon of whoever shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Row {
    pub title: String,
    pub icon: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sheet {
    pub kind: String,
    pub entry: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub row: Option<Row>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub menu: Vec<String>,
    #[serde(default, skip_serializing_if = "Panel::is_hidden")]
    pub panel: Panel,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hides: Vec<DocOption>,
}

#[derive(Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub(crate) struct SaidSheet {
    kind: String,
    entry: String,
    #[serde(default)]
    row: Option<Row>,
    #[serde(default)]
    menu: Vec<String>,
    #[serde(default)]
    panel: Panel,
    #[serde(default)]
    hides: Vec<DocOption>,
    // What was made before every plugin drew its whole sheet still says it, and still installs.
    #[serde(default)]
    #[cfg_attr(feature = "contract", schemars(skip))]
    layout: Option<Layout>,
}

#[derive(Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Layout {
    Own,
    Days,
}

pub fn owner_of(kind: &str) -> Option<&str> {
    kind.split_once('/').map(|(owner, _)| owner)
}

pub fn permission_for(plugin: &str, kind: &str) -> &'static str {
    match owner_of(kind) == Some(plugin) {
        true => OWN,
        false => OTHERS,
    }
}

fn asked_for_nothing(
    plugin: &str,
    said: &[SaidSheet],
    permissions: &[Permission],
) -> Option<Refusal> {
    permissions.iter().find_map(|one| {
        let Reach::Type(kind) = &one.reach else {
            return None;
        };
        if ![OWN, OTHERS].contains(&one.rule.id) {
            return None;
        }
        let fits = one.rule.id == permission_for(plugin, kind)
            && said.iter().any(|sheet| sheet.kind == *kind);
        (!fits).then(|| Refusal::Unfitting {
            id: one.rule.id.to_owned(),
            field: "kind",
        })
    })
}

pub(crate) fn read(
    said: Vec<SaidSheet>,
    plugin: &str,
    documents: &[DocumentType],
    permissions: &[Permission],
    commands: &[Command],
) -> Result<Vec<Sheet>, Refusal> {
    if let Some(why) = asked_for_nothing(plugin, &said, permissions) {
        return Err(why);
    }
    let half: Vec<String> = said
        .iter()
        .filter(|one| one.layout == Some(Layout::Days))
        .map(|one| one.kind.clone())
        .collect();
    let read = keyed(said, KIND, MOST, |one| {
        if !type_well_formed(&one.kind) {
            return Err(bad(KIND, &one.kind, "its kind is not the name of a type"));
        }
        let permission = permission_for(plugin, &one.kind);
        let own = documents.iter().find(|other| other.kind == one.kind);
        if permission == OWN && own.is_none() {
            return Err(bad(
                KIND,
                &one.kind,
                "it shows a type the plugin does not declare",
            ));
        }
        let asked = permissions.iter().any(|other| {
            other.rule.id == permission && other.reach == Reach::Type(one.kind.clone())
        });
        if !asked {
            return Err(Refusal::ContributionUnasked {
                kind: KIND,
                permission,
            });
        }
        if one.menu.len() > MOST_CHOICES {
            return Err(bad(KIND, &one.kind, "its menu has more than 3 commands"));
        }
        let known = |id: &String| commands.iter().any(|command| command.id == *id);
        if !one.menu.iter().all(known) {
            return Err(bad(
                KIND,
                &one.kind,
                "its menu names a command the plugin does not declare",
            ));
        }
        let row = one.row.map(|row| row_of(row, &one.kind)).transpose()?;
        Ok((
            one.kind.clone(),
            Sheet {
                entry: entry(one.entry, KIND, &one.kind)?,
                panel: one.panel,
                hides: one.hides,
                kind: one.kind,
                row,
                menu: one.menu,
            },
        ))
    })?;
    // A page made to go over days Tisty drew would hide them, so its type is seen as any other document.
    Ok(read
        .into_iter()
        .filter(|one| !half.contains(&one.kind))
        .collect())
}

fn row_of(said: Row, kind: &str) -> Result<Row, Refusal> {
    if !ICONS.contains(&said.icon.as_str()) {
        return Err(bad(
            KIND,
            kind,
            "the icon of its row is not one Tisty draws",
        ));
    }
    Ok(Row {
        title: title(said.title, KIND, kind)?,
        icon: said.icon,
    })
}

pub fn may_show(record: &Installed, kind: &str) -> bool {
    let wanted = (
        permission_for(&record.id, kind),
        Reach::Type(kind.to_owned()),
    );
    record.granted.iter().any(|grant| {
        (grant.id.as_str(), &grant.reach) == (wanted.0, &wanted.1) && record.within_ceiling(grant)
    })
}

#[cfg(test)]
#[path = "sheets_test.rs"]
mod tests;
