use serde_json::json;

use super::*;
use crate::calls::contract::{Described, Example, Made, Text};
use crate::calls::things::told::{DENIED, DOC, ID, INVALID, NEXT};

fn thing(said: serde_json::Value) -> Option<Thing> {
    Some(serde_json::from_value(said).expect("the example is a thing"))
}

pub(in crate::calls) fn all(made: &mut Made) -> Result<(), String> {
    made.method::<StoreGetAll>()
}

impl Described for StoreGetAll {
    const TEXT: Text = Text {
        summary: "Reads what the plugin keeps, with what each hangs from.",
        description: "One name on every task it was kept for, or all there is, in pages. What hangs from something the plugin may not read, or that is in the trash, is left out as if it were not there.",
        result: "kept",
        refusals: &[DENIED, INVALID],
        limits: &[("itemsAtOnce", MOST_AT_ONCE as u64)],
        ..NEXT
    };

    fn examples() -> Vec<Example<Listed<StoreCard>>> {
        vec![Example {
            name: "The column of each card",
            args: json!({ "key": "column" }),
            value: Listed::whole(vec![
                StoreCard {
                    key: "column".to_owned(),
                    of: thing(json!({ "task": ID })),
                    value: json!("doing"),
                    synced: true,
                },
                StoreCard {
                    key: "column".to_owned(),
                    of: thing(json!({ "doc": DOC })),
                    value: json!("done"),
                    synced: false,
                },
            ]),
        }]
    }
}
