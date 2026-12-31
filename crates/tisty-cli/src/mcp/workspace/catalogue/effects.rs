#[cfg(test)]
pub(in crate::mcp) use super::super::super::kept::effects::ONLY_READS;
pub(in crate::mcp) use super::super::super::kept::effects::{EFFECTS, Effect, only_reads};
use super::super::brain;

pub(crate) fn is_tool(name: &str) -> bool {
    known(name).is_some()
}

pub(crate) fn known(name: &str) -> Option<&'static str> {
    EFFECTS
        .iter()
        .find(|(named, _)| *named == name)
        .map(|(named, _)| *named)
}

pub(crate) fn writes(name: &str) -> bool {
    match EFFECTS.iter().find(|(named, _)| *named == name) {
        Some((_, effect)) => !matches!(effect, Effect::Reads | Effect::Looks),
        // A retired name is answered with the new one, and nothing is done.
        None => brain::moved(name).is_none(),
    }
}
