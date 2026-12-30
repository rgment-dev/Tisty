use std::path::Path;

/// Whether the system says by itself what changes in a folder. Where it does not, somebody has to go and look.
pub trait FolderNotices {
    /// Whether the folders that hold one it gives notice of cannot be renamed meanwhile.
    const HOLDS_THOSE_ABOVE: bool;

    /// Given the folder's real path, with no link left in it. When in doubt, no: looking always works.
    fn gives_notice(&self, at: &Path) -> bool;
}
