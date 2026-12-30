use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use ulid::Ulid;

#[cfg(tisty_flag = "plugin_api_next")]
use super::Id;
#[cfg(any(feature = "contract", tisty_flag = "plugin_api_next"))]
use super::Maybe;
use super::{Call, Fault, Refused, Text, read};
use crate::contributes::ICONS;
use crate::manifest::hidden_or_reordering;
use crate::trees::{Tree, takes_a_name};

pub const MOST_ROWS: usize = 5_000;
pub const MOST_LEVELS: usize = 6;
pub const MOST_BYTES: usize = 512 * 1024;
pub const MOST_IN_A_SECOND: usize = 4;
const LONGEST_ID: usize = 200;
const LONGEST_KEY: usize = 40;
const LONGEST_NAME: usize = 100;
const LONGEST_VALUE: usize = 100;
const MOST_CHOICES: usize = 30;
const ROWS: &str = "rows";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "contract",
    derive(schemars::JsonSchema),
    schemars(description = "One of the options the + of a section offers.")
)]
#[serde(deny_unknown_fields)]
pub struct TreeChoice {
    #[cfg_attr(
        feature = "contract",
        schemars(description = "What the person reads.", length(min = 1, max = LONGEST_NAME))
    )]
    pub name: String,
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "What the command gets as choice.",
            length(min = 1, max = LONGEST_VALUE)
        )
    )]
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "contract",
    derive(schemars::JsonSchema),
    schemars(description = "The + of a section, which runs one of the plugin's commands.")
)]
#[serde(deny_unknown_fields)]
pub struct TreeAdd {
    #[cfg_attr(
        feature = "contract",
        schemars(description = "The id of an action of the tree in the manifest.")
    )]
    pub action: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "What the menu of the + offers, each value once. With one, the + takes it with no menu.",
            length(max = MOST_CHOICES)
        )
    )]
    pub choices: Vec<TreeChoice>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "contract",
    derive(schemars::JsonSchema),
    schemars(description = "The few words at the right of a document.")
)]
#[serde(deny_unknown_fields)]
pub struct TreeNote {
    #[cfg_attr(
        feature = "contract",
        schemars(description = "The id of a note of the tree in the manifest.")
    )]
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(
        feature = "contract",
        schemars(
            with = "Maybe<String>",
            description = "What goes where the note says {name}: there when it says it, and only then."
        )
    )]
    pub name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "contract",
    derive(schemars::JsonSchema),
    schemars(
        description = "A row of the sidebar, drawn by Tisty: a section, a folder, a group of documents under a name, a document, or an action."
    )
)]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub enum TreeRow {
    Section {
        #[cfg_attr(
            feature = "contract",
            schemars(
                description = "The id of a section of the tree in the manifest, once in each place."
            )
        )]
        id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(
            feature = "contract",
            schemars(with = "Maybe<TreeAdd>", description = "The + beside it.")
        )]
        add: Option<TreeAdd>,
        #[cfg_attr(feature = "contract", schemars(description = "What it holds."))]
        rows: Vec<TreeRow>,
    },
    Folder {
        #[cfg_attr(
            feature = "contract",
            schemars(description = "The id of a folder under the root, once in the whole tree.")
        )]
        id: String,
        #[cfg_attr(
            feature = "contract",
            schemars(
                description = "What it holds. Whatever else is in it goes after, drawn as Tisty would."
            )
        )]
        rows: Vec<TreeRow>,
    },
    Group {
        #[cfg_attr(
            feature = "contract",
            schemars(
                description = "The name of an agent or a skill, on one line. Over the files of one skill it folds, as a skill does.",
                length(min = 1, max = LONGEST_NAME)
            )
        )]
        name: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(
            feature = "contract",
            schemars(
                with = "Maybe<TreeNote>",
                description = "The few words at its right, over the files of one skill: without them, how many files it has."
            )
        )]
        note: Option<TreeNote>,
        #[cfg_attr(feature = "contract", schemars(description = "What goes under it."))]
        rows: Vec<TreeRow>,
    },
    Doc {
        #[cfg_attr(
            feature = "contract",
            schemars(
                description = "The id of a document under the root, once in the whole tree. Its name, its menu and what opens it are Tisty's."
            )
        )]
        id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(
            feature = "contract",
            schemars(
                with = "Maybe<String>",
                description = "The id of a state of the tree in the manifest. Once the document changes, Tisty shows it as not confirmed until the tree is said again."
            )
        )]
        state: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(
            feature = "contract",
            schemars(with = "Maybe<TreeNote>", description = "The few words at its right.")
        )]
        note: Option<TreeNote>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(
            feature = "contract",
            schemars(
                with = "Maybe<String>",
                description = "One of the icons the manifest may name, in place of the one Tisty gives it."
            )
        )]
        icon: Option<String>,
    },
    Action {
        #[cfg_attr(
            feature = "contract",
            schemars(
                description = "The id of an action of the tree in the manifest. The row says its title and runs its command. It shows only while the plugin has ui.commands."
            )
        )]
        id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(
            feature = "contract",
            schemars(
                with = "Maybe<String>",
                description = "The id of a state of the tree in the manifest."
            )
        )]
        state: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(
            feature = "contract",
            schemars(with = "Maybe<TreeNote>", description = "The few words at its right.")
        )]
        note: Option<TreeNote>,
    },
}

