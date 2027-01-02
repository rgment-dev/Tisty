use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

pub mod agents;
mod answers;
mod asked;
pub mod asks;
#[cfg(feature = "contract")]
pub mod block;
pub mod blocks;
#[cfg(feature = "contract")]
pub mod cards;
pub mod changes;
pub mod computer;
#[cfg(feature = "contract")]
pub mod contract;
pub mod docs;
#[cfg(feature = "contract")]
pub mod events;
pub mod fault;
#[cfg(feature = "contract")]
pub mod folder;
#[cfg(feature = "contract")]
pub mod heard;
mod held;
pub mod items;
mod lacks;
pub mod linked;
pub mod links;
mod maybe;
pub mod own;
#[cfg(feature = "contract")]
pub mod permissions;
mod refused;
#[cfg(feature = "contract")]
pub mod round;
mod saving;
pub mod search;
#[cfg(feature = "contract")]
pub mod share;
pub mod sheets;
pub mod tasks;
pub mod trees;
#[cfg(feature = "contract")]
pub mod ui;

pub mod activity;
pub mod clock;
pub mod device;
pub mod drafts;
pub mod files;
pub mod filing;
pub mod history;
pub mod live;
pub mod mirror;
pub mod narrowed;
pub mod network;
pub mod noticed;
pub mod reviews;
pub mod scripts;
pub mod secrets;
pub mod settings;
pub mod store;
#[cfg(tisty_flag = "plugin_talks")]
pub mod talks;
pub mod tending;
pub mod texts;
pub mod things;
pub mod views;

pub use answers::{Answer, Answered, Listed, Partly};
pub use fault::{Cause, Fault, Reason};
pub use held::{Count, Day, Few, Id, Line, Mark, Sought, Text, WholeDay, Words, plain};
pub use lacks::{Ask, By, FOLDERS, HOSTS, Lacks, LacksData};
pub use maybe::{Change, Maybe};
pub use refused::Refused;
pub use saving::SaveKind;

pub trait Call: DeserializeOwned {
    const NAME: &'static str;
    type Value: Serialize;
}

pub const ROUNDS_A_DAY: u32 = 30;
pub const ROUNDS_APART_MS: u64 = 60_000;
pub const LONGEST_WAIT_MS: u64 = 10_000;
pub const MOST_RUNNING_EACH: usize = 4;
pub const LONGEST_MESSAGE: usize = 1_000_000;
pub const MOST_PER_SECOND: usize = 200;
pub const MOST_AT_ONCE: usize = 32;

pub fn read<C: Call>(args: &Value) -> Result<C, Fault> {
    let args = args.as_object().ok_or(Refused::Invalid)?;
    Ok(C::deserialize(asked::Asked::of(args))?)
}

pub fn json<T: Serialize>(value: &T) -> Result<Value, Refused> {
    serde_json::to_value(value).map_err(|_| Refused::Invalid)
}

pub fn text_arg<'a>(args: &'a Value, key: &str) -> Result<Option<&'a str>, Refused> {
    match &args[key] {
        Value::Null => Ok(None),
        Value::String(said) => Ok(Some(said)),
        _ => Err(Refused::Invalid),
    }
}

#[cfg(test)]
#[path = "calls_test.rs"]
mod tests;
