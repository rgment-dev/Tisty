use serde_json::json;

use super::*;
use crate::calls::Refused;
use crate::calls::contract::{Described, Example, Text, Who};

impl Described for SyncCheck {
    const TEXT: Text = Text {
        summary: "Tells how this computer syncs and when it last did.",
        description: "It never tells where, with whom or under which account.",
        who: Who::Tisty,
        since: "1.0",
        result: "state",
        refusals: &[(Refused::Denied, "The plugin lacks the permission.")],
        limits: &[],
    };

    fn examples() -> Vec<Example<<Self as Call>::Value>> {
        vec![Example {
            name: "Through a folder",
            args: json!({}),
            value: SyncState {
                mode: SyncMode::Folder,
                last_at: Some("2026-12-21T09:30:00Z".to_owned()),
            },
        }]
    }
}

impl Described for PlatformListWsl {
    const TEXT: Text = Text {
        summary: "Lists every Linux the person has on Windows.",
        description: "It reads what is registered and what runs, and starts none.",
        who: Who::Tisty,
        since: "1.0",
        result: "distros",
        refusals: &[
            (Refused::Denied, "The plugin lacks the permission."),
            (Refused::Absent, "This computer is not on Windows."),
        ],
        limits: &[],
    };

    fn examples() -> Vec<Example<<Self as Call>::Value>> {
        vec![Example {
            name: "One that is asleep",
            args: json!({}),
            value: Listed::whole(vec![WslDistro {
                id: "{6f1c2c0e-5a55-4b7e-9d37-0d3f4b9b8a10}".to_owned(),
                name: "Ubuntu-24.04".to_owned(),
                running: false,
            }]),
        }]
    }
}

#[cfg(not(tisty_flag = "plugin_api_next"))]
const FETCH: &str = "Tisty sends it, since a frame reaches nothing by itself. A redirect is followed only to another approved host, and with a secret only to its own: to any other, the answer is the redirect itself, with its location. One that fails may have reached the host all the same, so think before sending it again.";
#[cfg(tisty_flag = "plugin_api_next")]
const FETCH: &str = "Tisty sends it, since a frame reaches nothing by itself. A redirect is followed only to another approved host, and with a secret only to its own: to any other, the answer is the redirect itself, with its location. A GET or a HEAD that gets no whole answer goes again by itself, twice at most and within the same time. Anything else goes once, and may have reached the host though it fails, so think before sending it again. A file goes as files.read would give its bytes, with passwords and keys always covered, even those the person let the plugin read as they are. One they said to leave out is refused. Once a plugin has talked with an agent, the person sees each request whole and lets it out, and so with each place it is sent on to, however long they take, and none goes again by itself. A no to one of those leaves the redirect as the answer, since the request before it did go.";
#[cfg(not(tisty_flag = "plugin_api_next"))]
const UNFIT: &str = "The person has not saved the secret, or saved it for another host.";
#[cfg(tisty_flag = "plugin_api_next")]
const UNFIT: &str = "The person has not saved the secret, or saved it for another host. Or a site they gave at home is not where it was, or shows another certificate: network.askSite asks them again. Or the account is not signed in to any more: network.signIn asks them to. Or the file to send is where a program keeps passwords or keys, or lies outside its place by a link.";
#[cfg(not(tisty_flag = "plugin_api_next"))]
const WRONG: &str = "The address is not one, a header is Tisty's to say or passes a limit, GET or HEAD has a body, or the secret is not in the settings, is for another host, goes in a header the call already gives, or in one no server reads a key from.";
#[cfg(tisty_flag = "plugin_api_next")]
const WRONG: &str = "The address is not one, a header is Tisty's to say or passes a limit, GET or HEAD has a body, or the secret is not in the settings, is for another host, goes in a header the call already gives, or in one no server reads a key from. Or an account goes beside a secret or a header with a key, more than one of body, bytes, file and parts comes, bytes is no base64, a part has none or several of text, bytes and file, a form comes with a content-type of the plugin's, waitSeconds is out of its limits, or after goes beside anything but url, account and secret.";
#[cfg(not(tisty_flag = "plugin_api_next"))]
const HEAVY: &str = "What it sends passes the limit.";
#[cfg(tisty_flag = "plugin_api_next")]
const HEAVY: &str = "What it sends passes the limit: sentBytes for body and for the text of a part, and broughtBytes for the files and the parts of a form together.";
#[cfg(not(tisty_flag = "plugin_api_next"))]
const CROWDED: &str = "Two requests of the plugin are under way, or four of every plugin together.";
#[cfg(tisty_flag = "plugin_api_next")]
const CROWDED: &str = "Two requests of the plugin are under way, or four of every plugin together. Those with waitSeconds past answerMs are counted apart: one of the plugin, and four together.";
#[cfg(not(tisty_flag = "plugin_api_next"))]
const LATE: &str = "There was no whole answer within answerMs, or the host could not be reached.";
#[cfg(tisty_flag = "plugin_api_next")]
const LATE: &str = "There was no whole answer within answerMs, or waitSeconds when it is given, or the host could not be reached.";

