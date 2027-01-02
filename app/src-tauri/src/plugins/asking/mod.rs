pub(crate) mod agents;
pub(crate) mod aside;
pub(crate) mod called;
pub(crate) mod changed;
pub(crate) mod files;
pub(crate) mod hanging;
pub(crate) mod letting;
pub(crate) mod linked;
pub(crate) mod linked_places;
pub(crate) mod mirrors;
pub(crate) mod opening;
pub(crate) mod passing;
pub(crate) mod placed;
pub(crate) mod reviews;
pub(crate) mod run_once;
pub(crate) mod scripts;
pub(crate) mod sends;
pub(crate) mod sign_in;
pub(crate) mod site;
pub(crate) mod tasks;
pub(crate) mod versions;
pub(crate) mod words;
pub(crate) mod writing;

/// Lets the plugin in to a call as its yes comes, for what it was allowed may be gone by then.
pub(crate) type LetIn<'a> =
    &'a dyn Fn(
        tisty_plugin::bridge::Method,
    ) -> Result<crate::plugins::Pass, tisty_plugin::calls::Refused>;

/// The same for whoever left something waiting, who is looked up as the person decides.
pub(crate) type LetsIn = fn(
    &tisty_plugin::record::Installed,
    tisty_plugin::bridge::Method,
) -> Result<crate::plugins::Pass, tisty_plugin::calls::Refused>;

/// Who holds something waiting for a yes, with the private folder and the plugin that will not be there to have it.
pub(crate) const HEARS_ONE_IS_GONE: &[fn(&std::path::Path, &str)] = &[
    linked::disown,
    |_, plugin| agents::resolve::disown(plugin),
    |_, plugin| agents::write::disown(plugin),
    |_, plugin| agents::hooks::disown(plugin),
    |_, plugin| aside::disown(plugin),
];
