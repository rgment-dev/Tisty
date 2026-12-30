use serde_json::json;

use super::*;
use crate::calls::Refused;
use crate::calls::contract::{Described, Example, Made, Text};
use crate::calls::things::told::{BARRED, INVALID, NEXT, NO_CLICK};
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
        description: "A window of Tisty records: it says who asks, a sign is in sight while it goes on, and the person stops it when they want. The plugin learns of the file only once the person accepts it, and closing the page that asked ends it. Once the person accepts, the file stays in Tisty even if that page closes before the answer comes. Nothing uses the file until the plugin puts it in a document or a task.",
        result: "recorded",
        refusals: &[
            NO_CLICK,
            INVALID,
            BARRED,
            (
                Refused::Absent,
                "This computer has no microphone or no camera.",
            ),
            (
                Refused::Busy,
                "Another recording is in front of the person, asked for by this plugin or by another.",
            ),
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
                things: vec![thing(
                    json!({ "attached": "attachments/recording-1a2b3c4d.m4a" }),
                )],
                print: None,
                review: None,
            },
        }]
    }
}
