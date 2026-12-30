use std::process::Command;

use tisty_talks::open::Held;

/// Starts a program that stays, held from its first line with all it starts, so none of it outlives Tisty however Tisty ends.
/// What it asks the system to start for it is the system's and not its own, as a task it schedules. An app it opens is the
/// system's on macOS; on Windows it is the agent's, and ends with it. An agent set on getting away still may.
pub trait Lead {
    /// One that cannot be held does not run.
    fn led(&self, command: Command) -> std::io::Result<Held>;

    /// Whether one can be held at all on this version of the system.
    fn leads(&self) -> bool {
        true
    }

    /// Whether this process was started only to hold an agent for another, which is all it does then: back from here it is over.
    fn held_for_another(&self) -> bool {
        false
    }
}
