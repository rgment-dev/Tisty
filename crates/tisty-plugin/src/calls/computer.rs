use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::docs::Body;
#[cfg(tisty_flag = "plugin_api_next")]
use super::files::{FileContent, LONGEST_BYTES};
#[cfg(tisty_flag = "plugin_api_next")]
use super::network::{AnswerForm, LONGEST_NEXT};
#[cfg(tisty_flag = "plugin_api_next")]
use super::things::{FileName, Thing};
use super::{Call, Listed, Maybe, Text};
#[cfg(tisty_flag = "plugin_api_next")]
use super::{Few, Line};

#[cfg(tisty_flag = "plugin_api_next")]
/// All a request brings in files and in the parts of a form.
pub const LONGEST_BROUGHT: usize = 20 * 1024 * 1024;
#[cfg(tisty_flag = "plugin_api_next")]
pub const MOST_PARTS: usize = 50;
#[cfg(tisty_flag = "plugin_api_next")]
pub const LONGEST_PART_NAME: usize = 200;
pub const LONGEST_URL: usize = 4_096;
pub const LONGEST_SENT: usize = 500_000;
pub const MOST_HEADERS: usize = 32;
const LONGEST_SETTING: usize = 40;
const LONGEST_NAME: usize = 200;
#[cfg(tisty_flag = "plugin_api_next")]
const LONGEST_ACCOUNT: usize = 40;

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct SyncCheck {}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[cfg_attr(
    feature = "contract",
    derive(schemars::JsonSchema),
    schemars(description = "How this computer syncs.")
)]
#[serde(rename_all = "kebab-case")]
pub enum SyncMode {
    #[cfg_attr(feature = "contract", schemars(description = "Through nothing."))]
    Off,
    #[cfg_attr(
        feature = "contract",
        schemars(description = "Through a folder the person chose.")
    )]
    Folder,
    #[cfg_attr(feature = "contract", schemars(description = "Through the cloud."))]
    Cloud,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[cfg_attr(
    feature = "contract",
    derive(schemars::JsonSchema),
    schemars(description = "How this computer syncs, and when it last did.")
)]
#[serde(rename_all = "camelCase")]
pub struct SyncState {
    #[cfg_attr(feature = "contract", schemars(description = "How it syncs."))]
    pub mode: SyncMode,
    #[cfg_attr(
        feature = "contract",
        schemars(description = "When it last did, or null when it never has or does not sync.")
    )]
    pub last_at: Option<String>,
}

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct PlatformListWsl {}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[cfg_attr(
    feature = "contract",
    derive(schemars::JsonSchema),
    schemars(description = "A Linux the person has on Windows.")
)]
pub struct WslDistro {
    #[cfg_attr(
        feature = "contract",
        schemars(description = "Its id, which stays when it is renamed.")
    )]
    pub id: String,
    #[cfg_attr(feature = "contract", schemars(description = "What it is called."))]
    pub name: String,
    #[cfg_attr(
        feature = "contract",
        schemars(description = "Whether it is running now. Asking never starts it.")
    )]
    pub running: bool,
}

#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq)]
#[cfg_attr(
    feature = "contract",
    derive(schemars::JsonSchema),
    schemars(description = "What a request does.")
)]
#[serde(rename_all = "UPPERCASE")]
pub enum Verb {
    Get,
    Head,
    Post,
    Put,
    Patch,
    Delete,
}

// Closed: a server says back what it finds in other headers, in its errors above all, and the plugin would read it there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[cfg_attr(
    feature = "contract",
    derive(schemars::JsonSchema),
    schemars(
        description = "A header that servers read a key from. In any other, one could tell it back."
    )
)]
#[serde(rename_all = "kebab-case")]
pub enum SecretHeader {
    Authorization,
    ApiKey,
    DdApiKey,
    OcpApimSubscriptionKey,
    PrivateToken,
    XAccessToken,
    XApiKey,
    XAuthToken,
    XFigmaToken,
    XGoogApiKey,
    XRapidapiKey,
    XRedmineApiKey,
    XShopifyAccessToken,
    XSubscriptionToken,
    XVaultToken,
    XiApiKey,
}

