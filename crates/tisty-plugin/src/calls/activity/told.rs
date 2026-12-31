use serde_json::json;

use super::*;
use crate::calls::Refused;
use crate::calls::contract::{Described, Example, Made, Text};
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
        description: "It needs what reading each thing needs. Day by day, with no gaps. They are facts, and what Tisty thinks of them comes apart in notes, score and parts. Runs and reads are kept for thirty days, and only those of this computer. Nothing is told of the time the plugin could not have read a thing, and what is not known is null, never zero. One that is not there, is out of reach or is of a kind the plugin lacks the permission to read comes with a null activity. Any other refusal is of the whole call, and so is lacking the permission for everything asked for.",
        result: "activities",
        refusals: &[
            DENIED,
            INVALID,
            (
                Refused::TooBig,
                "It asks for over 366 days, or for over 1550 with those of every thing added up.",
            ),
            (
                Refused::Unfit,
                "Tisty keeps no activity of one of those kinds of thing.",
            ),
        ],
        limits: &[],
        ..NEXT
    };

    fn examples() -> Vec<Example<Activities>> {
        vec![
            Example {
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
                                stopped: None,
                                took_ms: None,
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
                                about: None,
                                stopped: None,
                            }],
                            slowest: vec![],
                            typical_ms: None,
                            slow_ms: None,
                            ends: vec![],
                            who: vec![],
                            about: vec![],
                            places: vec![],
                            now: vec![],
                            notes: vec![],
                            score: None,
                            parts: vec![],
                            versions: vec![],
                        }),
                    }],
                },
            },
            one_that_runs(),
        ]
    }
}

fn one_that_runs() -> Example<Activities> {
    let by = MadeBy {
        kind: Maker::Agent,
        name: Some("An agent".to_owned()),
    };
    let run = Deed {
        kind: DeedKind::Ran,
        at: AT.to_owned(),
        by: by.clone(),
        version: None,
        ended: Some(RunEnd::Ran),
        code: Some(2),
        took_ms: Some(40),
        about: Some("Bash".to_owned()),
        stopped: Some(true),
    };
    let share = |name: Option<&str>, kind| ActivityShare {
        name: name.map(str::to_owned),
        kind,
        times: 1,
        stopped: Some(1),
        took_ms: 40,
    };
    let runs = Activity {
        since: Some("2026-12-01T09:00:00Z".to_owned()),
        unseen: vec![],
        days: vec![ActivityDay {
            day: "2026-12-21".to_owned(),
            changes: Some(0),
            reads: None,
            runs: Some(1),
            failed: Some(0),
            stopped: Some(1),
            took_ms: Some(40),
            words: Some(12),
        }],
        latest: vec![run.clone()],
        slowest: vec![run],
        typical_ms: None,
        slow_ms: None,
        ends: vec![EndShare {
            ended: RunEnd::Ran,
            times: 1,
        }],
        who: vec![share(by.name.as_deref(), Some(by.kind))],
        about: vec![share(Some("Bash"), None)],
        places: vec![share(None, None)],
        now: vec![],
        notes: vec![ActivityNote {
            said: "It ended well 118 of 120 times.".to_owned(),
            tone: NoteTone::Plain,
        }],
        score: Some(4),
        parts: vec![ScorePart {
            name: "Reliability".to_owned(),
            said: "2 of 120 calls went through unchecked.".to_owned(),
            score: Some(4),
            advice: None,
        }],
        versions: vec![RunVersion {
            version: "v12".to_owned(),
            since: "2026-12-01T09:00:00Z".to_owned(),
            runs: 120,
            score: Some(4),
        }],
    };
    Example {
        name: "Something that runs, and a thing that is not there",
        args: json!({ "of": [{ "doc": DOC }, { "doc": "gone" }], "from": "2026-12-21", "to": "2026-12-21" }),
        value: Activities {
            items: vec![
                ActivityItem {
                    of: thing(json!({ "doc": DOC })),
                    activity: Some(runs),
                },
                ActivityItem {
                    of: thing(json!({ "doc": "gone" })),
                    activity: None,
                },
            ],
        },
    }
}
