use serde_json::json;

use super::*;
use crate::calls::Refused;
use crate::calls::contract::{Described, Example, Made, Text};
use crate::calls::things::Maker;
use crate::calls::things::told::{AT, DENIED, DOC, INVALID, MISSING, NEXT};

fn thing(said: serde_json::Value) -> Thing {
    serde_json::from_value(said).expect("the example is a thing")
}

pub(in crate::calls) fn all(made: &mut Made) -> Result<(), String> {
    made.method::<ActivityGet>()?;
    Ok(())
}

impl Described for ActivityGet {
    const TEXT: Text = Text {
        summary: "Tells what happened to something: how often it changed, was read or run, and by whom.",
        description: "It needs what reading the thing needs. Day by day, with no gaps. They are facts, and what Tisty thinks of them comes apart in notes. Runs and reads are kept for thirty days, and only those of this computer. Nothing is told of the time the plugin could not have read it.",
        result: "activity",
        refusals: &[
            DENIED,
            INVALID,
            MISSING,
            (Refused::TooBig, "It asks for too many days."),
            (
                Refused::Unfit,
                "Tisty keeps no activity of a thing of that kind.",
            ),
        ],
        limits: &[],
        ..NEXT
    };

    fn examples() -> Vec<Example<Activity>> {
        vec![Example {
            name: "One day of a document",
            args: json!({ "of": { "doc": DOC }, "from": "2026-12-21", "to": "2026-12-21" }),
            value: Activity {
                of: thing(json!({ "doc": DOC })),
                days: vec![ActivityDay {
                    day: "2026-12-21".to_owned(),
                    changes: 2,
                    reads: 0,
                    runs: 0,
                    failed: 0,
                    words: Some(310),
                }],
                latest: vec![Deed {
                    kind: DeedKind::Changed,
                    at: AT.to_owned(),
                    by: MadeBy {
                        kind: Maker::Person,
                        name: None,
                    },
                    version: Some("v12".to_owned()),
                    code: None,
                    took_ms: None,
                }],
                now: vec![],
                notes: vec![],
                score: None,
            },
        }]
    }
}