impl SecretHeader {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Authorization => "authorization",
            Self::ApiKey => "api-key",
            Self::DdApiKey => "dd-api-key",
            Self::OcpApimSubscriptionKey => "ocp-apim-subscription-key",
            Self::PrivateToken => "private-token",
            Self::XAccessToken => "x-access-token",
            Self::XApiKey => "x-api-key",
            Self::XAuthToken => "x-auth-token",
            Self::XFigmaToken => "x-figma-token",
            Self::XGoogApiKey => "x-goog-api-key",
            Self::XRapidapiKey => "x-rapidapi-key",
            Self::XRedmineApiKey => "x-redmine-api-key",
            Self::XShopifyAccessToken => "x-shopify-access-token",
            Self::XSubscriptionToken => "x-subscription-token",
            Self::XVaultToken => "x-vault-token",
            Self::XiApiKey => "xi-api-key",
        }
    }
}

#[derive(Debug, Deserialize)]
#[cfg_attr(
    feature = "contract",
    derive(schemars::JsonSchema),
    schemars(
        description = "How Tisty sends a secret the person saved, in a header of its own. The plugin names it and never sees it."
    )
)]
#[serde(tag = "as", rename_all = "kebab-case", deny_unknown_fields)]
pub enum SecretSent {
    #[cfg_attr(
        feature = "contract",
        schemars(description = "In authorization, after the word Bearer.")
    )]
    Bearer {
        #[cfg_attr(
            feature = "contract",
            schemars(description = "The id of a secret in the manifest's settings.")
        )]
        setting: Text<LONGEST_SETTING>,
    },
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "In authorization, as the password of a user, after the word Basic."
        )
    )]
    Basic {
        #[cfg_attr(
            feature = "contract",
            schemars(description = "The id of a secret in the manifest's settings.")
        )]
        setting: Text<LONGEST_SETTING>,
        #[cfg_attr(
            feature = "contract",
            schemars(description = "Whose password it is, with no colon in it.")
        )]
        user: Text<LONGEST_NAME>,
    },
    #[cfg_attr(
        feature = "contract",
        schemars(description = "As the whole of a header.")
    )]
    Header {
        #[cfg_attr(
            feature = "contract",
            schemars(description = "The id of a secret in the manifest's settings.")
        )]
        setting: Text<LONGEST_SETTING>,
        name: SecretHeader,
    },
}

