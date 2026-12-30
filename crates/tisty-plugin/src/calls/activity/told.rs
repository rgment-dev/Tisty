use serde_json::json;

use super::*;
use crate::calls::Refused;
use crate::calls::contract::{Described, Example, Made, Text};
use crate::calls::things::Maker;
use crate::calls::things::told::{AT, DENIED, DOC, INVALID, NEXT};

fn thing(said: serde_json::Value) -> Thing {
    serde_json::from_value(said).expect("the example is a thing")
}

pub(in crate::calls) fn all(made: &mut Made) -> Result<(), String> {
    made.method::<ActivityGet>()?;
    Ok(())
}

impl Described for ActivityGet {
    const TEXT: Text = Text {
        summary: "Tells what happened to some things: how often each changed, was read or run, and by whom.",
        description: "It needs what reading each thing needs. Day by day, with no gaps. They are facts, and what Tisty thinks of them comes apart in notes, score and parts. Runs and reads are kept for thirty days, and only those of this computer. Nothing is told of the time the plugin could not have read a thing, and what is not known is null, never zero. One that is not there or is out of reach comes with a null activity, and any other refusal is of the whole call.",
        result: "activities",
        refusals: &[
            DENIED,
            INVALID,
            (Refused::TooBig, "It asks for too many days."),
            (
                Refused::Unfit,
                "Tisty keeps no activity of one of those kinds of thing.",
            ),
        ],
        limits: &[],
        ..NEXT
    };

    fn examples() -> Vec<Example<Activities>> {
        vec![Example {
            name: "One day of a document",
            args: json!({ "of": [{ "doc": DOC }], "from": "2026-12-21", "to": "2026-12-21" }),
            value: Activities {
                items: vec![ActivityItem {
                    of: thing(json!({ "doc": DOC })),
                    activity: Some(Activity {
                        since: None,
                        unseen: vec![],
                        days: vec![ActivityDay {
                            day: "2026-12-21".to_owned(),
                            changes: Some(2),
                            reads: None,
                            runs: None,
                            failed: None,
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
                            ended: None,
                            code: None,
                            took_ms: None,
                        }],
                        now: vec![],
                        notes: vec![],
                        score: None,
                        parts: vec![],
                        versions: vec![],
                    }),
                }],
            },
        }]
    }
}
