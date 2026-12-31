use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::json;

use super::contract::{Described, Example, Text, Who};
use super::{Answer, Answered, Call, Maybe, Refused, SaveKind};
use crate::api;
#[cfg(tisty_flag = "plugin_api_next")]
use crate::tables::{self, Table};

const LONGEST_ID: usize = 200;
const LONGEST_NAME: usize = 200;
const LONGEST_FILE: usize = 900_000;

const fn now_or_next(now: &'static str, next: &'static str) -> &'static str {
    if api::NEXT { next } else { now }
}

const ID: &str = now_or_next(
    "The id of the task, of the document, also for its earlier versions, or of the file, as Tisty gives it, or the name of the tag without its #. For page, one of the ids in opens of the manifest, and it may be left out. Settings takes none.",
    "The id of the task, of the document, also for its earlier versions, or of the file, as Tisty gives it, or the name of the tag without its #. For page, one of the ids in opens of the manifest, and it may be left out. For view, one of the ids in views of the manifest. Settings takes none.",
);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[schemars(description = "What Tisty opens.")]
#[serde(rename_all = "kebab-case")]
pub enum OpenKind {
    #[schemars(description = "A task.")]
    Task,
    #[schemars(description = "A document.")]
    Doc,
    #[schemars(description = "What carries a tag.")]
    Tag,
    #[schemars(description = "A file, in the program that opens it on this computer.")]
    File,
    #[schemars(
        description = "The earlier versions of a document the plugin reads, beside the document. They open once for a click or a key in the frame that asks, within a second, or once for a command the person ran while it runs."
    )]
    History,
    #[schemars(
        description = "The plugin's own window where the person sets it up, and never another plugin's. It opens once for a click or a key in the frame that asks, within a second, or once for a command they ran while it runs; otherwise nothing opens."
    )]
    Settings,
    #[schemars(
        description = "The page of the folder the plugin keeps, at one of the ids its manifest declares in opens when one is said. Nothing opens while another plugin shows that folder."
    )]
    Page,
    #[cfg(tisty_flag = "plugin_api_next")]
    #[schemars(
        description = "One of the plugin's own views, and never another plugin's. It opens once for a click or a key in the frame that asks, within a second, or once for a command the person ran while it runs; otherwise nothing opens.",
        extend("x-tisty-since" = "1.1")
    )]
    View,
}

/// A page of the person's own settings of Tisty.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[schemars(description = "A page of the settings of Tisty.")]
#[serde(rename_all = "kebab-case")]
pub enum SettingsSection {
    #[schemars(
        description = "What Tisty writes for the agents of this computer, and in whose folders."
    )]
    Agents,
    #[cfg(tisty_flag = "plugin_api_next")]
    #[schemars(description = "How Tisty looks, and its language. Since 1.1.")]
    Window,
    #[cfg(tisty_flag = "plugin_api_next")]
    #[schemars(description = "When and how Tisty tells the person of something. Since 1.1.")]
    Notices,
    #[cfg(tisty_flag = "plugin_api_next")]
    #[schemars(description = "How documents are written and signed. Since 1.1.")]
    Writing,
    #[cfg(tisty_flag = "plugin_api_next")]
    #[schemars(
        description = "What Tisty keeps on this computer, and how much it weighs. Since 1.1."
    )]
    Storage,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UiOpen {
    #[schemars(description = "What to open.")]
    pub kind: OpenKind,
    #[serde(default)]
    #[schemars(
        description = ID,
        length(min = 1, max = LONGEST_ID)
    )]
    pub id: Maybe<String>,
    #[serde(default)]
    #[schemars(
        description = "Whether to open the folder that holds the file instead of the file. Only for a file."
    )]
    pub in_folder: Maybe<bool>,
    #[serde(default)]
    #[schemars(
        description = "A page of the settings of Tisty instead of the plugin's own window. Only for settings, and under the same rule of the click."
    )]
    pub section: Maybe<SettingsSection>,
    #[cfg(tisty_flag = "plugin_api_next")]
    #[serde(default)]
    #[schemars(
        description = "Whether the view stands beside what the person has open instead of in its place. It stays while they go from one thing to another, and view.changed tells it which. One at a time: another takes its place, and the person closes it. Only for a view, and for a plugin that asks for 1.1 in api.",
        extend("x-tisty-since" = "1.1")
    )]
    pub beside: Maybe<bool>,
}

