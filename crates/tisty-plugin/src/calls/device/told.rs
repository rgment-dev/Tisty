use serde_json::json;

use super::*;
use crate::calls::Refused;
use crate::calls::contract::{Described, Example, Made, Text};
use crate::calls::things::told::{BARRED, FULL, INVALID, NEXT, NO_CLICK};
use crate::calls::things::{Outcome, Thing};

fn thing(said: serde_json::Value) -> Thing {
    serde_json::from_value(said).expect("the example is a thing")
}

pub(in crate::calls) fn all(made: &mut Made) -> Result<(), String> {
    made.method::<DeviceRecord>()?;
    Ok(())
}

impl Described for DeviceRecord {
    const TEXT: Text = Text {
        summary: "Records sound or takes a photo, and keeps it as a file inside Tisty.",
        description: "A sign is in sight while it records, and the person stops it when they want.",
        result: "recorded",
        refusals: &[
            NO_CLICK,
            INVALID,
            BARRED,
            (
                Refused::Absent,
                "This computer has no microphone or no camera.",
            ),
            FULL,
        ],
        limits: &[("secondsMost", LONGEST_SECONDS as u64)],
        ..NEXT
    };

    fn examples() -> Vec<Example<Settled>> {
        vec![Example {
            name: "A voice note",
            args: json!({ "kind": "sound", "seconds": 60 }),
            value: Settled {
                answer: Outcome::Done,
                things: vec![thing(json!({ "attached": "files/note.ogg" }))],
                print: None,
                review: None,
            },
        }]
    }
}
