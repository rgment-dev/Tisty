use crate::calls::Refused;
use crate::calls::contract::{Text, Who};

pub const ID: &str = "01JH2Z8Q4W3N7RV5KX0M9TCDEF";
pub const DOC: &str = "4nnctnme-0354";
pub const AT: &str = "2026-12-21T09:30:00Z";

pub const NEXT: Text = Text {
    summary: "",
    description: "",
    who: Who::Tisty,
    since: "1.1",
    result: "nothing",
    refusals: &[],
    limits: &[],
};

pub type Said = (Refused, &'static str);

pub const DENIED: Said = (Refused::Denied, "The plugin lacks the permission.");
pub const NO_CLICK: Said = (
    Refused::Denied,
    "The plugin lacks the permission, or the person pressed nothing right before.",
);
pub const INVALID: Said = (
    Refused::Invalid,
    "An argument is missing, unknown or not well formed.",
);
pub const MISSING: Said = (
    Refused::Missing,
    "What it names is not there, or is out of the reach of the plugin.",
);
pub const CHANGED: Said = (
    Refused::Changed,
    "It changed since the plugin read it, so nothing was written.",
);
pub const LOCKED: Said = (Refused::Locked, "It is locked, put away or closed.");
pub const BEHIND: Said = (
    Refused::Behind,
    "Another computer may hold something newer, or it has not come down from it yet.",
);
#[cfg(tisty_flag = "plugin_talks")]
pub const OFF: Said = (
    Refused::Off,
    "The person turned off in Settings what this needs.",
);
pub const BARRED: Said = (
    Refused::Barred,
    "The system does not let Tisty through to it.",
);
pub const BUSY: Said = (
    Refused::Busy,
    "Someone else is writing there right now, and still was after Tisty waited.",
);
pub const FULL: Said = (
    Refused::Full,
    "What the plugin may keep, or do in a while, is at its limit.",
);
