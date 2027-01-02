use serde::{Deserialize, Serialize};

use super::{Call, Change, Few, Id, Maybe, Text};
use crate::bars;
use crate::contributes::{LONGEST_KEY, MOST_VIEWS};
use crate::manifest;
use crate::sheets;

pub const MOST_ITEMS: usize = bars::MOST + MOST_VIEWS + sheets::MOST;
pub const HIGHEST_COUNT: u32 = 9_999;
pub const LONGEST_COUNT_LABEL: usize = 200;
pub const MOST_FOLDERS: usize = 200;
pub const MOST_AT_A_TIME: usize = 20;
pub const A_WHILE_MS: u64 = 10_000;
// A type goes by its plugin, a slash and a name.
const LONGEST_ID: usize = manifest::LONGEST_ID + 1 + LONGEST_KEY;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(
    feature = "contract",
    derive(schemars::JsonSchema),
    schemars(
        description = "Where the plugin declares it: contributes.views, contributes.bars or the row of contributes.sheets."
    )
)]
#[serde(rename_all = "kebab-case")]
pub enum ItemKind {
    View,
    Bar,
    Row,
}

#[derive(Debug, Deserialize)]
#[cfg_attr(
    feature = "contract",
    derive(schemars::JsonSchema),
    schemars(
        description = "What changes of one of the plugin's own entries. What is left out stays as it was."
    )
)]
#[serde(deny_unknown_fields)]
pub struct ItemChange {
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "view for its entry in the sidebar, bar for its option in a menu or its button in a block's window, row for the entry a type of document has in the sidebar."
        )
    )]
    pub kind: ItemKind,
    #[cfg_attr(
        feature = "contract",
        schemars(description = "Its id in the manifest; for a row, the kind of its sheet.")
    )]
    pub id: Text<LONGEST_ID>,
    #[serde(default)]
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "Whether it is out of sight. The person can hide it too, and theirs wins."
        )
    )]
    pub hidden: Maybe<bool>,
    #[serde(default)]
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "Whether the option stays in its place and only says the reason the manifest gives. Only for a bar that declares a reason."
        )
    )]
    pub disabled: Maybe<bool>,
    #[serde(default)]
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "Whether the option is marked as on. Only for a bar. Words with no command show only while they are."
        )
    )]
    pub active: Maybe<bool>,
    #[serde(default)]
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "The number beside it, up to 9,999. 0 or null shows none.",
            range(max = HIGHEST_COUNT)
        )
    )]
    pub count: Change<u32>,
    #[serde(default, rename = "countLabel")]
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "What the number says, on one line, for who rests the pointer on it or hears the entry read: 3 ideas wait to be sorted. Only for a view or a row, and only while it shows a number. null takes it away."
        )
    )]
    pub count_label: Change<Text<LONGEST_COUNT_LABEL>>,
    #[serde(default)]
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "The folders whose menu shows the option, up to 200, in place of those said before; what is below them does not count. None takes it out of all. Only for a bar whose when says folder: told, which shows in none until they are said. One the plugin can no longer read stops showing it by itself.",
            extend("x-tisty-since" = "1.1")
        )
    )]
    pub folders: Maybe<Few<Id, MOST_FOLDERS>>,
}

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct UiSetItems {
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "The entries that change, each named once. All of them change, or none."
        )
    )]
    pub items: Few<ItemChange, MOST_ITEMS>,
}

impl Call for UiSetItems {
    const NAME: &'static str = "ui.setItems";
    type Value = ();
}

#[cfg(feature = "contract")]
mod told {
    use serde_json::json;

    use super::{A_WHILE_MS, MOST_AT_A_TIME, UiSetItems};
    use crate::calls::Refused;
    use crate::calls::contract::{Described, Example, Text, Who};

    impl Described for UiSetItems {
        const MAY: &'static [&'static str] = &["ui.blocks", "ui.commands"];
        const TEXT: Text = Text {
            summary: "Shows, hides, disables, marks or counts the plugin's own entries.",
            description: "Only what its manifest declares, and never the name of an entry nor its reason, which come from the manifest. It lasts while the plugin is on, so a plugin says it again when it starts. What is in a block's window changes from the page of that window and only there: each window has its own.",
            who: Who::Tisty,
            since: "1.0",
            result: "nothing",
            refusals: &[
                (
                    Refused::Denied,
                    "The plugin lacks ui.views for a view, ui.sheets or ui.sheets-others for a row, ui.bars or ui.commands for a bar, or ui.bars or ui.blocks for one in a block's window.",
                ),
                (
                    Refused::Invalid,
                    "An entry is named twice, a count is too high, a view or a row is disabled or marked, a bar is given a countLabel or it takes more than one line, a bar with no reason in the manifest is disabled, words with no command change in anything but active, what is in a block's window changes from another page, or folders are said of anything but a bar that waits for them.",
                ),
                (
                    Refused::Missing,
                    "The manifest declares no such entry, or one of the folders is not there or is out of the reach of the plugin.",
                ),
                (Refused::Busy, "It was called too many times in a while."),
            ],
            limits: &[
                ("callsInAWhile", MOST_AT_A_TIME as u64),
                ("whileMs", A_WHILE_MS),
            ],
        };

        fn examples() -> Vec<Example<()>> {
            vec![
                Example {
                    name: "Three cards wait in the board",
                    args: json!({ "items": [{ "kind": "view", "id": "board", "count": 3 }] }),
                    value: (),
                },
                Example {
                    name: "Two recipes wait to be tried",
                    args: json!({ "items": [{ "kind": "row", "id": "cookbook/recipe", "count": 2, "countLabel": "2 recipes wait to be tried" }] }),
                    value: (),
                },
                Example {
                    name: "An option that cannot be chosen now",
                    args: json!({ "items": [{ "kind": "bar", "id": "send", "disabled": true }] }),
                    value: (),
                },
                Example {
                    name: "An option only in the folders that already have a board",
                    args: json!({ "items": [{ "kind": "bar", "id": "open", "folders": ["01MB1BZ3K6NP6KR21Q57HWWDP2"] }] }),
                    value: (),
                },
            ]
        }
    }
}