#[cfg(tisty_flag = "plugin_api_next")]
/// One part of a form, with one of text, bytes and file.
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct SentPart {
    /// What the server calls the part.
    pub name: Line<LONGEST_PART_NAME>,
    /// What it says, up to 500 KB of text.
    #[serde(default)]
    pub text: Maybe<String>,
    /// What it holds, in base64.
    #[serde(default)]
    pub bytes: Maybe<Text<LONGEST_BYTES>>,
    /// The file it holds, as files.list names it.
    #[serde(default)]
    pub file: Maybe<Thing>,
    /// What the file is called, with its ending, which also tells its type. Left out, one of file keeps its own name, and text or bytes go as no file.
    #[serde(default)]
    pub file_name: Maybe<FileName>,
}

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct NetworkFetch {
    #[cfg_attr(
        all(feature = "contract", not(tisty_flag = "plugin_api_next")),
        schemars(
            description = "An https address, on its own port and with no user in it, of a host the person approved."
        )
    )]
    #[cfg_attr(
        all(feature = "contract", tisty_flag = "plugin_api_next"),
        schemars(
            description = "An https address, on its own port and with no user in it, of a host the person approved, or any address of a site they gave with network.askSite."
        )
    )]
    pub url: Text<LONGEST_URL>,
    #[serde(default)]
    #[cfg_attr(
        feature = "contract",
        schemars(description = "What the request does. Left out, it is GET.")
    )]
    pub method: Maybe<Verb>,
    #[serde(default)]
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "Up to 32 headers. Cookies, the host, the origin, the user agent and how the body travels are Tisty's to say, never the plugin's. Beside a secret, neither are Range and If-Range."
        )
    )]
    pub headers: Maybe<BTreeMap<String, String>>,
    #[serde(default)]
    #[cfg_attr(
        feature = "contract",
        schemars(description = "What to send, up to 500 KB of text. GET and HEAD take none.")
    )]
    pub body: Maybe<String>,
    #[serde(default)]
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "A secret of the plugin's settings to send with it. Only to the host that setting names, and a redirect to another is not followed. Where the answer repeats one of 20 characters or more, Tisty puts [secret] in its place."
        )
    )]
    pub secret: Maybe<SecretSent>,
    #[cfg(tisty_flag = "plugin_api_next")]
    #[serde(default)]
    #[cfg_attr(
        feature = "contract",
        schemars(
            extend("x-tisty-since" = "1.1"),
            description = "The account to send it with, as network.signIn named it. With the permission network.signIn alone. Its key goes in authorization, only to the hosts of that account in the manifest, and never beside a secret. Any redirect is the answer."
        )
    )]
    pub account: Maybe<Text<LONGEST_ACCOUNT>>,
    #[cfg(tisty_flag = "plugin_api_next")]
    #[serde(default)]
    #[cfg_attr(
        feature = "contract",
        schemars(
            extend("x-tisty-since" = "1.1"),
            description = "What to send in place of body, in base64, as an image or any other file. The plugin says its type in content-type."
        )
    )]
    pub bytes: Maybe<Text<LONGEST_BYTES>>,
    #[cfg(tisty_flag = "plugin_api_next")]
    #[serde(default)]
    #[cfg_attr(
        feature = "contract",
        schemars(
            extend("x-tisty-since" = "1.1"),
            description = "A file to send in place of body, as files.list names it: of a place, or kept inside Tisty. The plugin needs what files.read needs for it. Its type goes in content-type, unless the plugin says one."
        )
    )]
    pub file: Maybe<Thing>,
    #[cfg(tisty_flag = "plugin_api_next")]
    #[serde(default)]
    #[cfg_attr(
        feature = "contract",
        schemars(
            extend("x-tisty-since" = "1.1"),
            description = "The parts of a form to send in place of body, as a page sends one with files. Tisty says its content-type."
        )
    )]
    pub parts: Maybe<Few<SentPart, MOST_PARTS>>,
    #[cfg(tisty_flag = "plugin_api_next")]
    #[serde(default, rename = "waitSeconds")]
    #[cfg_attr(
        feature = "contract",
        schemars(
            extend("x-tisty-since" = "1.1"),
            range(min = 1, max = super::network::LONGEST_WAIT_SECONDS),
            description = "How long to wait for the whole answer, for a server that takes long. Left out, answerMs."
        )
    )]
    pub wait_seconds: Maybe<u32>,
    #[cfg(tisty_flag = "plugin_api_next")]
    #[serde(default)]
    #[cfg_attr(
        feature = "contract",
        schemars(
            extend("x-tisty-since" = "1.1"),
            description = "The form to give the answer in, as content. Left out, it comes only as body."
        )
    )]
    pub form: Maybe<AnswerForm>,
    #[cfg(tisty_flag = "plugin_api_next")]
    #[serde(default)]
    #[cfg_attr(
        feature = "contract",
        schemars(
            extend("x-tisty-since" = "1.1"),
            description = "What next said, for the part that follows, beside the same url, account and secret and nothing else. Nothing is sent again: Tisty kept the answer."
        )
    )]
    pub after: Maybe<Text<LONGEST_NEXT>>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[cfg_attr(
    feature = "contract",
    derive(schemars::JsonSchema),
    schemars(description = "What a server answered.")
)]
pub struct Fetched {
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "The status it gave. One that says something went wrong there is an answer too, not an error."
        )
    )]
    pub status: u16,
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "Of its headers, only content-type, etag, last-modified, link, location and retry-after."
        )
    )]
    pub headers: BTreeMap<String, String>,
    #[cfg_attr(feature = "contract", schemars(description = "What it said, as text."))]
    pub body: Body,
    #[cfg(tisty_flag = "plugin_api_next")]
    #[cfg_attr(
        feature = "contract",
        schemars(
            extend("x-tisty-since" = "1.1"),
            description = "What it said, in the form asked for, and then body is empty. Null when no form was asked for, or when the answer does not come in it, passes answerBytes, or passes the 8 MB that markdown, events and data take: body tells then what it said."
        )
    )]
    pub content: Option<FileContent>,
    #[cfg(tisty_flag = "plugin_api_next")]
    #[cfg_attr(
        feature = "contract",
        schemars(
            extend("x-tisty-since" = "1.1"),
            description = "What to send back as after for the part that follows, within five minutes of the first, or null when this is the last."
        )
    )]
    pub next: Option<String>,
    #[cfg(tisty_flag = "plugin_api_next")]
    #[cfg_attr(
        feature = "contract",
        schemars(
            extend("x-tisty-since" = "1.1"),
            description = "How many passwords or keys went covered in the files it sent. Tisty looks for none in a file that is no text, so that one counts none."
        )
    )]
    pub veiled: u32,
}

impl Call for SyncCheck {
    const NAME: &'static str = "sync.check";
    type Value = SyncState;
}

impl Call for PlatformListWsl {
    const NAME: &'static str = "platform.listWsl";
    type Value = Listed<WslDistro>;
}

impl Call for NetworkFetch {
    const NAME: &'static str = "network.fetch";
    type Value = Fetched;
}

#[cfg(feature = "contract")]
mod told;