impl TreeRow {
    pub fn rows(&self) -> &[Self] {
        match self {
            Self::Section { rows, .. } | Self::Folder { rows, .. } | Self::Group { rows, .. } => {
                rows
            }
            Self::Doc { .. } | Self::Action { .. } => &[],
        }
    }
}

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct TreeShow {
    #[cfg_attr(
        feature = "contract",
        schemars(description = "The id of the tree in the manifest.")
    )]
    pub tree: Text<LONGEST_KEY>,
    #[cfg(tisty_flag = "plugin_api_next")]
    #[serde(default)]
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "The id of the folder the rows go in, for a tree whose root is chosen, and only for one: a folder the person has the plugin show, and that it may read.",
            extend("x-tisty-since" = "1.1")
        )
    )]
    pub folder: Maybe<Id>,
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "The whole tree, every time: what the last call said and this one does not is gone."
        )
    )]
    pub rows: Vec<TreeRow>,
}

impl Call for TreeShow {
    const NAME: &'static str = "tree.show";
    type Value = ();
}

impl TreeShow {
    /// The folder it names, for a tree of the folders the person gives the plugin.
    #[cfg(tisty_flag = "plugin_api_next")]
    pub fn folder(&self) -> Option<Ulid> {
        self.folder.0.as_ref().map(|id| id.0)
    }

    #[cfg(not(tisty_flag = "plugin_api_next"))]
    pub const fn folder(&self) -> Option<Ulid> {
        None
    }

    /// Weighed before it is read, so what is too large costs nothing more.
    pub fn read(args: &Value) -> Result<Self, Fault> {
        if !weighs(&args[ROWS]) {
            return Err(Refused::TooBig.into());
        }
        read::<Self>(args)
    }
}

fn weighs(rows: &Value) -> bool {
    let mut left = MOST_ROWS;
    counted(rows, 1, &mut left)
        && serde_json::to_vec(rows).is_ok_and(|bytes| bytes.len() <= MOST_BYTES)
}

fn counted(rows: &Value, level: usize, left: &mut usize) -> bool {
    let Some(rows) = rows.as_array().filter(|rows| !rows.is_empty()) else {
        return true;
    };
    if level > MOST_LEVELS || rows.len() > *left {
        return false;
    }
    *left -= rows.len();
    rows.iter().all(|one| counted(&one[ROWS], level + 1, left))
}

pub fn line(said: &str, longest: usize) -> bool {
    !said.trim().is_empty()
        && said.trim() == said
        && said.chars().count() <= longest
        && !said
            .chars()
            .any(|c| c.is_control() || hidden_or_reordering(c))
}

/// Whether the rows say only what the manifest declares, each thing in one place.
pub fn fits(tree: &Tree, rows: &[TreeRow]) -> Result<(), Fault> {
    let mut seen = Seen::default();
    match seen.fit(tree, rows) {
        true => Ok(()),
        false => Err(Fault::invalid(ROWS)),
    }
}

#[derive(Default)]
struct Seen {
    docs: BTreeSet<String>,
    folders: BTreeSet<String>,
}

impl Seen {
    fn fit(&mut self, tree: &Tree, rows: &[TreeRow]) -> bool {
        let mut sections = BTreeSet::new();
        let mut actions = BTreeSet::new();
        let stated = |id: &String| tree.states.iter().any(|one| one.id == *id);
        rows.iter().all(|row| {
            let own = match row {
                TreeRow::Section { id, add, .. } => {
                    tree.sections.iter().any(|one| one.id == *id)
                        && sections.insert(id.as_str())
                        && add.as_ref().is_none_or(|add| adds(tree, add))
                }
                TreeRow::Folder { id, .. } => {
                    id.len() <= LONGEST_ID && self.folders.insert(id.clone())
                }
                TreeRow::Group { name, note, .. } => {
                    line(name, LONGEST_NAME) && note.as_ref().is_none_or(|note| noted(tree, note))
                }
                TreeRow::Doc {
                    id,
                    state,
                    note,
                    icon,
                } => {
                    id.len() <= LONGEST_ID
                        && self.docs.insert(id.clone())
                        && state.as_ref().is_none_or(stated)
                        && note.as_ref().is_none_or(|note| noted(tree, note))
                        && icon.as_deref().is_none_or(|icon| ICONS.contains(&icon))
                }
                TreeRow::Action { id, state, note } => {
                    tree.actions.iter().any(|one| one.id == *id)
                        && actions.insert(id.as_str())
                        && state.as_ref().is_none_or(stated)
                        && note.as_ref().is_none_or(|note| noted(tree, note))
                }
            };
            own && self.fit(tree, row.rows())
        })
    }
}

