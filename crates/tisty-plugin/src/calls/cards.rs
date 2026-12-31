use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::json;

use super::contract::{Described, Example, Text, Who};
use super::{Call, Refused};
#[cfg(tisty_flag = "plugin_api_next")]
use super::{Maybe, files::LONGEST_PLACE as LONGEST_PLACE_NAMED, held};
use crate::cards::TALLEST;

const TOLD_WITHIN_MS: u64 = 2_000;
const LONGEST_PLACE: usize = 1_024;
#[cfg(tisty_flag = "plugin_api_next")]
const ITS_PLACE: &str = "With the kind place, and only with it: the place, as places.list names it. Then path is the file or the folder in it, by its path from the place, with /, or a dot for the place itself. The plugin has to be allowed to read there, or to bring in from there: one that may not is told the same as when nothing is there.";

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CardResize {
    #[schemars(
        description = "How tall what the card says is, in pixels. With 0 it takes no room, as when it has nothing to say."
    )]
    pub height: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[schemars(description = "What a card points at.")]
#[serde(rename_all = "kebab-case")]
pub enum CardThing {
    #[schemars(
        description = "One place of a document of Agents, by the path agents.get tells it in."
    )]
    AgentPlace,
    #[cfg(tisty_flag = "plugin_api_next")]
    #[schemars(description = "What is in a place outside Tisty the person chose for the plugin.")]
    Place,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CardOpenMenu {
    #[schemars(description = "What the menu is of.")]
    pub kind: CardThing,
    #[schemars(
        description = "The place of the document the menu is of, as agents.get tells it in path.",
        length(min = 1, max = LONGEST_PLACE)
    )]
    pub path: String,
    #[schemars(
        description = "How far from the left of the page it opens, in pixels, such as where the button pressed is."
    )]
    pub x: f64,
    #[schemars(description = "How far from the top of the page it opens, in pixels.")]
    pub y: f64,
    #[cfg(tisty_flag = "plugin_api_next")]
    #[serde(default)]
    #[schemars(extend("x-tisty-since" = "1.1"), description = ITS_PLACE)]
    pub place: Maybe<held::Text<LONGEST_PLACE_NAMED>>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CardCopyPath {
    #[schemars(description = "What the path is of.")]
    pub kind: CardThing,
    #[schemars(
        description = "The place of the document whose path is copied, as agents.get tells it in path.",
        length(min = 1, max = LONGEST_PLACE)
    )]
    pub path: String,
    #[cfg(tisty_flag = "plugin_api_next")]
    #[serde(default)]
    #[schemars(extend("x-tisty-since" = "1.1"), description = ITS_PLACE)]
    pub place: Maybe<held::Text<LONGEST_PLACE_NAMED>>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CardSetEditing {
    #[schemars(description = "Whether the person writes in the document, or only reads it.")]
    pub on: bool,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct CardChanged {
    #[schemars(description = "The id of the document the card is over.")]
    pub doc: String,
    #[schemars(
        description = "Whether the document is locked or archived, so nothing the card asks to write will be."
    )]
    pub locked: bool,
    #[schemars(description = "Whether the person is writing in it now.")]
    pub editing: bool,
    #[serde(default)]
    #[schemars(
        description = "Whether Tisty drew rows of its own right above the card, in a box left open below. The card closes that box: its first box goes with no gap above, nor round corners at its top. Left out, there are none."
    )]
    pub rows_above: bool,
}

impl Call for CardResize {
    const NAME: &'static str = "card.resize";
    type Value = ();
}

impl Call for CardOpenMenu {
    const NAME: &'static str = "card.openMenu";
    type Value = ();
}

impl Call for CardCopyPath {
    const NAME: &'static str = "card.copyPath";
    type Value = ();
}

impl Call for CardSetEditing {
    const NAME: &'static str = "card.setEditing";
    type Value = ();
}

impl Call for CardChanged {
    const NAME: &'static str = "card.changed";
    type Value = ();
}

impl Described for CardResize {
    const TEXT: Text = Text {
        summary: "Says how tall the plugin's card over a document is.",
        description: "Say it once the card is drawn and after each card.changed. A page with no height is one the browser slows down, so measure it there and then, not when it is told of a new size. Tisty keeps the height for each document and opens it so the next time.",
        who: Who::Window,
        since: "1.0",
        result: "nothing",
        refusals: &[
            (
                Refused::Denied,
                "The plugin may not show a card, or this page is not one.",
            ),
            (Refused::Invalid, "The height is not a number."),
        ],
        limits: &[("heightMost", TALLEST)],
    };

