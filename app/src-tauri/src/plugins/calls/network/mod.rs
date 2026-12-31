#[cfg(tisty_flag = "plugin_api_next")]
mod answer;
pub(crate) mod fetch;

#[cfg(tisty_flag = "plugin_api_next")]
pub(crate) use answer::answer;
