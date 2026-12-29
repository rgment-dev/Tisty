use serde_json::json;

use super::*;
use crate::calls::Refused;
use crate::calls::contract::{Described, Example, Made, Text, Who};
use crate::calls::things::Outcome;
use crate::calls::things::told::{DENIED, NEXT};

pub(in crate::calls) fn all(made: &mut Made) -> Result<(), String> {
    made.method::<ClockSet>()?;
    made.method::<ClockRang>()?;
    Ok(())
}

impl Described for ClockSet {
    const TEXT: Text = Text {
        summary: "Asks Tisty to wake the plugin at a time, once or again and again, or to stop.",
        description: "The person sees it in Settings.",
        result: "set",
        refusals: &[
            DENIED,
            (
                Refused::Invalid,
                "The time is past and does not repeat, or an argument is missing, unknown or not well formed.",
            ),
            (Refused::Unfit, "It repeats more often than Tisty wakes."),
            (Refused::Full, "The plugin has too many."),
        ],
        limits: &[],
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

impl Described for ClockRang {
    const TEXT: Text = Text {
        summary: "Tells the plugin that a time it asked for has come.",
        description: "With no page open, Tisty opens the one out of sight. What passed while Tisty was closed comes when it opens.",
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