impl Call for UiOpen {
    const NAME: &'static str = "ui.open";
    type Value = ();
}

impl Described for UiOpen {
    const TEXT: Text = Text {
        summary: now_or_next(
            "Opens a task, a document, its earlier versions, a tag, a file, the plugin's own settings or the page of its folder in Tisty.",
            "Opens a task, a document, its earlier versions, a tag, a file, the plugin's own settings, the page of its folder or one of its views in Tisty.",
        ),
        description: now_or_next(
            "It answers the same whether or not there is such a thing, so a plugin learns nothing it could not read. A file, the earlier versions of a document and the plugin's own settings open only right after the person presses something in the page.",
            "It answers the same whether or not there is such a thing, so a plugin learns nothing it could not read. A file, the earlier versions of a document, the plugin's own settings and its views open only right after the person presses something in the page. The earlier versions of a document the plugin does not read open too where it has history.restore, which is enough by itself for them.",
        ),
        who: Who::Window,
        since: "1.0",
        result: "nothing",
        refusals: &[
            (
                Refused::Denied,
                now_or_next(
                    "The plugin lacks the permission.",
                    "The plugin lacks the permission: ui.open, with ui.views too for a view. For the earlier versions of a document, history.restore is enough.",
                ),
            ),
            (
                Refused::Invalid,
                now_or_next(
                    "The kind is not one of these, the id is missing or comes with settings, inFolder comes with what is not a file, section with what is not settings, or the manifest declares no page or no such id in opens.",
                    "The kind is not one of these, the id is missing or comes with settings, inFolder comes with what is not a file, section with what is not settings, beside with what is not a view, or the manifest declares no such view, no page or no such id in opens.",
                ),
            ),
        ],
        limits: &[],
    };
    const OR: &'static [&'static str] = if api::NEXT { &["history.restore"] } else { &[] };
    const MAY: &'static [&'static str] = if api::NEXT { &["ui.views"] } else { &[] };

    fn examples() -> Vec<Example<()>> {
        let mut told = opened();
        if api::NEXT {
            told.push(Example {
                name: "A view of the plugin, beside the document",
                args: json!({ "kind": "view", "id": "talk", "beside": true }),
                value: (),
            });
        }
        told
    }
}

fn opened() -> Vec<Example<()>> {
    vec![
        Example {
            name: "A task",
            args: json!({ "kind": "task", "id": "01JH2Z8Q4W3N7RV5KX0M9TCDEF" }),
            value: (),
        },
        Example {
            name: "The earlier versions of a document",
            args: json!({ "kind": "history", "id": "4nnctnme-0354" }),
            value: (),
        },
        Example {
            name: "The plugin's own settings",
            args: json!({ "kind": "settings" }),
            value: (),
        },
        Example {
            name: "What Tisty writes for the agents",
            args: json!({ "kind": "settings", "section": "agents" }),
            value: (),
        },
        Example {
            name: "The form for a new skill, in the page of the folder",
            args: json!({ "kind": "page", "id": "new-skill" }),
            value: (),
        },
        Example {
            name: "The folder a file is in",
            args: json!({ "kind": "file", "id": "files/ticket.pdf", "inFolder": true }),
            value: (),
        },
    ]
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(untagged, deny_unknown_fields)]
pub enum UiCopy {
    Task {
        #[schemars(
            description = "The id of a task the plugin reads, to copy its link.",
            length(min = 1, max = LONGEST_ID)
        )]
        task: String,
    },
    Doc {
        #[schemars(
            description = "The id of a document the plugin reads, to copy its link.",
            length(min = 1, max = LONGEST_ID)
        )]
        doc: String,
    },
    Text {
        #[schemars(
            description = "Words to copy as plain text, never as HTML and without control characters.",
            length(min = 1, max = LONGEST_FILE)
        )]
        text: String,
    },
    Png {
        #[schemars(
            description = "One SVG that says its size, which Tisty paints and copies as a PNG image.",
            length(min = 1, max = LONGEST_FILE)
        )]
        png: String,
    },
}

impl Call for UiCopy {
    const NAME: &'static str = "ui.copy";
    type Value = ();
}

