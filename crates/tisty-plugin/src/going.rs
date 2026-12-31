use serde::Serialize;

#[cfg(tisty_flag = "plugin_api_next")]
mod next;
#[cfg(tisty_flag = "plugin_api_next")]
pub use next::{CALLS, IN_MANIFEST};

/// What the next major version lets go of. Every version of this one keeps it, and says what to use instead.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Going {
    #[serde(skip)]
    pub name: &'static str,
    /// The version of the API that first said it.
    pub since: &'static str,
    /// What to use in its place.
    pub instead: &'static str,
}

pub const PERMISSIONS: &str = "permissions";

/// Each goes in once Tisty answers what takes its place, whole: a warning with no way out helps nobody.
#[cfg(not(tisty_flag = "plugin_api_next"))]
pub const CALLS: &[Going] = &[];

/// What a manifest may no longer say then: a permission by its id, or a word by the list it is in.
#[cfg(not(tisty_flag = "plugin_api_next"))]
pub const IN_MANIFEST: &[(&str, Going)] = &[];
