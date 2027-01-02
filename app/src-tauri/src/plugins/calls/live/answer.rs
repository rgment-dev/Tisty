use serde_json::Value;
use tisty_plugin::calls::{Fault, Refused};

use crate::plugins::asking::called::Called;

/// The page watches through its own window, which alone knows when it is gone: nothing gets here by itself.
pub fn answer(_: &Called<'_>) -> Result<Value, Fault> {
    Err(Refused::Unknown.into())
}
