use serde::{Deserialize, Serialize};

use crate::Refusal;
use crate::api::NEXT;
use crate::around::FolderOption;
use crate::contributes::{Command, bad, entry, keyed, title};
use crate::create::{Home, SaidHome, homed};
use crate::icons;
use crate::stands::Stands;

pub const PERMISSION: &str = "ui.trees";
/// Where the words of a note put the name a row brings.
pub const SLOT: &str = "{name}";

const KIND: &str = "trees";
pub(crate) const MOST: usize = if NEXT { 2 } else { 1 };
pub(crate) const MOST_SECTIONS: usize = 12;
pub(crate) const MOST_STATES: usize = 20;
pub(crate) const MOST_NOTES: usize = 10;
pub(crate) const MOST_ACTIONS: usize = 10;
pub(crate) const MOST_OPENS: usize = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(rename_all = "lowercase")]
pub enum Tone {
    Ok,
    Warns,
    Waits,
    Failed,
    Off,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Titled {
    pub id: String,
    pub title: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Section {
    pub id: String,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(
        all(feature = "contract", tisty_flag = "plugin_api_next"),
        schemars(extend("description" = crate::icons::TAKES))
    )]
    pub icon: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Stated {
    pub id: String,
    pub title: String,
    pub tone: Tone,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Action {
    pub id: String,
    pub title: String,
    pub command: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tree {
    pub id: String,
    pub root: Stands,
    #[serde(default)]
    pub sections: Vec<Section>,
    #[serde(default)]
    pub states: Vec<Stated>,
    #[serde(default)]
    pub notes: Vec<Titled>,
    #[serde(default)]
    pub actions: Vec<Action>,
    /// How the folder looks while the plugin keeps it, in place of Tisty's own name, icon and hue.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder: Option<Home>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<String>,
    /// What the page can be asked to open at, by names of the plugin's own.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub opens: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hides: Vec<FolderOption>,
}

#[derive(Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub(crate) struct SaidTree {
    id: String,
    root: String,
    #[serde(default)]
    sections: Vec<Section>,
    #[serde(default)]
    states: Vec<Stated>,
    #[serde(default)]
    notes: Vec<Titled>,
    #[serde(default)]
    actions: Vec<Action>,
    #[serde(default)]
    folder: Option<SaidHome>,
    #[serde(default)]
    page: Option<String>,
    #[serde(default)]
    opens: Vec<String>,
    #[serde(default)]
    hides: Vec<FolderOption>,
}

pub(crate) fn read(said: Vec<SaidTree>, commands: &[Command]) -> Result<Vec<Tree>, Refusal> {
    let trees = keyed(said, KIND, MOST, |one| {
        let root = Stands::named(&one.root)
            .filter(|root| *root != Stands::Type)
            .ok_or_else(|| bad(KIND, &one.id, "its root is not a folder of Tisty's own"))?;
        // A folder of the person's keeps the name, the look and the menu they know it by.
        if root == Stands::Chosen && (one.folder.is_some() || !one.hides.is_empty()) {
            return Err(bad(
                KIND,
                &one.id,
                "it changes the look or the menu of a folder of the person's",
            ));
        }
        let sections = keyed(one.sections, "sections", MOST_SECTIONS, |it| {
            if it.icon.as_deref().is_some_and(|icon| !icons::fits(icon)) {
                return Err(bad("sections", &it.id, "its icon is not one Tisty draws"));
            }
            let title = title(it.title, "sections", &it.id)?;
            Ok((it.id.clone(), Section { title, ..it }))
        })?;
        let states = keyed(one.states, "states", MOST_STATES, |it| {
            let title = title(it.title, "states", &it.id)?;
            Ok((it.id.clone(), Stated { title, ..it }))
        })?;
        let notes = keyed(one.notes, "notes", MOST_NOTES, |it| {
            let title = title(it.title, "notes", &it.id)?;
            if takes_a_name(&title).is_none() {
                return Err(bad(
                    "notes",
                    &it.id,
                    "its title has braces other than one {name}",
                ));
            }
            Ok((it.id.clone(), Titled { id: it.id, title }))
        })?;
        let actions = keyed(one.actions, "actions", MOST_ACTIONS, |it| {
            if !commands.iter().any(|command| command.id == it.command) {
                return Err(bad(
                    "actions",
                    &it.id,
                    "it runs a command the plugin does not declare",
                ));
            }
            let title = title(it.title, "actions", &it.id)?;
            Ok((it.id.clone(), Action { title, ..it }))
        })?;
        let folder = one
            .folder
            .map(|home| homed(home, KIND, &one.id))
            .transpose()?;
        let page = one
            .page
            .map(|page| entry(page, KIND, &one.id))
            .transpose()?;
        if page.is_none() && !one.opens.is_empty() {
            return Err(bad(KIND, &one.id, "it opens at something with no page"));
        }
        let opens = keyed(one.opens, "opens", MOST_OPENS, |id| Ok((id.clone(), id)))?;
        Ok((
            one.id.clone(),
            Tree {
                id: one.id,
                root,
                sections,
                states,
                notes,
                actions,
                folder,
                page,
                opens,
                hides: one.hides,
            },
        ))
    })?;
    for (at, one) in trees.iter().enumerate() {
        if trees[..at].iter().any(|other| other.root == one.root) {
            return Err(bad(KIND, &one.id, "its folder already has a tree"));
        }
    }
    Ok(trees)
}

/// Whether the words of a note leave a place for a name; none when they carry any other brace.
pub(crate) fn takes_a_name(title: &str) -> Option<bool> {
    let around = title.replacen(SLOT, "", 1);
    (!around.contains(['{', '}'])).then_some(around.len() != title.len())
}

#[cfg(test)]
#[path = "trees_test.rs"]
mod tests;
