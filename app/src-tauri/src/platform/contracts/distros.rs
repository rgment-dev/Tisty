use crate::wiring::places::{DistroHome, Os, Registered};

/// The WSL distributions where assistants live.
pub trait Distros {
    /// The system the assistants on this computer live on, which picks where each keeps its files.
    const OS: Os;

    /// Never starts a distribution: it only reads what is registered.
    fn registered(&self) -> Vec<Registered>;
    fn running(&self) -> Vec<String>;
    /// Whether the home belongs to the user Tisty writes as there, asked of the distro itself.
    fn owned_by(&self, name: &str, home: &DistroHome) -> bool;
    /// Starts one, since reading its files does not on every computer. Whether it answered.
    #[cfg(tisty_flag = "plugin_api_next")]
    fn starts(&self, name: &str) -> bool;
}
