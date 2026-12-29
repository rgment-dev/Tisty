use std::process::Command;

use tisty_talks::open::Held;

/// Starts a program that stays, held from its first line with all it starts, so none of it outlives Tisty however Tisty ends.
/// What it asks the system to start for it is the system's and not its own: an app it opens, a task it schedules.
pub trait Lead {
    /// One that cannot be held does not run.
    fn led(&self, command: Command) -> std::io::Result<Held>;
}
