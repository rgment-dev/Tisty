use serde_json::json;

use super::*;
use crate::calls::Refused;
use crate::calls::contract::{Described, Example, Made, Text};
use crate::calls::things::told::{FULL, INVALID, NEXT, NO_CLICK};

pub(in crate::calls) fn all(made: &mut Made) -> Result<(), String> {
    made.method::<NetworkAskSite>()?;
    made.method::<NetworkSignIn>()?;
    Ok(())
}

impl Described for NetworkAskSite {
    const TEXT: Text = Text {
        summary: "Asks the person for an address the plugin may connect to.",
        description: "They write it, or take the one proposed, and see it whole. Out on the internet it is https and needs network.site. This computer or their own network needs network.local, and may be http. Where it leads is looked at again each time something is sent. One already given is not asked again, unless the plugin has talked with an agent. Tisty's own is never given.",
        result: "site",
        refusals: &[
            NO_CLICK,
            INVALID,
            (
                Refused::Unfit,
                "The address proposed is not one Tisty connects to.",
            ),
            (
                Refused::Changed,
                "The plugin, or what it may do, changed while the person looked, or it asked again from another window, so no address was given.",
            ),
        ],
        limits: &[],
        ..NEXT
    };

    fn examples() -> Vec<Example<SiteGiven>> {
        vec![Example {
            name: "A server of theirs",
            args: json!({ "address": "https://notes.example.com", "why": "To publish what you choose." }),
            value: SiteGiven {
                answer: Outcome::Done,
                address: Some("https://notes.example.com/".to_owned()),
                local: false,
            },
        }]
    }
}

impl Described for NetworkSignIn {
    const TEXT: Text = Text {
        summary: "Lets the person sign in to an account of a service.",
        description: "Tisty opens their browser and keeps the key. The plugin never sees it, nor the password: it names the account in network.fetch, which needs no other permission for it. The key goes only to the hosts the manifest gives for that account, and the person sees them all. When a new version adds one, they sign in again before it goes there. Tisty renews the key while the service lets it. The plugin can do with the account all that the service lets that key do.",
        result: "account",
        refusals: &[
            NO_CLICK,
            (
                Refused::Invalid,
                "An argument is missing, unknown or not well formed, or signInAt is none of those the manifest names.",
            ),
            FULL,
            (
                Refused::Changed,
                "The plugin, or what it may do, changed before the person finished, or it asked again from another window, so no account was kept.",
            ),
        ],
        limits: &[],
        ..NEXT
    };

    fn examples() -> Vec<Example<SignedIn>> {
        vec![Example {
            name: "A calendar",
            args: json!({ "signInAt": "https://auth.example.com/authorize", "client": "calendar-plugin", "scopes": ["events.read"] }),
            value: SignedIn {
                answer: Outcome::Done,
                account: Some("a-1".to_owned()),
            },
        }]
    }
}
