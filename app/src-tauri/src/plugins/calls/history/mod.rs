mod answer;
mod compared;
mod filed;
mod outside;
pub(crate) mod returned;

pub use answer::answer;
pub(crate) use answer::named_then;
#[cfg(test)]
pub(crate) use answer::tests;

pub(crate) const READ: &str = "history.read";
const KEEP: &str = "history.keep";
const RESTORE: &str = "history.restore";
const DOCS: &str = "docs.read";
const PRIVATE: &str = "docs.private";

const A_PAGE: usize = 50;