impl Described for UiCopy {
    const TEXT: Text = Text {
        summary: "Copies the link of a task or a document, a text or an image for the person to paste.",
        description: "Once for a click or a key in the frame that asks, within a second. A link is answered the same whether or not it was copied, so a plugin learns nothing it could not read.",
        who: Who::Window,
        since: "1.0",
        result: "nothing",
        refusals: &[
            (
                Refused::Denied,
                "The plugin lacks the permission or, for a text or an image, no click or key in its frame is left to spend.",
            ),
            (
                Refused::Invalid,
                "None of the four is named, or more than one is, or the image is not one SVG that says its size.",
            ),
            (
                Refused::TooBig,
                "The text, or the image painted from it, does not fit.",
            ),
            (Refused::Failed, "The clipboard did not take it."),
        ],
        limits: &[("textCharacters", LONGEST_FILE as u64)],
    };

    fn examples() -> Vec<Example<()>> {
        vec![
            Example {
                name: "The link of a task",
                args: json!({ "task": "01JH2Z8Q4W3N7RV5KX0M9TCDEF" }),
                value: (),
            },
            Example {
                name: "A text",
                args: json!({ "text": "create table customer (id int primary key);" }),
                value: (),
            },
            Example {
                name: "A drawing as an image",
                args: json!({ "png": "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 320 80\"/>" }),
                value: (),
            },
        ]
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UiSave {
    #[schemars(description = "What kind of file it is, which is also its ending.")]
    pub kind: SaveKind,
    #[serde(default)]
    #[schemars(
        description = "The name the dialog comes up with, without its ending. Without it, the title of the document the block is in and its order there, or the plugin's own name in a view.",
        length(max = LONGEST_NAME)
    )]
    pub name: Maybe<String>,
    #[cfg(not(tisty_flag = "plugin_api_next"))]
    #[schemars(
        description = "What the file says. For a png, a jpg or an svg, one SVG that says its size.",
        length(max = LONGEST_FILE)
    )]
    pub text: String,
    #[cfg(tisty_flag = "plugin_api_next")]
    #[serde(default)]
    #[schemars(
        description = "What the file says. For a png, a jpg or an svg, one SVG that says its size. Left out, bytes says it.",
        length(max = LONGEST_FILE)
    )]
    pub text: Maybe<String>,
    #[cfg(tisty_flag = "plugin_api_next")]
    #[serde(default)]
    #[schemars(
        description = "The file as the plugin made it, in base64. Left out, text says it. A gif, a webp and a zip only come so.",
        length(max = LONGEST_FILE),
        extend("x-tisty-since" = "1.1")
    )]
    pub bytes: Maybe<String>,
    #[cfg(tisty_flag = "plugin_api_next")]
    #[serde(default)]
    #[schemars(
        description = "What the file says, as sheets of cells, for Tisty to write. An xlsx only comes so, and nothing else does.",
        extend("x-tisty-since" = "1.1")
    )]
    pub table: Maybe<Table>,
}

const SAVE_REFUSED: &[(Refused, &str)] = &[
    (
        Refused::Denied,
        "The plugin lacks the permission, or no click or key in its frame is left to spend.",
    ),
    (
        Refused::Invalid,
        "The kind is not one of these, the name is too long, or the text is not one SVG that says its size where the kind asks for it.",
    ),
    (
        Refused::TooBig,
        "The text, or the image painted from it, does not fit.",
    ),
    (
        Refused::Busy,
        "Another file waits for the person to say where.",
    ),
    (Refused::Failed, "It could not be written there."),
];

const SAVE_REFUSED_NEXT: &[(Refused, &str)] = &[
    SAVE_REFUSED[0],
    (
        Refused::Invalid,
        "The kind is not one of these, the name is too long, the text is not one SVG that says its size where the kind asks for it, one of text, bytes and table was not given alone, or the kind comes in another of them. For a table that is not well said, data.field names where, as table.sheets[0].rows[3][1].",
    ),
    (
        Refused::Unfit,
        "It is not a file of that kind, or it brings something that could run, or that a page would load from outside. data.said tells which, in the person's language.",
    ),
    (
        Refused::TooBig,
        "The file, the image painted from its text or what a zip holds does not fit.",
    ),
    SAVE_REFUSED[3],
    SAVE_REFUSED[4],
];

