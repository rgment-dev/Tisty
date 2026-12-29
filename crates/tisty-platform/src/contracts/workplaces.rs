use std::io;
use std::path::Path;
use std::process::Command;

/// What has to live until the program starts, for the folder to still be the one looked at.
pub type Kept = Box<dyn Send>;

/// Starting a program in a folder that others write in.
pub trait Workplaces {
    /// `command`, working in `real` and nowhere else: a folder with every link followed that, swapped for another at any
    /// moment, is refused and never entered. Nothing there runs for sharing its name with a program of the system.
    fn working_in(&self, command: Command, real: &Path) -> io::Result<(Command, Kept)>;
}
