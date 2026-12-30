use serde_json::json;

use super::*;
use crate::calls::Refused;
use crate::calls::contract::{Described, Example, Made, Text};
use crate::calls::things::told::{
    AT, BARRED, BEHIND, BUSY, CHANGED, DENIED, DOC, FULL, INVALID, LOCKED, MISSING, NEXT, NO_CLICK,
};
use crate::calls::things::{Maker, Outcome};

fn thing(said: serde_json::Value) -> Thing {
    serde_json::from_value(said).expect("the example is a thing")
}

pub(in crate::calls) fn all(made: &mut Made) -> Result<(), String> {
    made.method::<HistoryKeep>()?;
    made.method::<HistoryList>()?;
    made.method::<HistoryGet>()?;
    made.method::<HistoryCompare>()?;
    made.method::<HistoryRestore>()?;
    Ok(())
}

impl Described for HistoryKeep {
    const TEXT: Text = Text {
        summary: "Keeps a version of a document, a file or own data.",
        description: "The person sees what is kept in Settings, and may delete it there. That of a file stays on this computer.",
        result: "kept",
        refusals: &[
            DENIED,
            INVALID,
            MISSING,
            BEHIND,
            BUSY,
            FULL,
            (
                Refused::Unfit,
                "It is not something Tisty keeps versions of.",
            ),
        ],
        limits: &[],
        ..NEXT
    };

    fn examples() -> Vec<Example<Settled>> {
        vec![Example {
            name: "One with a name",
            args: json!({ "of": { "doc": DOC }, "name": "Before the cut" }),
            value: Settled {
                answer: Outcome::Done,
                things: vec![thing(json!({ "doc": DOC, "version": "v12" }))],
                print: None,
                review: None,
            },
        }]
    }
}

impl Described for HistoryList {
    const TEXT: Text = Text {
        summary: "Lists the versions there are of something, the latest first.",
        description: "It needs what reading the thing needs. Of a document of a type kept apart, as the diary, only with docs.private for it.",
        result: "versions",
        refusals: &[DENIED, INVALID, MISSING, BEHIND],
        limits: &[],
        ..NEXT
    };

    fn examples() -> Vec<Example<Listed<VersionCard>>> {
        vec![Example {
            name: "One version",
            args: json!({ "of": { "doc": DOC } }),
            value: Listed::whole(vec![VersionCard {
                of: thing(json!({ "doc": DOC, "version": "v12" })),
                name: Some("Before the cut".to_owned()),
                at: AT.to_owned(),
                bytes: 1_204,
                by: Some(MadeBy {
                    kind: Maker::Person,
                    name: None,
                }),
            }]),
        }]
    }
}

impl Described for HistoryGet {
    const TEXT: Text = Text {
        summary: "Reads what something said in one of its versions.",
        description: "It needs what reading the thing needs. Passwords and keys come covered when it was a file outside Tisty.",
        result: "version",
        refusals: &[
            DENIED,
            INVALID,
            MISSING,
            BEHIND,
            (Refused::Unfit, "It is not text."),
        ],
        limits: &[],
        ..NEXT
    };

    fn examples() -> Vec<Example<ThingRead>> {
        vec![Example {
            name: "A document as it was",
            args: json!({ "of": { "doc": DOC, "version": "v12" } }),
            value: ThingRead {
                of: thing(json!({ "doc": DOC, "version": "v12" })),
                text: "# Trip".to_owned(),
                print: "c01d".to_owned(),
                veiled: 0,
                next: None,
            },
        }]
    }
}

impl Described for HistoryCompare {
    const TEXT: Text = Text {
        summary: "Tells how two things differ, line by line.",
        description: "Versions, documents, files, own data or loose words, in any mix. It needs what reading each of them needs.",
        result: "differences",
        refusals: &[
            (Refused::Denied, "The plugin may not read one of them."),
            INVALID,
            MISSING,
            BARRED,
            BEHIND,
            (Refused::Unfit, "One of them is not text."),
            (
                Refused::TooBig,
                "One of them is larger than Tisty compares.",
            ),
        ],
        limits: &[],
        ..NEXT
    };

    fn examples() -> Vec<Example<Compared>> {
        vec![Example {
            name: "A version against what it says now",
            args: json!({ "was": { "doc": DOC, "version": "v12" }, "now": { "doc": DOC } }),
            value: Compared {
                items: vec![Difference {
                    change: LineChange::Added,
                    text: "Bring the map.".to_owned(),
                    was: None,
                    now: Some(4),
                }],
                endings: false,
                cut: false,
                veiled: 0,
                next: None,
            },
        }]
    }
}

impl Described for HistoryRestore {
    const TEXT: Text = Text {
        summary: "Proposes to go back to a version.",
        description: "It needs what reading the thing needs. Tisty shows the person how they differ, and they decide. What it says now is kept as one more version.",
        result: "restored",
        refusals: &[NO_CLICK, INVALID, MISSING, BARRED, CHANGED, LOCKED, BEHIND],
        limits: &[],
        ..NEXT
    };

    fn examples() -> Vec<Example<Settled>> {
        vec![Example {
            name: "The person said yes",
            args: json!({ "of": { "doc": DOC, "version": "v12" } }),
            value: Settled {
                answer: Outcome::Done,
                things: vec![thing(json!({ "doc": DOC }))],
                print: Some("c01d".to_owned()),
                review: None,
            },
        }]
    }
}
