use serde_json::json;

use super::*;
use crate::calls::contract::{Described, Example, Made, Text};
use crate::calls::things::told::{DENIED, INVALID, NEXT};

pub(in crate::calls) fn all(made: &mut Made) -> Result<(), String> {
    made.method::<SettingsCheck>()
}

impl Described for SettingsCheck {
    const TEXT: Text = Text {
        summary: "Tells whether a page of the settings of Tisty is on, off or waiting for the person.",
        description: "Only that, and never why nor what is in it. Of agents it is what Tisty itself adds to the agents of this computer, and of notices, whether the person lets Tisty show them on the screen, whatever the system says. The other pages have nothing to turn on or off, so they have no state.",
        result: "checked",
        refusals: &[DENIED, INVALID],
        ..NEXT
    };

    fn examples() -> Vec<Example<SectionChecked>> {
        vec![
            Example {
                name: "One that waits for the person",
                args: json!({ "section": "agents" }),
                value: SectionChecked {
                    state: Some(SectionState::Asks),
                },
            },
            Example {
                name: "One with nothing to turn on",
                args: json!({ "section": "storage" }),
                value: SectionChecked { state: None },
            },
        ]
    }
}
