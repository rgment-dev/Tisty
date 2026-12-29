use serde_json::Value;
use tisty_plugin::calls::{Fault, Refused};

use super::Asked;

pub fn answer(_: &Asked<'_>) -> Result<Value, Fault> {
    Err(Refused::Unknown.into())
}
