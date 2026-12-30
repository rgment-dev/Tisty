use serde_json::json;

use super::*;
use crate::calls::Refused;
use crate::calls::contract::{Described, Example, Made, Text, Who};
use crate::calls::things::Outcome;
use crate::calls::things::told::{DENIED, INVALID, NEXT};

pub(in crate::calls) fn all(made: &mut Made) -> Result<(), String> {
    made.method::<ClockSet>()?;
    made.method::<ClockList>()?;
    made.method::<ClockRang>()?;
    Ok(())
}

impl Described for ClockSet {
    const TEXT: Text = Text {
        summary: "Asks Tisty to wake the plugin at a time, once or again and again, or to stop.",
        description: "The person sees it in Settings and may turn it off there: from then on it is declined, under that name. Only an open page sets the first one, so a plugin whose page nothing else opens says awake in its manifest. All the alarms of a plugin wake it a limited number of times a day, and what does not fit comes once the next day.",
        result: "set",
        refusals: &[
            DENIED,
            (
                Refused::Invalid,
                "The time is past and does not repeat, or an argument is missing, unknown or not well formed.",
            ),
            (
                Refused::Unfit,
                "It repeats more often than every fifteen minutes.",
            ),
            (Refused::Full, "The plugin has too many."),
        ],
        limits: &[
            ("alarmsMost", MOST_ALARMS as u64),
            ("ringsADay", MOST_RINGS_A_DAY as u64),
            ("minutesApart", LEAST_MINUTES_APART as u64),
        ],
        ..NEXT
    };

    fn examples() -> Vec<Example<Opened>> {
        vec![
            Example {
                name: "Every three days",
                args: json!({ "alarm": "water", "when": { "at": "2026-12-21T09:30", "every": { "count": 3, "unit": "day" } } }),
                value: Opened {
                    answer: Outcome::Done,
                },
            },
            Example {
                name: "No more",
                args: json!({ "alarm": "water", "when": null }),
                value: Opened {
                    answer: Outcome::Done,
                },
            },
        ]
    }
}

impl Described for ClockList {
    const TEXT: Text = Text {
        summary: "Lists the alarms the plugin has set.",
        description: "Its own and no other's. One that has come and does not repeat is not there, and one the person turned off is.",
        result: "alarms",
        refusals: &[DENIED, INVALID],
        limits: &[],
        ..NEXT
    };

    fn examples() -> Vec<Example<Listed<ClockAlarm>>> {
        vec![Example {
            name: "One that goes on, and one the person turned off",
            args: json!({}),
            value: Listed::whole(vec![
                ClockAlarm {
                    alarm: "water".to_owned(),
                    every: Some(ClockEvery {
                        count: Count(3),
                        unit: ClockUnit::Day,
                    }),
                    next: Some("2026-12-21T09:30".to_owned()),
                    off: false,
                },
                ClockAlarm {
                    alarm: "prune".to_owned(),
                    every: None,
                    next: None,
                    off: true,
                },
            ]),
        }]
    }
}

impl Described for ClockRang {
    const TEXT: Text = Text {
        summary: "Tells the plugin that a time it asked for has come.",
        description: "With no page open, Tisty opens the one out of sight. What passed while Tisty was closed comes when it opens. One that no page could hear is told again within minutes.",
        who: Who::Plugin,
        result: "nothing",
        refusals: &[],
        limits: &[("timeoutMs", RUNG_WITHIN_MS)],
        ..NEXT
    };

    fn examples() -> Vec<Example<()>> {
        vec![Example {
            name: "On time",
            args: json!({ "alarm": "water", "at": "2026-12-21T09:30", "late": false }),
            value: (),
        }]
    }
}
