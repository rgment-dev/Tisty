use serde_json::json;

use super::*;
use crate::calls::Refused;
use crate::calls::contract::{Described, Example, Made, Text};
use crate::calls::things::told::{BARRED, FULL, MISSING, NEXT, NO_CLICK};

pub(in crate::calls) fn all(made: &mut Made) -> Result<(), String> {
    made.method::<ProcessesKeep>()?;
    Ok(())
}

impl Described for ProcessesKeep {
    const TEXT: Text = Text {
        summary: "Asks the person to approve a script once, so another program can run it from then on.",
        description: "They read it whole, and where it runs. If either changes they are asked again, and the approved one goes on running meanwhile. Any program of the computer may use the line it answers. With the plugin off or gone, the line does nothing and ends well.",
        result: "kept",
        refusals: &[
            NO_CLICK,
            (
                Refused::Invalid,
                "The name does not say what runs it, or the script would not be shown as it runs.",
            ),
            MISSING,
            BARRED,
            (
                Refused::Unfit,
                "Nothing on this computer runs that kind of script.",
            ),
            (
                Refused::TooBig,
                "The script is longer than Tisty shows whole.",
            ),
            FULL,
        ],
        limits: &[("scriptBytes", crate::calls::asks::SCRIPT_AT_MOST as u64)],
        ..NEXT
    };

    fn examples() -> Vec<Example<ScriptKept>> {
        vec![Example {
            name: "A script of one line",
            args: json!({ "name": "count.sh", "script": "wc -l notes.md" }),
            value: ScriptKept {
                answer: Outcome::Done,
                line: Some("tisty script s-9".to_owned()),
            },
        }]
    }
}
