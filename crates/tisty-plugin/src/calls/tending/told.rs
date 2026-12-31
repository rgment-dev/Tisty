use serde_json::json;

use super::*;
use crate::calls::Refused;
use crate::calls::contract::{Described, Example, Made, Text};
use crate::calls::things::told::{BEHIND, BUSY, DENIED, ID, INVALID, MISSING, NEXT};
use crate::calls::things::{Outcome, Thing};

fn thing(said: serde_json::Value) -> Thing {
    serde_json::from_value(said).expect("the example is a thing")
}

pub(in crate::calls) fn all(made: &mut Made) -> Result<(), String> {
    made.method::<TasksUpdate>()?;
    made.method::<TasksClose>()?;
    Ok(())
}

impl Described for TasksUpdate {
    const TEXT: Text = Text {
        summary: "Changes a task: its title, list, days, priority, reminders, tags and steps.",
        description: "What is left out stays. The person is told, with a way to undo it, unless they did it with a click right before.",
        result: "written",
        refusals: &[
            (
                Refused::Denied,
                "The plugin lacks the permission, or notices.show for a reminder the task does not have. Nothing is written then.",
            ),
            INVALID,
            MISSING,
            (Refused::Locked, "The task is closed."),
            (
                Refused::Unfit,
                "An agent said it is done and the person has not answered, or the step to take out holds notes, records or a page.",
            ),
            BEHIND,
            BUSY,
        ],
        limits: &[],
        ..NEXT
    };

    fn examples() -> Vec<Example<Settled>> {
        vec![Example {
            name: "To another list, with no deadline",
            args: json!({ "id": ID, "list": ID, "deadline": null, "steps": [{ "text": "Buy the ticket" }] }),
            value: Settled {
                answer: Outcome::Done,
                things: vec![thing(json!({ "task": ID }))],
                print: None,
                review: None,
            },
        }]
    }
}

impl Described for TasksClose {
    const TEXT: Text = Text {
        summary: "Closes a task as done, or opens it again.",
        description: "One that repeats goes on to its next day, and that one comes back too. The person is told, with a way to undo it, unless they did it with a click right before.",
        result: "closed",
        refusals: &[
            DENIED,
            INVALID,
            MISSING,
            (
                Refused::Unfit,
                "It waits for the person: an agent said it is done or asked to open it again, parts of it are open, or it repeats and a later turn is already there.",
            ),
            BEHIND,
            BUSY,
        ],
        limits: &[],
        ..NEXT
    };

    fn examples() -> Vec<Example<Settled>> {
        vec![Example {
            name: "Done",
            args: json!({ "id": ID }),
            value: Settled {
                answer: Outcome::Done,
                things: vec![thing(json!({ "task": ID }))],
                print: None,
                review: None,
            },
        }]
    }
}
