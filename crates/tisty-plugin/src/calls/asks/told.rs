use serde_json::json;

use super::*;
use crate::calls::Refused;
use crate::calls::contract::{Described, Example, Text as Words, Who};

const SCRIPT: &str = "npm run build\n";

impl Described for NoticesShow {
    const MAY: &'static [&'static str] = &["ui.open", "ui.views"];
    const TEXT: Words = Words {
        summary: "Shows a notice of the system under the plugin's own name.",
        description: "None goes out while the person writes in focus mode. A newer one of the plugin takes the place of the last.",
        who: Who::Window,
        since: "1.0",
        result: "shown",
        refusals: &[
            (
                Refused::Denied,
                "The plugin lacks the permission, or the one that opens what it names; or notices are off in Tisty or in the system, which data.lacks tells.",
            ),
            (
                Refused::Invalid,
                "The text is missing or too long, or what it opens is not one of the three.",
            ),
            (
                Refused::Busy,
                "The plugin showed another less than 30 seconds ago.",
            ),
            (Refused::Full, "The plugin showed 30 today."),
        ],
        limits: &[("apartMs", 30_000), ("callsADay", 30)],
    };

    fn examples() -> Vec<Example<<Self as Call>::Value>> {
        vec![Example {
            name: "One that opens a view",
            args: json!({ "text": "Your bus leaves in 10 minutes", "open": { "kind": "view", "id": "stops" } }),
            value: Shown { shown: true },
        }]
    }
}

#[cfg(not(tisty_flag = "plugin_api_next"))]
const RUNS: &str = "They read it whole every time, and a yes is never remembered. It reads no input and runs in an empty folder of its own. When it ends, or the plugin or Tisty does, Tisty ends what it started too, but for what steps out on purpose.";
#[cfg(tisty_flag = "plugin_api_next")]
const RUNS: &str = "They read it whole every time, with what it is sent, its variables and the folder it works in, and a yes is never remembered. When it ends, or the plugin or Tisty does, Tisty ends what it started too, but for what steps out on purpose. A password or a key in what it is sent is told to the person, who decides, and never to the plugin.";
#[cfg(not(tisty_flag = "plugin_api_next"))]
const NOT_RUN: &str =
    "This computer has nothing that runs that kind of script. It is told before anyone is asked.";
#[cfg(tisty_flag = "plugin_api_next")]
const NOT_RUN: &str = "With no place, this computer has nothing that runs that kind of script. With one, the person gave no folder under that name, or it is not there now. It is told before anyone is asked.";
#[cfg(not(tisty_flag = "plugin_api_next"))]
const TOO_BIG: &str = "The script passes 64 KB.";
#[cfg(tisty_flag = "plugin_api_next")]
const TOO_BIG: &str = "The script passes 64 KB, or what it is sent passes 1 MB.";
#[cfg(not(tisty_flag = "plugin_api_next"))]
const UNFIT: &str = "The script holds a password or a key Tisty knows, or ends a line in a way the person would not see.";
#[cfg(tisty_flag = "plugin_api_next")]
const UNFIT: &str = "The script or one of its variables holds a password or a key Tisty knows, or the script ends a line in a way the person would not see; or its place is no folder, or nothing there runs a script of that kind.";
#[cfg(not(tisty_flag = "plugin_api_next"))]
const INVALID: &str =
    "The name is not one a script can have, the script is empty, or the time is out of its limits.";
#[cfg(tisty_flag = "plugin_api_next")]
const INVALID: &str = "The name is not one a script can have, the script is empty, the time is out of its limits, or a variable has a name or a text that vars does not take.";

impl Described for ProcessesRun {
    const ASKS_THE_PERSON: bool = true;
    #[cfg(tisty_flag = "plugin_api_next")]
    const MAY: &'static [&'static str] = &["platform.wsl"];
    const TEXT: Words = Words {
        summary: "Asks the person to run a script once on this computer.",
        description: RUNS,
        who: Who::Window,
        since: "1.0",
        result: "ended",
        refusals: &[
            (
                Refused::Denied,
                "The plugin lacks the permission, or asked without a click of the person or a command they ran.",
            ),
            (Refused::Invalid, INVALID),
            (Refused::Missing, NOT_RUN),
            (Refused::TooBig, TOO_BIG),
            (Refused::Unfit, UNFIT),
            #[cfg(tisty_flag = "plugin_api_next")]
            (
                Refused::Barred,
                "The system does not let Tisty into that folder.",
            ),
            #[cfg(tisty_flag = "plugin_api_next")]
            (
                Refused::Changed,
                "That folder leads somewhere else now, or the person took it back before the script began.",
            ),
            #[cfg(tisty_flag = "plugin_api_next")]
            (
                Refused::NotRunning,
                "That folder is inside a Linux distribution that is not running.",
            ),
        ],
        limits: &[
            ("scriptBytes", SCRIPT_AT_MOST as u64),
            ("runMs", LONGEST_RUN_MS),
            #[cfg(tisty_flag = "plugin_api_next")]
            ("inputBytes", RUN_CARRIES as u64),
            #[cfg(tisty_flag = "plugin_api_next")]
            ("outputBytes", RUN_CARRIES as u64),
        ],
    };

    fn examples() -> Vec<Example<<Self as Call>::Value>> {
        vec![
            Example {
                name: "One that went well",
                args: json!({ "name": "build.sh", "script": SCRIPT, "timeoutMs": 120_000 }),
                value: ProcessEnded {
                    answer: Answer::Done,
                    code: Some(0),
                    error: Some(Body {
                        text: String::new(),
                        cut: false,
                    }),
                    timed_out: false,
                    took_ms: Some(8_412),
                    #[cfg(tisty_flag = "plugin_api_next")]
                    output: None,
                    #[cfg(tisty_flag = "plugin_api_next")]
                    veiled: 0,
                },
            },
            #[cfg(tisty_flag = "plugin_api_next")]
            Example {
                name: "One that is sent something and a variable in a folder of the person's, and answers",
                args: json!({
                    "name": "count.sh",
                    "script": "wc -l\n",
                    "input": "milk\nbread\n",
                    "output": true,
                    "place": "archive",
                    "vars": { "TISTY_HOOK_EVENT": "PreToolUse" },
                }),
                value: ProcessEnded {
                    answer: Answer::Done,
                    code: Some(0),
                    error: Some(Body {
                        text: String::new(),
                        cut: false,
                    }),
                    timed_out: false,
                    took_ms: Some(31),
                    output: Some(ProcessOutput {
                        text: "2\n".to_owned(),
                        cut: false,
                    }),
                    veiled: 0,
                },
            },
            Example {
                name: "The person said no",
                args: json!({ "name": "build.sh", "script": SCRIPT }),
                value: ProcessEnded {
                    answer: Answer::Declined,
                    code: None,
                    error: None,
                    timed_out: false,
                    took_ms: None,
                    #[cfg(tisty_flag = "plugin_api_next")]
                    output: None,
                    #[cfg(tisty_flag = "plugin_api_next")]
                    veiled: 0,
                },
            },
        ]
    }
}
