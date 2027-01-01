use tisty_core::State;
use tisty_core::api::syncing::mirror::Lands;
use tisty_core::model::{FolderId, Kept};

pub(crate) const DOCS: &str = "docs.read";
pub(crate) const BACK: &str = "mirror.in";

/// What the mirrors ask of a plugin. They are told yes or no, and never what it was granted.
pub(crate) trait Mirrored {
    fn holds(&self, permission: &str) -> bool;

    /// What the plugin could not read by itself is not there for it, and a folder the person narrowed its reading to
    /// holds here too.
    fn reaches(&self, state: &State, kept: &Kept, permission: &str) -> bool;

    /// The same of what may be in a mirror already: what the person put away since stays in it, and there it waits.
    fn still_reaches(&self, state: &State, kept: &Kept, permission: &str) -> bool;

    /// Whether the plugin sees the folder of a mirror it set. One it does not see is as one that is not there: what is in
    /// a folder below it, which it may see, would tell that the one above holds it.
    fn still_sees(&self, state: &State, folder: FolderId, permission: &str) -> bool;

    /// Whether some permission of the mirrors lets the plugin see that a document is there.
    fn knows_of(&self, state: &State, kept: &Kept) -> bool;

    /// Whether a mirror goes on with a document that came by it. That takes no permission to read it, and gives none.
    fn goes_on_with(&self, state: &State, kept: &Kept) -> bool;

    /// Whether what a mirror of it brings may go to that folder: one that is there, not put away, not of an assistant, and
    /// where the person lets it bring.
    fn brings_to(&self, state: &State, lands: Lands) -> bool;
}
