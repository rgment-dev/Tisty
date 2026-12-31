use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::contract::{Described, Example, Text, Who};
#[cfg(tisty_flag = "plugin_api_next")]
use super::narrowed::Narrowed;
use super::{Ask, By, Call, FOLDERS, Lacks, Maybe, Refused};

const LONGEST: usize = 1_000;
const MOST_QUESTIONS: u64 = 5;
const HEARD_WITHIN_MS: u64 = 2_000;

#[cfg(not(tisty_flag = "plugin_api_next"))]
const LOOK_AGAIN: &str = "Look again with permissions.check at what it was told it lacked.";
#[cfg(tisty_flag = "plugin_api_next")]
const LOOK_AGAIN: &str = "Look again with permissions.check at what it was told it lacked. It comes too when the person lets AI assistants in Tisty or shuts them out, to a plugin that may know it.";

#[cfg(all(tisty_flag = "plugin_api_next", not(tisty_flag = "plugin_talks")))]
const ASSISTANTS: &str = "Whether the person lets AI assistants in Tisty: never which ones, nor how they are set. Null when the plugin may not know, as it holds none of docs.read, docs.private, activity.read and agents.read.";
#[cfg(all(tisty_flag = "plugin_api_next", tisty_flag = "plugin_talks"))]
const ASSISTANTS: &str = "Whether the person lets AI assistants in Tisty: never which ones, nor how they are set. Null when the plugin may not know, as it holds none of docs.read, docs.private, activity.read, agents.read and talks.open.";

#[cfg(tisty_flag = "plugin_api_next")]
const REACH: &str = "Which of them, when the manifest asks for the same permission more than once, as the manifest narrows it: one type alone is { \"kind\": \"helpers/recipe\" }, and one it does not narrow is {}. Left out, any of them is enough.";

const NOT_WELL_NAMED: (Refused, &str) = (
    Refused::Invalid,
    "The method or the path is too long or not a text, or the path names no base Tisty knows.",
);
const NO_SUCH_METHOD: (Refused, &str) =
    (Refused::Unknown, "Tisty has no such method on this page.");
const NOT_APPROVED: (Refused, &str) = (
    Refused::Unapproved,
    "The person has not approved a name that reaches the file of that path.",
);

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PermissionsCheck {
    #[schemars(description = "The method to look at.", length(max = LONGEST))]
    pub method: String,
    #[serde(default)]
    #[schemars(
        description = "For a linked method: a file as linked.list names it, or a name as it says it is barred. Left out, it is enough that any approved place is within reach.",
        length(max = LONGEST)
    )]
    pub path: Maybe<String>,
    #[cfg(tisty_flag = "plugin_api_next")]
    #[serde(default)]
    #[schemars(description = REACH, extend("x-tisty-since" = "1.1"))]
    pub reach: Maybe<Narrowed>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PermissionsAsk {
    #[schemars(description = "The method the plugin wants to call.", length(max = LONGEST))]
    pub method: String,
    #[serde(default)]
    #[schemars(
        description = "For a linked method: a file as linked.list names it, or a name as it says it is barred. Left out, it is enough that any approved place is within reach.",
        length(max = LONGEST)
    )]
    pub path: Maybe<String>,
    #[cfg(tisty_flag = "plugin_api_next")]
    #[serde(default)]
    #[schemars(description = REACH, extend("x-tisty-since" = "1.1"))]
    pub reach: Maybe<Narrowed>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PermissionsChanged {}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq, JsonSchema)]
#[schemars(description = "Whether a call would go through.")]
pub struct Lacking {
    #[schemars(description = "What the call would lack now, or null when nothing.")]
    pub lacks: Option<Lacks>,
    #[cfg(tisty_flag = "plugin_api_next")]
    #[schemars(
        description = ASSISTANTS,
        extend("x-tisty-since" = "1.1")
    )]
    pub assistants: Option<bool>,
}

impl Call for PermissionsCheck {
    const NAME: &'static str = "permissions.check";
    type Value = Lacking;
}

impl Call for PermissionsAsk {
    const NAME: &'static str = "permissions.ask";
    type Value = Lacking;
}

impl Call for PermissionsChanged {
    const NAME: &'static str = "permissions.changed";
    type Value = ();
}

impl Described for PermissionsCheck {
    const TEXT: Text = Text {
        summary: "Tells what a method would lack if it were called now.",
        description: "With it an option can be left out, or explained before it is offered. It brings up no question.",
        who: Who::Window,
        since: "1.0",
        result: "lacking",
        refusals: &[NO_SUCH_METHOD, NOT_WELL_NAMED, NOT_APPROVED],
        limits: &[],
    };

    fn examples() -> Vec<Example<Lacking>> {
        vec![
            Example {
                name: "A folder the system keeps to the person",
                args: json!({ "method": "linked.get", "path": "{home}/Documents/list.md" }),
                value: Lacking {
                    lacks: Some(Lacks {
                        by: By::System,
                        permission: FOLDERS,
                        ask: Ask::Now,
                    }),
                    #[cfg(tisty_flag = "plugin_api_next")]
                    assistants: Some(true),
                },
            },
            Example {
                name: "Nothing lacks",
                args: json!({ "method": "tasks.list" }),
                value: Lacking {
                    lacks: None,
                    #[cfg(tisty_flag = "plugin_api_next")]
                    assistants: None,
                },
            },
            #[cfg(tisty_flag = "plugin_api_next")]
            Example {
                name: "The diary, not asked for yet",
                args: json!({ "method": "docs.update", "reach": { "kind": "diary" } }),
                value: Lacking {
                    lacks: Some(Lacks {
                        by: By::Person,
                        permission: "docs.write",
                        ask: Ask::Now,
                    }),
                    assistants: None,
                },
            },
        ]
    }
}

impl Described for PermissionsAsk {
    const ASKS_THE_PERSON: bool = true;
    const TEXT: Text = Text {
        summary: "Has Tisty ask the person for what a method lacks, and answers with what it lacks after that.",
        description: "In a dialog of Tisty's own. Once for a click or a key in the view that asks, within a second, or while one of its commands runs; a yes makes room for one more. Each thing is asked for once until Tisty opens again. Past the limit, or when what lacks can never be given or is the notices the person turned off, it asks nothing and answers what lacks.",
        who: Who::Window,
        since: "1.0",
        result: "lacking",
        refusals: &[
            (
                Refused::Denied,
                "No click or key of the person, nor a command they ran, is behind the call.",
            ),
            NO_SUCH_METHOD,
            NOT_WELL_NAMED,
            NOT_APPROVED,
        ],
        limits: &[("questionsUntilTistyOpens", MOST_QUESTIONS)],
    };

    fn examples() -> Vec<Example<Lacking>> {
        vec![Example {
            name: "The person said yes",
            args: json!({ "method": "tasks.create" }),
            value: Lacking {
                lacks: None,
                #[cfg(tisty_flag = "plugin_api_next")]
                assistants: None,
            },
        }]
    }
}

impl Described for PermissionsChanged {
    const TEXT: Text = Text {
        summary: "Tells the plugin that what the system lets through may have changed.",
        description: LOOK_AGAIN,
        who: Who::Plugin,
        since: "1.0",
        result: "nothing",
        refusals: &[],
        limits: &[("timeoutMs", HEARD_WITHIN_MS)],
    };

    fn examples() -> Vec<Example<()>> {
        vec![Example {
            name: "Something may be open now",
            args: json!({}),
            value: (),
        }]
    }
}