impl Described for NetworkFetch {
    const MAY_ASK: bool = cfg!(tisty_flag = "plugin_api_next");
    const TEXT: Text = Text {
        summary: "Sends a request to a host the person approved.",
        description: FETCH,
        who: Who::Tisty,
        since: "1.0",
        result: "answer",
        refusals: &[
            (
                Refused::Denied,
                "The plugin lacks the permission, or the host is not one the person approved.",
            ),
            (Refused::Invalid, WRONG),
            (Refused::Unfit, UNFIT),
            (Refused::TooBig, HEAVY),
            (Refused::Busy, CROWDED),
            (Refused::Failed, LATE),
            #[cfg(tisty_flag = "plugin_api_next")]
            (
                Refused::Missing,
                "What next said is not kept any more: ask for the address again. Or the file to send is not there.",
            ),
            #[cfg(tisty_flag = "plugin_api_next")]
            (
                Refused::Unapproved,
                "The person did not let the plugin read the place the file to send is in.",
            ),
            #[cfg(tisty_flag = "plugin_api_next")]
            (
                Refused::Barred,
                "The system does not let Tisty read the file to send.",
            ),
            #[cfg(tisty_flag = "plugin_api_next")]
            (
                Refused::NotRunning,
                "The file to send is in a Linux distribution that is not running.",
            ),
            #[cfg(tisty_flag = "plugin_api_next")]
            (
                Refused::Behind,
                "The file to send is only in a cloud, and has not come down to this computer.",
            ),
            #[cfg(tisty_flag = "plugin_api_next")]
            (
                Refused::Changed,
                "The file to send changed while it was read.",
            ),
            #[cfg(tisty_flag = "plugin_api_next")]
            (
                Refused::Declined,
                "The person did not let it out, or said no to so many in a row that they are no longer asked.",
            ),
        ],
        limits: &[
            ("answerMs", 8_000),
            ("sentBytes", LONGEST_SENT as u64),
            ("headers", MOST_HEADERS as u64),
            ("requests", 2),
            #[cfg(tisty_flag = "plugin_api_next")]
            ("bytesCharacters", crate::calls::files::LONGEST_BYTES as u64),
            #[cfg(tisty_flag = "plugin_api_next")]
            ("answerBytes", crate::calls::network::LONGEST_FETCHED as u64),
            #[cfg(tisty_flag = "plugin_api_next")]
            ("broughtBytes", super::LONGEST_BROUGHT as u64),
        ],
    };

    fn examples() -> Vec<Example<<Self as Call>::Value>> {
        let nothing = || Fetched {
            status: 200,
            headers: BTreeMap::from([("content-type".to_owned(), "application/json".to_owned())]),
            body: Body {
                text: "[]".to_owned(),
                cut: false,
            },
            #[cfg(tisty_flag = "plugin_api_next")]
            content: None,
            #[cfg(tisty_flag = "plugin_api_next")]
            next: None,
            #[cfg(tisty_flag = "plugin_api_next")]
            veiled: 0,
        };
        vec![
            Example {
                name: "A page that is there",
                args: json!({ "url": "https://api.example.com/stops", "headers": { "accept": "application/json" } }),
                value: nothing(),
            },
            Example {
                name: "With a secret the person saved",
                args: json!({ "url": "https://api.example.com/mine", "secret": { "as": "bearer", "setting": "token" } }),
                value: nothing(),
            },
            #[cfg(tisty_flag = "plugin_api_next")]
            Example {
                name: "A picture, from a server that takes long",
                args: json!({ "url": "https://maps.example.com/tile.png", "form": "bytes", "waitSeconds": 60 }),
                value: Fetched {
                    headers: BTreeMap::from([("content-type".to_owned(), "image/png".to_owned())]),
                    body: Body {
                        text: String::new(),
                        cut: false,
                    },
                    content: Some(crate::calls::files::FileContent::Bytes {
                        bytes: "iVBORw0KGgo=".to_owned(),
                    }),
                    ..nothing()
                },
            },
            #[cfg(tisty_flag = "plugin_api_next")]
            Example {
                name: "A form with a file",
                args: json!({
                    "url": "https://api.example.com/photos",
                    "method": "POST",
                    "parts": [
                        { "name": "title", "text": "Lima" },
                        { "name": "photo", "file": { "place": "inbox", "file": "2026/lima.jpg" } },
                    ],
                }),
                value: nothing(),
            },
        ]
    }
}
