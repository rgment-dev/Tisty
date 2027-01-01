use std::path::Path;

use crate::plugins::asking;

/// This plugin is gone: whoever was asking the person something for it hears of it.
pub(crate) fn told(private: &Path, plugin: &str) {
    for hears in asking::HEARS_ONE_IS_GONE {
        hears(private, plugin);
    }
}
