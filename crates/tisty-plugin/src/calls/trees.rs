#[cfg(tisty_flag = "plugin_api_next")]
use std::collections::BTreeMap;
use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use ulid::Ulid;

#[cfg(tisty_flag = "plugin_api_next")]
use super::Id;
#[cfg(any(feature = "contract", tisty_flag = "plugin_api_next"))]
use super::Maybe;
#[cfg(tisty_flag = "plugin_api_next")]
use super::things::Filter;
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
#[cfg(tisty_flag = "plugin_api_next")]
const MOST_BY: usize = 3;
#[cfg(tisty_flag = "plugin_api_next")]
const MOST_NAMED: usize = 100;
#[cfg(all(feature = "contract", not(tisty_flag = "plugin_api_next")))]
const GATHERS: &str = "The name of an agent or a skill, on one line. Over the files of one skill it folds, as a skill does.";
#[cfg(all(feature = "contract", tisty_flag = "plugin_api_next"))]
const GATHERS: &str = "What it gathers, in the plugin's own words, on one line. Over the files kept with one document it folds.";
#[cfg(all(feature = "contract", not(tisty_flag = "plugin_api_next")))]
const AT_ITS_RIGHT: &str =
    "The few words at its right, over the files of one skill: without them, how many files it has.";
#[cfg(all(feature = "contract", tisty_flag = "plugin_api_next"))]
const AT_ITS_RIGHT: &str = "The few words at its right, over the files kept with one document: without them, how many there are.";
/// So many rows of a tree may ask for documents: each is looked for again when one changes.
#[cfg(tisty_flag = "plugin_api_next")]
pub const MOST_ASKED: usize = 50;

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

/// What documents go by, once they meet the filter of a row.
#[cfg(tisty_flag = "plugin_api_next")]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum TreeSort {
    /// As the person has them.
    #[default]
    Order,
    /// By their titles.
    Title,
    /// The last changed first.
    Changed,
    /// The last made first.
    Made,
}

/// The few words at the right of each document of a row.
#[cfg(tisty_flag = "plugin_api_next")]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct TreeNoteOf {
    /// The id of a note of the tree in the manifest.
    pub id: String,
    /// The part or the field that says what goes where the note says {name}: there when it says it, and only then. One that says nothing has no note.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "contract", schemars(with = "Maybe<String>"))]
    pub from: Option<String>,
}

