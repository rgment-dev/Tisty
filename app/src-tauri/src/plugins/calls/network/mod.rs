#[cfg(tisty_flag = "plugin_api_next")]
mod asking;
pub(crate) mod fetch;

#[cfg(tisty_flag = "plugin_api_next")]
pub(crate) use asking::answer;
