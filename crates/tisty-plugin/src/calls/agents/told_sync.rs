use serde_json::json;

use super::*;
use crate::calls::contract::{Described, Example, Text as Words, Who};
use crate::calls::{Answer, Refused};

impl Described for AgentsRunSync {
    const ASKS_THE_PERSON: bool = true;
    const TEXT: Words = Words {
        summary: "Looks at the files of the assistants again and writes in them what is missing.",
        description: "It writes only what the person approved before, and changes no switch: what is paused stays paused, and a file the person changed or deleted themselves stays so. Where they have not said yes to Agents on this computer, it opens the first dialog of Agents, and done says that the folder syncs once it closes. A file that changed on both sides, or was left with no document, is asked about in a dialog of Tisty. Once for a click or a key in the view that asks, within a second, or while one of its commands runs; a yes makes room for one more.",
        who: Who::Window,
        since: "1.0",
        result: "answered",
        refusals: &[
            (
                Refused::Denied,
                "The plugin lacks the permission, or docs.read over the AGENTS folder, or no click or key of the person, nor a command they ran, is behind the call.",
            ),
            (
                Refused::AgentsOff,
                "The whole folder is paused on this computer, or no plugin that is on keeps it.",
            ),
            (Refused::Busy, "Tisty is showing the person something else."),
        ],
        limits: &[],
    };

    fn examples() -> Vec<Example<Answered>> {
        vec![Example {
            name: "It was up to date in the end",
            args: json!({}),
            value: Answered {
                answer: Answer::Done,
            },
        }]
    }
}

impl Described for AgentsSetSync {
    const ASKS_THE_PERSON: bool = true;
    const TEXT: Words = Words {
        summary: "Pauses the sync with an assistant on this computer, or with all of them, and resumes it.",
        description: "It asks for no confirmation. Pausing touches no file: they stay as they are. Resuming writes what the person approved before, and a file that changed on both sides is left to agents.runSync. Where they have not said yes to Agents on this computer, to resume opens the first dialog of Agents, and done says that it syncs once it closes. Once for a click or a key in the frame that asks, within a second, or while one of its commands runs.",
        who: Who::Window,
        since: "1.0",
        result: "answered",
        refusals: &[
            (
                Refused::Denied,
                "The plugin lacks the permission, or docs.read over the AGENTS folder, or no click or key of the person, nor a command they ran, is behind the call.",
            ),
            (Refused::Invalid, "It does not say whether it syncs."),
            (
                Refused::AgentsOff,
                "To resume, no plugin that is on keeps the folder, or the whole folder is paused and the call names one assistant.",
            ),
            (Refused::Missing, "This computer has no such assistant."),
            (Refused::Busy, "Tisty is showing the person something else."),
        ],
        limits: &[],
    };

    fn examples() -> Vec<Example<Answered>> {
        vec![
            Example {
                name: "One assistant paused",
                args: json!({"on": false, "agent": "claude"}),
                value: Answered {
                    answer: Answer::Done,
                },
            },
            Example {
                name: "The whole folder resumed",
                args: json!({"on": true}),
                value: Answered {
                    answer: Answer::Done,
                },
            },
        ]
    }
}
