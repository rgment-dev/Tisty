pub(crate) mod agents;
#[cfg(tisty_flag = "plugin_api_next")]
pub(crate) mod aside;
pub(crate) mod changed;
#[cfg(tisty_flag = "plugin_api_next")]
pub(crate) mod files;
#[cfg(tisty_flag = "plugin_api_next")]
pub(crate) mod hanging;
pub(crate) mod letting;
pub(crate) mod linked;
pub(crate) mod linked_places;
pub(crate) mod opening;
#[cfg(tisty_flag = "plugin_api_next")]
pub(crate) mod placed;
#[cfg(tisty_flag = "plugin_api_next")]
pub(crate) mod reviews;
pub(crate) mod run_once;
#[cfg(tisty_flag = "plugin_api_next")]
pub(crate) mod scripts;
// Whole, and only links go through it yet: each other way out does as it is connected.
#[allow(dead_code)]
pub(crate) mod sends;
#[cfg(tisty_flag = "plugin_api_next")]
pub(crate) mod sign_in;
#[cfg(tisty_flag = "plugin_api_next")]
pub(crate) mod site;
pub(crate) mod tasks;
#[cfg(tisty_flag = "plugin_api_next")]
pub(crate) mod versions;
pub(crate) mod words;
pub(crate) mod writing;

/// Lets the plugin in to a call as its yes comes, for what it was allowed may be gone by then.
pub(crate) type LetIn<'a> =
    &'a dyn Fn(
        tisty_plugin::bridge::Method,
    ) -> Result<crate::plugins::Pass, tisty_plugin::calls::Refused>;

/// Who holds something waiting for a yes, with the private folder and the plugin that will not be there to have it.
pub(crate) const HEARS_ONE_IS_GONE: &[fn(&std::path::Path, &str)] = &[
    linked::disown,
    |_, plugin| agents::resolve::disown(plugin),
    |_, plugin| agents::write::disown(plugin),
    |_, plugin| agents::hooks::disown(plugin),
    #[cfg(tisty_flag = "plugin_api_next")]
    |_, plugin| aside::disown(plugin),
];
