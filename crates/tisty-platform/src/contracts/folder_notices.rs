use std::path::Path;

/// Whether the system says by itself what changes in a folder. Where it does not, somebody has to go and look.
pub trait FolderNotices {
    /// Given the folder's real path, with no link left in it. When in doubt, no: looking always works.
    fn gives_notice(&self, at: &Path) -> bool;
}
