use std::borrow::Cow;

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde_json::json;

use super::*;
use crate::calls::Refused;
use crate::calls::contract::{Described, Example, Text, Who};
use crate::own::{LARGEST_STORE, LARGEST_VALUE, LONGEST_KEY, MOST_KEYS};

const KEY: &str = "zoom";
const NEXT: bool = cfg!(tisty_flag = "plugin_api_next");

const fn now_or_next<T: Copy>(now: T, next: T) -> T {
    if NEXT { next } else { now }
}

type Said = &'static [(Refused, &'static str)];

const LACKS: (Refused, &str) = (Refused::Denied, "The plugin lacks the permission.");
const NO_THING: (Refused, &str) = (
    Refused::Missing,
    "What it hangs from is not there, or is out of the reach of the plugin.",
);
const HELD: Said = &[
    LACKS,
    (Refused::Invalid, "The key is missing or is not a name."),
];
const HELD_NEXT: Said = &[
    LACKS,
    (
        Refused::Invalid,
        "An argument is missing, unknown or not well formed.",
    ),
    NO_THING,
];
const SET: Said = &[
    LACKS,
    (
        Refused::Invalid,
        "The key is missing or is not a name, or the value is missing.",
    ),
    (Refused::TooBig, "The value passes the limit."),
    (Refused::Full, "It would hold too many names or too much."),
];
const SET_NEXT: Said = &[
    LACKS,
    (
        Refused::Invalid,
        "The key is missing or is not a name, the value is missing, or nothing can hang from what it names.",
    ),
    NO_THING,
    (Refused::TooBig, "The value passes the limit."),
    (
        Refused::Full,
        "It would hold too many names or too much, or it wrote all it may in a day: then data.kind is quota, and data.untilAt says when it may again.",
    ),
];

impl JsonSchema for Key {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> Cow<'static, str> {
        "Key".into()
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        json_schema!({ "type": "string", "minLength": 1, "maxLength": LONGEST_KEY })
    }
}

impl Described for StoreGet {
    const TEXT: Text = Text {
        summary: "Reads what the plugin kept under a name.",
        description: now_or_next(
            "What a plugin keeps is its own, stays on this computer and leaves with the plugin.",
            "What a plugin keeps is its own and stays on this computer, or goes to the person's others when it was kept with sync. A name is one for each thing it hangs from.",
        ),
        who: Who::Tisty,
        since: "1.0",
        result: "stored",
        refusals: now_or_next(HELD, HELD_NEXT),
        limits: &[],
    };

    fn examples() -> Vec<Example<<Self as Call>::Value>> {
        vec![
            Example {
                name: "Something that was kept",
                args: json!({ "key": KEY }),
                value: Stored { value: json!(1.5) },
            },
            Example {
                name: "Nothing there",
                args: json!({ "key": "theme" }),
                value: Stored { value: Value::Null },
            },
        ]
    }
}

impl Described for StoreSet {
    const TEXT: Text = Text {
        summary: "Keeps something under a name, in place of what was there.",
        description: now_or_next(
            "It is never synced to the person's other computers, so a plugin has to work with nothing kept.",
            "With sync it goes to the person's other computers: of two that keep the same name, the last one stands, and two that keep different names never step on each other. Tisty holds each version of it for good, so keep what is settled, not each step on the way. Kept again with sync as false, it stays here and leaves the others. What hangs from a task that repeats goes on with its next turn, when it is synced.",
        ),
        who: Who::Tisty,
        since: "1.0",
        result: "nothing",
        refusals: now_or_next(SET, SET_NEXT),
        limits: now_or_next(
            &[
                ("valueBytes", LARGEST_VALUE as u64),
                ("storeBytes", LARGEST_STORE as u64),
                ("keys", MOST_KEYS as u64),
            ],
            &[
                ("valueBytes", LARGEST_VALUE as u64),
                ("storeBytes", LARGEST_STORE as u64),
                ("keys", MOST_KEYS as u64),
                ("hungKeysMost", 10_000),
                ("syncedValueBytes", 16 * 1024),
                ("syncedStoreBytes", 1024 * 1024),
                ("syncedKeysMost", 10_000),
                ("syncedDayBytes", 4 * 1024 * 1024),
            ],
        ),
    };

    fn examples() -> Vec<Example<()>> {
        let mut all = vec![Example {
            name: "How near the view is",
            args: json!({ "key": KEY, "value": 1.5 }),
            value: (),
        }];
        if NEXT {
            all.push(Example {
                name: "The column of a card, on every computer",
                args: json!({
                    "key": "column",
                    "value": "doing",
                    "of": { "task": "01JH2Z8Q4W3N7RV5KX0M9TCDEF" },
                    "sync": true
                }),
                value: (),
            });
        }
        all
    }
}

impl Described for StoreDelete {
    const TEXT: Text = Text {
        summary: "Lets go of what the plugin kept under a name.",
        description: "Every other name stays as it is.",
        who: Who::Tisty,
        since: "1.0",
        result: "deleted",
        refusals: now_or_next(HELD, HELD_NEXT),
        limits: &[],
    };

    fn examples() -> Vec<Example<<Self as Call>::Value>> {
        vec![Example {
            name: "A name that was there",
            args: json!({ "key": KEY }),
            value: Deleted { deleted: true },
        }]
    }
}

impl Described for StoreList {
    const TEXT: Text = Text {
        summary: "Lists the names the plugin kept something under.",
        description: "In alphabetical order.",
        who: Who::Tisty,
        since: "1.0",
        result: "keys",
        refusals: now_or_next(
            &[(Refused::Denied, "The plugin lacks the permission.")],
            HELD_NEXT,
        ),
        limits: &[],
    };

    fn examples() -> Vec<Example<<Self as Call>::Value>> {
        vec![Example {
            name: "Two names",
            args: json!({}),
            value: Listed::whole(vec![Key("theme".to_owned()), Key(KEY.to_owned())]),
        }]
    }
}

impl Described for SettingsGet {
    const TEXT: Text = Text {
        summary: "Reads what the person chose for this plugin.",
        description: "Every setting its manifest names, each with its default where nothing was chosen. What each may be is told by its kind in the manifest: true or false for a toggle, a text for a choice or a text, a number for a number, the id of a folder or a list, or null with none. Of a secret, only true or false: whether there is one for its host. Only the person writes them. When one changes, Tisty calls the plugin with settings.changed.",
        who: Who::Tisty,
        since: "1.0",
        result: "settings",
        refusals: &[(Refused::Denied, "The plugin lacks the permission.")],
        limits: &[],
    };

    fn examples() -> Vec<Example<<Self as Call>::Value>> {
        vec![Example {
            name: "A plugin with two settings",
            args: json!({}),
            value: BTreeMap::from([
                ("columns".to_owned(), json!(3)),
                ("weekend".to_owned(), json!(false)),
            ]),
        }]
    }
}
