use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::Refusal;
use crate::calls::things::Filter;
use crate::contributes::{Command, bad, key_well_formed, keyed, title};
use crate::documents::DocumentType;
use crate::icons;
use crate::manifest::Permission;

const KIND: &str = "bars";
pub const MOST: usize = 20;
pub(crate) const MOST_TYPES: usize = 10;
pub(crate) const MOST_BUTTONS: usize = 3;
/// Where a title of a block's window says the name of the document, which Tisty writes and the plugin never learns.
const DOCUMENT: &str = "{document}";
/// Where a title of the menu of a folder says its name, or that of the assistant it is of when it waits for one. Tisty writes it and the plugin never learns it.
const NAME: &str = "{name}";
const OF_TISTY: [&str; 3] = ["doc", "diary", "ideas"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(rename_all = "lowercase")]
pub enum Bar {
    Doc,
    Task,
    Folder,
    List,
    View,
    Block,
}

/// Which folders of AGENTS an option is for: the folder itself, or those of an assistant in this computer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(rename_all = "lowercase")]
pub enum OfAgents {
    Root,
    Assistant,
}

/// Which folders an option is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(rename_all = "lowercase")]
pub enum OfFolders {
    /// Those the person has the plugin show, with what is in them and below.
    Chosen,
    /// Those in no other folder.
    Root,
    /// Those the plugin last named for the option with ui.setItems, and not what is below them.
    Told,
}

/// How what the plugin keeps in step with files stands on this computer: the document, or all that is in the folder and
/// below. What has no place the person gives here stands no way at all.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(rename_all = "lowercase")]
pub enum OfMirrors {
    /// Some of it is not paused.
    Kept,
    /// All of it is paused.
    Paused,
}

/// What must hold for an option to show, judged by Tisty without asking the plugin.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "contract", schemars(deny_unknown_fields))]
pub struct When {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub kinds: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub locked: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub archived: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agents: Option<OfAgents>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub syncs: Option<bool>,
    /// What the document has to be and to say. It names no folder and no document, which are the person's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(
        feature = "contract",
        schemars(with = "Option<Filter>", extend("x-tisty-since" = "1.1"))
    )]
    pub filter: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "contract", schemars(extend("x-tisty-since" = "1.1")))]
    pub folder: Option<OfFolders>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "contract", schemars(extend("x-tisty-since" = "1.1")))]
    pub mirror: Option<OfMirrors>,
}

impl When {
    /// Whether it waits for what the window does not know by itself.
    pub fn looks(&self) -> bool {
        self.filter.is_some() || self.folder.is_some() || self.mirror.is_some()
    }