/// The documents that meet a filter, which Tisty looks for again each time one changes, also with every page of the plugin closed. Up to 50 rows of a tree may ask.
#[cfg(tisty_flag = "plugin_api_next")]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct TreeDocs {
    /// Which ones, among those of the folder that the plugin may read. A page of a document is no row, so parent is refused. With head, the one it tells goes before the others of its group.
    #[serde(rename = "where")]
    #[cfg_attr(feature = "contract", schemars(with = "Filter"))]
    pub filter: Value,
    /// The parts or the fields that say what goes together, up to 3. They make one group and not one inside another, called what the last one says. Left out, they go one after another. A document that lacks one is in no group, and goes after the rows as any other. With head, a group of one is only its document.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "contract", schemars(length(max = MOST_BY)))]
    pub by: Vec<String>,
    /// What goes first among what by says. The others go by their names.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "contract", schemars(length(max = MOST_NAMED)))]
    pub first: Vec<String>,
    /// How to say what a part or a field says, by what it says. Left out, as it is said.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub names: BTreeMap<String, String>,
    /// How they go in their group.
    #[serde(default)]
    pub sort: TreeSort,
    /// The part or the field that says how each stands, with the id of a state of the tree in the manifest. Any other word is none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "contract", schemars(with = "Maybe<String>"))]
    pub state: Option<String>,
    /// The few words at the right of each.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "contract", schemars(with = "Maybe<TreeNoteOf>"))]
    pub note: Option<TreeNoteOf>,
    /// One of the icons the manifest may name, in place of the one Tisty gives each.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "contract", schemars(with = "Maybe<String>"))]
    pub icon: Option<String>,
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
                description = GATHERS,
                length(min = 1, max = LONGEST_NAME)
            )
        )]
        name: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(
            feature = "contract",
            schemars(
                with = "Maybe<TreeNote>",
                description = AT_ITS_RIGHT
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
    #[cfg(tisty_flag = "plugin_api_next")]
    #[cfg_attr(
        feature = "contract",
        schemars(extend("x-tisty-since" = "1.1"))
    )]
    Docs(Box<TreeDocs>),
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
            #[cfg(tisty_flag = "plugin_api_next")]
            Self::Docs(_) => &[],
        }
    }

    /// The same row, over what is made of those it holds.
    #[must_use]
    pub fn holding(self, made: impl FnOnce(Vec<Self>) -> Vec<Self>) -> Self {
        match self {
            Self::Section { id, add, rows } => Self::Section {
                id,
                add,
                rows: made(rows),
            },
            Self::Folder { id, rows } => Self::Folder {
                id,
                rows: made(rows),
            },
            Self::Group { name, note, rows } => Self::Group {
                name,
                note,
                rows: made(rows),
            },
            row => row,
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
    // Those that ask for documents by groups draw them one level further in.
    let deep = |one: &Value| one["by"].as_array().is_some_and(|by| !by.is_empty());
    rows.iter()
        .all(|one| !(level == MOST_LEVELS && deep(one)) && counted(&one[ROWS], level + 1, left))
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
    #[cfg(tisty_flag = "plugin_api_next")]
    asked: usize,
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
                #[cfg(tisty_flag = "plugin_api_next")]
                TreeRow::Docs(docs) => {
                    self.asked += 1;
                    self.asked <= MOST_ASKED && docs.fits(tree)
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

#[cfg(tisty_flag = "plugin_api_next")]
impl TreeDocs {
    fn fits(&self, tree: &Tree) -> bool {
        let said = |one: &String| line(one, LONGEST_NAME);
        let noted = |note: &TreeNoteOf| {
            let title = tree.notes.iter().find(|one| one.id == note.id);
            title.is_some_and(|one| {
                note.from.is_some() == takes_a_name(&one.title).unwrap_or_default()
            }) && note.from.iter().all(said)
        };
        serde_json::from_value::<Filter>(self.filter.clone())
            .is_ok_and(|filter| filter.parent.0.is_none())
            && self.by.len() <= MOST_BY
            && self.first.len() <= MOST_NAMED
            && self.names.len() <= MOST_NAMED
            && self.by.iter().chain(&self.first).all(said)
            && self
                .names
                .iter()
                .all(|(value, name)| said(value) && said(name))
            && self.state.iter().all(said)
            && self.note.as_ref().is_none_or(noted)
            && self
                .icon
                .as_deref()
                .is_none_or(|icon| ICONS.contains(&icon))
    }
}

/// What a header says, as a name of a group or a note takes it: one line, with nothing hidden in it.
#[cfg(tisty_flag = "plugin_api_next")]
pub fn as_a_name(said: &str) -> Option<String> {
    let shown: String = said
        .chars()
        .map(|c| {
            if c.is_control() || hidden_or_reordering(c) {
                ' '
            } else {
                c
            }
        })
        .collect();
    let words: Vec<&str> = shown.split_whitespace().collect();
    let cut: String = words.join(" ").chars().take(LONGEST_NAME).collect();
    let name = cut.trim_end();
    (!name.is_empty()).then(|| name.to_owned())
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
    const SUMMARY: &str = "Says which rows a folder of Tisty's own shows in the sidebar.";
    #[cfg(tisty_flag = "plugin_api_next")]
    const SUMMARY: &str = "Says which rows a folder shows in the sidebar: one of Tisty's own, or one the person has the plugin show.";

    #[cfg(not(tisty_flag = "plugin_api_next"))]
    fn given() -> Vec<Example<()>> {
        Vec::new()
    }

    #[cfg(tisty_flag = "plugin_api_next")]
    fn given() -> Vec<Example<()>> {
        vec![Example {
            name: "An invoice under the name of its client, in a folder the person has the plugin show",
            args: json!({
                "tree": "clients",
                "folder": "01JH2Z8Q4W3N7RV5KX0M9TCDEF",
                "rows": [{
                    "kind": "group", "name": "Acme",
                    "rows": [{ "kind": "doc", "id": "2026-01-03-invoice.md" }]
                }]
            }),
            value: (),
        }]
    }

    #[cfg(not(tisty_flag = "plugin_api_next"))]
    const NOWHERE: &str = "The manifest declares no such tree.";
    #[cfg(tisty_flag = "plugin_api_next")]
    const NOWHERE: &str = "The manifest declares no such tree, or the folder is not one the person has the plugin show and it may read.";

    macro_rules! shows {
        ($free:literal) => {
            concat!(
                "Tisty draws them. The words come from the manifest: only ",
                $free,
                " are free. A row that names what the plugin may not read, or what is not under the root, is left out without a word, and a document of the folder that no row names goes at the end, so none is hidden. Tisty keeps the last tree on this computer and shows it when it opens, until the plugin is turned off, removed or updated. One plugin draws a folder at a time: Tisty's own first, and otherwise the first by its id."
            )
        };
    }

    #[cfg(not(tisty_flag = "plugin_api_next"))]
    const SHOWS: &str = shows!("the names of agents and skills");
    #[cfg(tisty_flag = "plugin_api_next")]
    const SHOWS: &str = shows!("the names of its groups and notes");

    #[cfg(not(tisty_flag = "plugin_api_next"))]
    fn shown() -> Vec<Example<()>> {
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

    #[cfg(tisty_flag = "plugin_api_next")]
    fn shown() -> Vec<Example<()>> {
        vec![
            Example {
                name: "A section with a trip that only one computer holds",
                args: json!({
                    "tree": "trips",
                    "rows": [{
                        "kind": "section", "id": "next",
                        "add": { "action": "new-trip" },
                        "rows": [{
                            "kind": "doc", "id": "2026-01-01-lisbon.md",
                            "state": "synced",
                            "note": { "id": "only", "name": "Laptop" }
                        }]
                    }]
                }),
                value: (),
            },
            Example {
                name: "A trip under who goes, and a + that asks with whom",
                args: json!({
                    "tree": "trips",
                    "rows": [{
                        "kind": "section", "id": "past",
                        "add": {
                            "action": "new-trip",
                            "choices": [
                                { "name": "Everyone", "value": "all" },
                                { "name": "Ana", "value": "ana" }
                            ]
                        },
                        "rows": [{ "kind": "group", "name": "Ana", "rows": [{ "kind": "doc", "id": "2026-01-02-porto.md" }] }]
                    }]
                }),
                value: (),
            },
        ]
    }

    impl Described for TreeShow {
        const MAY: &'static [&'static str] = &["ui.commands"];
        const TEXT: Text = Text {
            summary: SUMMARY,
            description: SHOWS,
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
            let mut all = given();
            all.extend(shown());
            all
        }
    }
}

#[cfg(test)]
#[path = "trees_test.rs"]
mod tests;
