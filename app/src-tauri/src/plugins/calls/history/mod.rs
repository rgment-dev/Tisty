mod answer;
mod compared;
mod filed;
mod outside;
pub(crate) mod returned;

pub use answer::answer;
#[cfg(test)]
pub(crate) use answer::tests;

pub(crate) const READ: &str = "history.read";
const KEEP: &str = "history.keep";
pub(crate) const RESTORE: &str = "history.restore";
const DOCS: &str = "docs.read";

const A_PAGE: usize = 50;