    fn of_assistant(&self) -> bool {
        self.agents == Some(OfAgents::Assistant)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BarItem {
    pub id: String,
    pub title: String,
    #[serde(rename = "where")]
    pub at: Bar,
    /// Without it, in a block's window, it is words that show while the plugin has them active.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
    /// The button opens a menu the page of the window draws, right under it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub menu: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub when: Option<When>,
    /// What the option says while the plugin has it disabled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

#[derive(Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub(crate) struct SaidBar {
    id: String,
    title: String,
    #[serde(rename = "where")]
    at: Bar,
    #[serde(default)]
    command: Option<String>,
    #[serde(default)]
    menu: bool,
    #[serde(default)]
    #[cfg_attr(feature = "contract", schemars(extend("description" = crate::icons::TAKES)))]
    icon: Option<String>,
    #[serde(default)]
    #[cfg_attr(feature = "contract", schemars(with = "Option<When>"))]
    when: Option<Map<String, Value>>,
    #[serde(default)]
    reason: Option<String>,
}

pub(crate) fn read(
    said: Vec<SaidBar>,
    commands: &[Command],
    plugin: &str,
) -> Result<Vec<BarItem>, Refusal> {
    let buttons = |one: &&SaidBar| one.at == Bar::Block && one.command.is_some();
    if let Some(past) = said.iter().filter(buttons).nth(MOST_BUTTONS) {
        return Err(bad(KIND, &past.id, "a block's window takes 3 buttons"));
    }
    keyed(said, KIND, MOST, |one| {
        let wrong = |why| bad(KIND, &one.id, why);
        runs(&one, commands).map_err(wrong)?;
        if one.icon.as_deref().is_some_and(|icon| !icons::fits(icon)) {
            return Err(wrong("its icon is not one Tisty draws"));
        }
        let when = one
            .when
            .as_ref()
            .map(|said| when(said, one.at, plugin))
            .transpose()
            .map_err(wrong)?;
        if !marked(&one.title, one.at) {
            return Err(wrong(
                "its title takes {document} once in a block's window, {name} once in the menu of a folder, and no other braces",
            ));
        }
        let reason = one
            .reason
            .map(|said| title(said, KIND, &one.id))
            .transpose()?;
        Ok((
            one.id.clone(),
            BarItem {
                title: title(one.title, KIND, &one.id)?,
                id: one.id,
                at: one.at,
                command: one.command,
                menu: one.menu,
                icon: one.icon,
                when,
                reason,
            },
        ))
    })
}

fn runs(one: &SaidBar, commands: &[Command]) -> Result<(), &'static str> {
    let Some(command) = &one.command else {
        let plain = !one.menu && one.reason.is_none() && one.icon.is_none();
        return match one.at {
            Bar::Block if plain => Ok(()),
            Bar::Block => Err("words with no command take no menu, icon or reason"),
            _ => Err("it runs no command"),
        };
    };
    if one.at == Bar::Block {
        return match (key_well_formed(command), &one.icon) {
            (false, _) => Err("its command is not lowercase letters, digits and dashes"),
            (_, Some(_)) => Err("a button of a block's window takes no icon"),
            _ => Ok(()),
        };
    }
    if one.menu {
        return Err("only a button of a block's window opens a menu");
    }
    let declared = commands.iter().any(|known| known.id == *command);
    declared
        .then_some(())
        .ok_or("it runs a command the plugin does not declare")
}

/// Whether what a title says between braces is what Tisty fills in there.
pub(crate) fn marked(title: &str, at: Bar) -> bool {
    let slot = match at {
        Bar::Block => Some(DOCUMENT),
        Bar::Folder => Some(NAME),
        _ => None,
    };
    let rest = slot.map_or_else(|| title.to_owned(), |slot| title.replacen(slot, "", 1));
    !rest.contains(['{', '}'])
}

/// Whether a title says the name of any folder, and not that of an assistant alone.
pub(crate) fn names_its_folder(title: &str, at: Bar, when: Option<&When>) -> bool {
    at == Bar::Folder && title.contains(NAME) && !when.is_some_and(When::of_assistant)
}

fn when(said: &Map<String, Value>, at: Bar, plugin: &str) -> Result<When, &'static str> {
    if said.is_empty() {
        return Err("its `when` names no condition");
    }
    let mut when = When::default();
    for (name, value) in said {
        let goes = match name.as_str() {
            "kinds" | "locked" => at == Bar::Doc,
            "archived" => matches!(at, Bar::Doc | Bar::Folder | Bar::List),
            "agents" | "syncs" => at == Bar::Folder,
            "filter" => at == Bar::Doc,
            "folder" | "mirror" => matches!(at, Bar::Doc | Bar::Folder),
            _ => return Err("its `when` names a condition Tisty does not know"),
        };
        if !goes {
            return Err("its `when` names a condition that place does not have");
        }
        let yes_or_no = || {
            value
                .as_bool()
                .ok_or("its `when` takes true or false for locked, archived and syncs")
        };
        match name.as_str() {
            "kinds" => when.kinds = kinds(value, plugin)?,
            "locked" => when.locked = Some(yes_or_no()?),
            "syncs" => when.syncs = Some(yes_or_no()?),
            "filter" => when.filter = Some(filter(value)?),
            "folder" => {
                when.folder = Some(match value.as_str() {
                    Some("chosen") => OfFolders::Chosen,
                    Some("root") if at == Bar::Folder => OfFolders::Root,
                    Some("told") if at == Bar::Folder => OfFolders::Told,
                    _ => {
                        return Err(
                            "its `when` takes chosen for folder, and root or told in the menu of one",
                        );
                    }
                });
            }
            "mirror" => {
                when.mirror = Some(match value.as_str() {
                    Some("kept") => OfMirrors::Kept,
                    Some("paused") => OfMirrors::Paused,
                    _ => return Err("its `when` takes kept or paused for mirror"),
                });
            }
            "agents" => {
                when.agents = Some(match value.as_str() {
                    Some("root") => OfAgents::Root,
                    Some("assistant") => OfAgents::Assistant,
                    _ => return Err("its `when` takes root or assistant for agents"),
                });
            }
            _ => when.archived = Some(yes_or_no()?),
        }
    }
    if when.syncs.is_some() && when.agents.is_none() {
        return Err("its `when` takes syncs only beside agents");
    }
    Ok(when)
}

// Which one goes first in a group means nothing for one document alone.
fn filter(said: &Value) -> Result<Value, &'static str> {
    let read = serde_json::from_value::<Filter>(said.clone());
    let fits =
        |one: &Filter| one.folder.0.is_none() && one.parent.0.is_none() && one.head.0.is_none();
    match said.as_object().is_some_and(|all| !all.is_empty()) && read.as_ref().is_ok_and(fits) {
        true => Ok(said.clone()),
        false => {
            Err("its `when` takes a filter that says something, with no folder, parent or head")
        }
    }
}

fn kinds(said: &Value, plugin: &str) -> Result<Vec<String>, &'static str> {
    const WHY: &str = "its `when` takes 1 to 10 kinds: doc, diary, ideas or the plugin's own";
    let own = |kind: &str| {
        kind.split_once('/')
            .is_some_and(|(owner, name)| owner == plugin && key_well_formed(name))
    };
    let all: Vec<String> = said
        .as_array()
        .into_iter()
        .flatten()
        .map(|one| one.as_str().map(str::to_owned))
        .collect::<Option<_>>()
        .ok_or(WHY)?;
    let fits = (1..=MOST_TYPES).contains(&all.len())
        && all
            .iter()
            .all(|kind| OF_TISTY.contains(&kind.as_str()) || own(kind));
    if fits { Ok(all) } else { Err(WHY) }
}

/// The first option that waits for a mirror in a plugin that may keep none.
pub(crate) fn unmirrored<'a>(bars: &'a [BarItem], asked: &[Permission]) -> Option<&'a str> {
    let keeps = |one: &Permission| ["mirror.out", "mirror.in"].contains(&one.rule.id);
    let waits = |one: &&BarItem| one.when.as_ref().is_some_and(|when| when.mirror.is_some());
    let bar = bars.iter().find(waits).filter(|_| !asked.iter().any(keeps));
    bar.map(|one| one.id.as_str())
}

/// The first option that waits for a type of the plugin its manifest never declares.
pub(crate) fn typeless<'a>(bars: &'a [BarItem], documents: &[DocumentType]) -> Option<&'a str> {
    let declared = |kind: &String| {
        OF_TISTY.contains(&kind.as_str()) || documents.iter().any(|one| one.kind == *kind)
    };
    bars.iter()
        .find(|one| {
            one.when
                .as_ref()
                .is_some_and(|when| !when.kinds.iter().all(declared))
        })
        .map(|one| one.id.as_str())
}

#[cfg(test)]
#[path = "bars_test.rs"]
mod tests;
