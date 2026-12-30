use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::json;

use super::contract::{Described, Example, Text, Who};
use super::{Call, Change};

const TOLD_WITHIN_MS: u64 = 2_000;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FolderChanged {
    #[schemars(
        with = "Change<String>",
        description = "The id of the folder the page is of, or null while it is not made yet."
    )]
    pub folder: Option<String>,
    #[schemars(
        with = "Change<String>",
        description = "What to open at: the id the plugin asked the page to open at, one of those its manifest declares in opens. It comes once, and it is null when nothing was asked for."
    )]
    pub open: Option<String>,
}

impl Call for FolderChanged {
    const NAME: &'static str = "folder.changed";
    type Value = ();
}

#[cfg(not(tisty_flag = "plugin_api_next"))]
const WHEN: &str = "It comes when the folder is made or goes, when what waits for the person changes, such as a draft, when an assistant is paused or resumed, after each round, when the window gets the focus back, and when the plugin asks for something to open while the page is there. The page reads again what it shows.";
#[cfg(tisty_flag = "plugin_api_next")]
const WHEN: &str = "It comes when the folder is made or goes, when what waits for the person changes, such as a draft, when an assistant is paused or resumed, after each round, when the window gets the focus back, and when the plugin asks for something to open while the page is there. The page reads again what it shows. The page with no window of a plugin with a tree of the folders the person gives it gets it too, with null in both, when one is given to it or taken from it: docs.listFolders says which it shows now.";

impl Described for FolderChanged {
    const TEXT: Text = Text {
        summary: "Tells the page of a folder that something it shows may be another now.",
        description: WHEN,
        who: Who::Plugin,
        since: "1.0",
        result: "nothing",
        refusals: &[],
        limits: &[("timeoutMs", TOLD_WITHIN_MS)],
    };

    fn examples() -> Vec<Example<()>> {
        vec![
            Example {
                name: "A draft came in",
                args: json!({ "folder": "01JH2Z8Q4W3N7RV5KX0M9TCDEF", "open": null }),
                value: (),
            },
            Example {
                name: "The person pressed the + of the skills",
                args: json!({ "folder": "01JH2Z8Q4W3N7RV5KX0M9TCDEF", "open": "new-skill" }),
                value: (),
            },
        ]
    }
}