fn adds(tree: &Tree, add: &TreeAdd) -> bool {
    let mut values = BTreeSet::new();
    tree.actions.iter().any(|one| one.id == add.action)
        && add.choices.len() <= MOST_CHOICES
        && add.choices.iter().all(|one| {
            line(&one.name, LONGEST_NAME)
                && line(&one.value, LONGEST_VALUE)
                && values.insert(one.value.as_str())
        })
}

fn noted(tree: &Tree, note: &TreeNote) -> bool {
    let Some(said) = tree.notes.iter().find(|one| one.id == note.id) else {
        return false;
    };
    note.name.is_some() == takes_a_name(&said.title).unwrap_or_default()
        && note
            .name
            .as_deref()
            .is_none_or(|name| line(name, LONGEST_NAME))
}

#[cfg(feature = "contract")]
mod told {
    use serde_json::json;

    use super::{MOST_BYTES, MOST_IN_A_SECOND, MOST_LEVELS, MOST_ROWS, TreeShow};
    use crate::calls::Refused;
    use crate::calls::contract::{Described, Example, Text, Who};

    #[cfg(not(tisty_flag = "plugin_api_next"))]
    const NOWHERE: &str = "The manifest declares no such tree.";
    #[cfg(tisty_flag = "plugin_api_next")]
    const NOWHERE: &str = "The manifest declares no such tree, or the folder is not one the person has the plugin show and it may read.";

    impl Described for TreeShow {
        const MAY: &'static [&'static str] = &["ui.commands"];
        const TEXT: Text = Text {
            summary: "Says which rows a folder of Tisty's own shows in the sidebar.",
            description: "Tisty draws them. The words come from the manifest: only the names of agents and skills are free. A row that names what the plugin may not read, or what is not under the root, is left out without a word, and a document of the folder that no row names goes at the end, so none is hidden. Tisty keeps the last tree on this computer and shows it when it opens, until the plugin is turned off, removed or updated. One plugin draws a folder at a time: Tisty's own first, and otherwise the first by its id.",
            who: Who::Tisty,
            since: "1.0",
            result: "nothing",
            refusals: &[
                (Refused::Denied, "The plugin lacks the permission."),
                (Refused::Missing, NOWHERE),
                (
                    Refused::Invalid,
                    "A row names what the manifest does not declare, a document or a folder comes twice, an action row comes twice in one place, or a name does not fit on one line.",
                ),
                (
                    Refused::TooBig,
                    "It has too many rows or levels, or weighs too much.",
                ),
                (Refused::Busy, "It was called too many times in a second."),
            ],
            limits: &[
                ("rows", MOST_ROWS as u64),
                ("levels", MOST_LEVELS as u64),
                ("bytes", MOST_BYTES as u64),
                ("callsInAWhile", MOST_IN_A_SECOND as u64),
                ("whileMs", 1_000),
            ],
        };

        fn examples() -> Vec<Example<()>> {
            vec![
                Example {
                    name: "A section with a skill only Claude reads",
                    args: json!({
                        "tree": "agents",
                        "rows": [{
                            "kind": "section", "id": "skills",
                            "add": { "action": "new-skill" },
                            "rows": [{
                                "kind": "doc", "id": "2026-01-01-review.md",
                                "state": "synced",
                                "note": { "id": "only", "name": "Claude" }
                            }]
                        }]
                    }),
                    value: (),
                },
                Example {
                    name: "A rule under the name of its agent, and a + that asks for whom",
                    args: json!({
                        "tree": "agents",
                        "rows": [{
                            "kind": "section", "id": "rules",
                            "add": {
                                "action": "new-rule",
                                "choices": [
                                    { "name": "All agents", "value": "global" },
                                    { "name": "Claude", "value": "claude" }
                                ]
                            },
                            "rows": [{ "kind": "group", "name": "Claude", "rows": [{ "kind": "doc", "id": "2026-01-02-tests.md" }] }]
                        }]
                    }),
                    value: (),
                },
            ]
        }
    }
}

#[cfg(test)]
#[path = "trees_test.rs"]
mod tests;