#[cfg(not(tisty_flag = "plugin_api_next"))]
const SAVE_LIMITS: &[(&str, u64)] = &[("textCharacters", LONGEST_FILE as u64)];
#[cfg(tisty_flag = "plugin_api_next")]
const SAVE_LIMITS: &[(&str, u64)] = &[
    ("textCharacters", LONGEST_FILE as u64),
    ("bytesCharacters", LONGEST_FILE as u64),
    ("tableCharacters", tables::LONGEST as u64),
];

impl Call for UiSave {
    const NAME: &'static str = "ui.save";
    type Value = Answered;
}

impl Described for UiSave {
    const ASKS_THE_PERSON: bool = true;
    const TEXT: Text = Text {
        summary: "Saves a file the plugin made where the person says, in Tisty's own dialog.",
        description: now_or_next(
            "Once for a click or a key in the frame that asks, within a second. Tisty paints a png or a jpg from the SVG, at twice its size where that fits and a jpg on white; an svg is saved without what it could run or fetch. The plugin is never told where it was saved.",
            "Once for a click or a key in the frame that asks, within a second. Given text, Tisty paints a png or a jpg from the SVG, at twice its size where that fits and a jpg on white; an svg is saved without what it could run or fetch. Given bytes, Tisty checks that the file is of the kind it says and brings nothing that runs before it asks the person where, and does not answer for what it says. Given a table, Tisty writes the file, where no words are ever read as a formula. The dialog names the plugin. The plugin is never told where it was saved.",
        ),
        who: Who::Window,
        since: "1.0",
        result: "answer",
        refusals: if api::NEXT {
            SAVE_REFUSED_NEXT
        } else {
            SAVE_REFUSED
        },
        limits: SAVE_LIMITS,
    };

    fn examples() -> Vec<Example<Answered>> {
        vec![
            #[cfg(tisty_flag = "plugin_api_next")]
            Example {
                name: "A note in a zip",
                args: json!({ "kind": "zip", "name": "Notes", "bytes": "UEsDBBQAAAAAAABIJVwSmNzgBwAAAAcAAAAEAAAAYS5tZCMgVHJpcApQSwECFAAUAAAAAAAASCVcEpjc4AcAAAAHAAAABAAAAAAAAAAAAAAAgAEAAAAAYS5tZFBLBQYAAAAAAQABADIAAAApAAAAAAA=" }),
                value: Answered {
                    answer: Answer::Done,
                },
            },
            #[cfg(tisty_flag = "plugin_api_next")]
            Example {
                name: "A workbook with a bold head that stays in sight",
                args: json!({ "kind": "xlsx", "name": "Trips", "table": { "sheets": [{
                    "name": "2026",
                    "frozen": { "rows": 1 },
                    "columns": [{ "width": 24 }],
                    "rows": [
                        [{ "value": "City", "format": { "bold": true } }, { "value": "Day", "format": { "bold": true } }, { "value": "Cost", "format": { "bold": true } }],
                        [{ "value": "Lima", "link": "https://example.com/lima" }, { "date": "2026-12-30" }, { "value": 1250.5, "format": { "number": { "as": "money", "currency": "EUR" } } }],
                    ],
                }] } }),
                value: Answered {
                    answer: Answer::Done,
                },
            },
            Example {
                name: "A drawing as an image, named after its document",
                args: json!({ "kind": "png", "text": "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 320 80\"/>" }),
                value: Answered {
                    answer: Answer::Done,
                },
            },
            Example {
                name: "A table the person chose not to save",
                args: json!({ "kind": "csv", "name": "Hours", "text": "day,hours\nMonday,6\n" }),
                value: Answered {
                    answer: Answer::Declined,
                },
            },
        ]
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UiLeave {}

impl Call for UiLeave {
    const NAME: &'static str = "ui.leave";
    type Value = ();
}

impl Described for UiLeave {
    const TEXT: Text = Text {
        summary: "Goes back where the person was before the plugin's view.",
        description: now_or_next(
            "As Escape does in Tisty's own views. It does nothing out of a view in front.",
            "As Escape does in Tisty's own views. One that stands beside what the person has open is closed, and what they had open stays. It does nothing out of a view.",
        ),
        who: Who::Window,
        since: "1.0",
        result: "nothing",
        refusals: &[(Refused::Denied, "The plugin lacks the permission.")],
        limits: &[],
    };

    fn examples() -> Vec<Example<()>> {
        vec![Example {
            name: "The person closed the board",
            args: json!({}),
            value: (),
        }]
    }
}
