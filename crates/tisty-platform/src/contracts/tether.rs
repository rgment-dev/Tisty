use std::process::Child;

/// Dropping it ends the child and all it started.
pub trait Tie: Send {
    /// Lets go of what is left running and ends none of it.
    fn loosed(self: Box<Self>);
}

pub type Tied = Box<dyn Tie>;

/// Holds a program with all it starts, so none of it outlives the run that asked for it, nor Tisty, however Tisty ends:
/// short of what a program puts out of its own reach on purpose, by a service of the system or a session of its own.
/// Only for a child of `Processes::alone`.
pub trait Tether {
    /// Dropping what this gives ends the child and whatever it started, unless it is loosed first.
    fn tethered(&self, child: &Child) -> std::io::Result<Tied>;
    /// Ends all still held as Tisty quits. Nothing where the system does it by itself.
    fn let_go_of_all(&self) {}
}
