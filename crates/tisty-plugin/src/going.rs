use serde::Serialize;

#[cfg(tisty_flag = "plugin_api_next")]
mod next;
#[cfg(tisty_flag = "plugin_api_next")]
pub use next::CALLS;

/// What something newer takes the place of. It keeps working in every Tisty 1, and since a version of the API there is something to use instead.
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

/// What a manifest says that something newer takes the place of: a permission by its id, or a word by the list it is in.
pub const IN_MANIFEST: &[(&str, Going)] = &[];
