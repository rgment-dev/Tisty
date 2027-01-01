pub(crate) mod agents;
pub(crate) mod changed;
pub(crate) mod linked;
pub(crate) mod linked_places;
#[cfg(tisty_flag = "plugin_api_next")]
pub(crate) mod placed;
pub(crate) mod run_once;
#[cfg(tisty_flag = "plugin_api_next")]
pub(crate) mod scripts;
#[cfg(tisty_flag = "plugin_api_next")]
pub(crate) mod sign_in;
#[cfg(tisty_flag = "plugin_api_next")]
pub(crate) mod site;

/// Who holds something waiting for a yes, with the private folder and the plugin that will not be there to have it.
pub(crate) const HEARS_ONE_IS_GONE: &[fn(&std::path::Path, &str)] = &[
    linked::disown,
    |_, plugin| agents::resolve::disown(plugin),
    |_, plugin| agents::write::disown(plugin),
    |_, plugin| agents::hooks::disown(plugin),
];
