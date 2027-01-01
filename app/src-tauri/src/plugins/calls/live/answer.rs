use serde_json::Value;
use tisty_plugin::calls::{Fault, Refused};

use crate::plugin_next::Asked;

/// The page watches through its own window, which alone knows when it is gone: nothing gets here by itself.
pub fn answer(_: &Asked<'_>) -> Result<Value, Fault> {
    Err(Refused::Unknown.into())
}
