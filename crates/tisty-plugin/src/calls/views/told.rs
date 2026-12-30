use serde_json::json;

use super::*;
use crate::calls::contract::{Described, Example, Made, Text, Who};
use crate::calls::things::told::NEXT;

pub(in crate::calls) fn all(made: &mut Made) -> Result<(), String> {
    made.method::<ViewChanged>()
}

impl Described for ViewChanged {
    const TEXT: Text = Text {
        summary: "Tells a view that stands beside what the person has open that they went to another.",
        description: "Only to a view opened with beside, whose hello brings the first one. It comes once for each change the plugin may know of, so going between two things it may not read tells nothing. Knowing which one it is gives no permission to read it.",
        who: Who::Plugin,
        result: "nothing",
        refusals: &[],
        limits: &[("timeoutMs", TOLD_WITHIN_MS)],
        ..NEXT
    };

    fn examples() -> Vec<Example<()>> {
        vec![
            Example {
                name: "The person opened another document",
                args: json!({ "near": "4nnctnme-0354" }),
                value: (),
            },
            Example {
                name: "Nothing the plugin may read is open",
                args: json!({}),
                value: (),
            },
        ]
    }
}