    fn examples() -> Vec<Example<()>> {
        vec![
            Example {
                name: "Three lines",
                args: json!({ "height": 96 }),
                value: (),
            },
            Example {
                name: "Nothing to say of this one",
                args: json!({ "height": 0 }),
                value: (),
            },
        ]
    }
}

#[cfg(not(tisty_flag = "plugin_api_next"))]
const MENU: &str = "Opens Tisty's own menu of one place of the document, to pause or resume it.";
#[cfg(tisty_flag = "plugin_api_next")]
const MENU: &str = "Opens Tisty's own menu of one place: of the document, to pause or resume it, or of the plugin, to copy its path, show it in its folder or pause what its mirrors take there.";

impl Described for CardOpenMenu {
    const TEXT: Text = Text {
        summary: MENU,
        description: "It opens once for a click or a key in the card, within a second, and never out of the card. Tisty draws it, names the place and does what the person chooses. It answers the same whatever they choose, or if there is nothing to choose there.",
        who: Who::Window,
        since: "1.0",
        result: "nothing",
        refusals: &[
            (
                Refused::Denied,
                "The plugin may not show a card, or no click or key of the person is behind the call.",
            ),
            (Refused::Missing, "The document has no such place."),
            (
                Refused::Invalid,
                "The kind is not one of these, path is not a text, or x or y is not a number.",
            ),
            #[cfg(tisty_flag = "plugin_api_next")]
            (Refused::Failed, "Tisty could not look in that place."),
        ],
        limits: &[],
    };

    fn examples() -> Vec<Example<()>> {
        vec![Example {
            name: "The button of a folder was pressed",
            args: json!({ "kind": "agent-place", "path": "{home}/.claude/skills/review/SKILL.md", "x": 640, "y": 58 }),
            value: (),
        }]
    }
}

impl Described for CardCopyPath {
    const ALSO: &'static [&'static str] = &["ui.copy"];
    const TEXT: Text = Text {
        summary: "Copies the whole path of one place of the document, for the person to open it.",
        description: "Once for a click or a key in the card, within a second, and never out of the card. Tisty puts the person's own folder where the plugin sees {home}, and the plugin never receives the whole path.",
        who: Who::Window,
        since: "1.0",
        result: "nothing",
        refusals: &[
            (
                Refused::Denied,
                "The plugin lacks one of the two permissions, this page is not a card, or no click or key of the person is behind the call.",
            ),
            (Refused::Missing, "The document has no such place."),
            (
                Refused::Invalid,
                "The kind is not one of these, or path is not a text.",
            ),
            #[cfg(not(tisty_flag = "plugin_api_next"))]
            (Refused::Failed, "The clipboard did not take it."),
            #[cfg(tisty_flag = "plugin_api_next")]
            (
                Refused::Failed,
                "The clipboard did not take it, or Tisty could not look in that place.",
            ),
        ],
        limits: &[],
    };

    fn examples() -> Vec<Example<()>> {
        vec![Example {
            name: "The button beside a path was pressed",
            args: json!({ "kind": "agent-place", "path": "{home}/.claude/CLAUDE.md" }),
            value: (),
        }]
    }
}

impl Described for CardSetEditing {
    const TEXT: Text = Text {
        summary: "Opens the document under the card for the person to write in it, or leaves it for reading.",
        description: "Once for a click or a key in the card, within a second, and never out of the card. What is written stays with Tisty: the card is told in card.changed whether the person is writing.",
        who: Who::Window,
        since: "1.0",
        result: "nothing",
        refusals: &[
            (
                Refused::Denied,
                "The plugin may not show a card, this page is not one, or no click or key of the person is behind the call.",
            ),
            (Refused::Invalid, "It does not say whether."),
            (
                Refused::Locked,
                "The document is locked or put away, or nobody writes it on this computer, as the memory of an assistant or a file of another computer.",
            ),
        ],
        limits: &[],
    };

    fn examples() -> Vec<Example<()>> {
        vec![Example {
            name: "The button to edit was pressed",
            args: json!({ "on": true }),
            value: (),
        }]
    }
}

impl Described for CardChanged {
    const TEXT: Text = Text {
        summary: "Tells the card over a document of the AGENTS folder to look at it again.",
        description: "It comes when any of these changes, and with the same ones when the words or the files of the document did. The first ones come in the hello of the page, as card. Another document is another page.",
        who: Who::Plugin,
        since: "1.0",
        result: "nothing",
        refusals: &[],
        limits: &[("timeoutMs", TOLD_WITHIN_MS)],
    };

    fn examples() -> Vec<Example<()>> {
        vec![Example {
            name: "The person began to write in it",
            args: json!({ "doc": "2026-10-04-rules.md", "locked": false, "editing": true, "rowsAbove": false }),
            value: (),
        }]
    }
}
