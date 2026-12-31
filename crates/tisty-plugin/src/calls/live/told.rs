use serde_json::json;

use super::*;
use crate::calls::Refused;
use crate::calls::contract::{Described, Example, Made, Text, Who};
use crate::calls::things::told::{INVALID, NEXT};

pub(in crate::calls) fn all(made: &mut Made) -> Result<(), String> {
    made.method::<LiveWatch>()?;
    made.method::<LiveChanged>()?;
    made.method::<LiveDrop>()?;
    Ok(())
}

impl Described for LiveWatch {
    const TEXT: Text = Text {
        summary: "Asks for something Tisty holds, and hears of it each time it changes.",
        description: "Any call marked x-tisty-watch: one that reads what Tisty already knows, with the permission of that call. live.changed brings it the first time and on each change, every page in one, and says nothing when it is as it was. Of what only grows, a change brings only what is new or changed. docs.draw always draws what the document says now, whatever the print. It ends when the page closes, and a page watches up to 16 things. Neither the network nor a program can be watched.",
        who: Who::Window,
        result: "watching",
        refusals: &[
            (
                Refused::Denied,
                "The plugin lacks the permission of that call.",
            ),
            (
                Refused::Invalid,
                "What it sends is not what that call takes. data.field names it.",
            ),
            (
                Refused::Missing,
                "What it names is not there, or is out of the reach of the plugin.",
            ),
            (
                Refused::Unfit,
                "That call cannot be watched, or what it names is in a place outside Tisty.",
            ),
            (
                Refused::TooBig,
                "What it sends passes the limit, or all the pages of the answer together do.",
            ),
            (
                Refused::Full,
                "The page watches too many things, or all the pages of the plugin together do.",
            ),
            (
                Refused::Busy,
                "It kept changing while Tisty read it, or what the plugin may read changed meanwhile.",
            ),
        ],
        limits: &[("timeoutMs", READ_WITHIN_MS)],
        ..NEXT
    };

    fn examples() -> Vec<Example<Watching>> {
        vec![Example {
            name: "The open tasks",
            args: json!({ "method": "tasks.list", "args": { "status": "open" } }),
            value: Watching {
                watch: "w-1".to_owned(),
            },
        }]
    }
}

impl Described for LiveChanged {
    const TEXT: Text = Text {
        summary: "Brings what the plugin watches, the first time and each time it changes.",
        description: "While the page has not answered one, the next ones are told together, and nothing is missed for being slow. When the page answers one with an error, however late, all of it is told again, whole: after one second, then two, then four, and after that only when something changes. The watch ends when what there is to tell does not fit in one message.",
        who: Who::Plugin,
        result: "nothing",
        refusals: &[],
        limits: &[("timeoutMs", TOLD_WITHIN_MS)],
        ..NEXT
    };

    fn examples() -> Vec<Example<()>> {
        vec![Example {
            name: "The tasks, whole",
            args: json!({ "watch": "w-1", "kind": "whole", "value": { "items": [], "next": null } }),
            value: (),
        }]
    }
}

impl Described for LiveDrop {
    const TEXT: Text = Text {
        summary: "Stops watching.",
        description: "One that is over already is no error.",
        who: Who::Window,
        result: "nothing",
        refusals: &[INVALID],
        limits: &[("timeoutMs", TOLD_WITHIN_MS)],
        ..NEXT
    };

    fn examples() -> Vec<Example<()>> {
        vec![Example {
            name: "One of them",
            args: json!({ "watch": "w-1" }),
            value: (),
        }]
    }
}
