use tisty_core::Paths;
use tisty_core::api::links::links::{self, Brain, Round};

pub(in crate::mcp) fn base(paths: &Paths) -> Option<Brain> {
    links::kept_up(paths, Round::Looking)?;
    Brain::looked_at(paths.cache())
}
