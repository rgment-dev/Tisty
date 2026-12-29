use std::io;
use std::path::Path;
use std::process::Command;

use crate::contracts::workplaces::Kept;
use crate::{Current, Workplaces};

// Looked at once inside, where no swap reaches any more. Refused, it ends by a signal: a code would pass for the program's.
const ENTER: &str = "cd -- \"$1\" 2>/dev/null && [ \"$(pwd -P)\" = \"$1\" ] || kill -s KILL $$; \
     shift; exec \"$@\"";

impl Workplaces for Current {
    fn working_in(&self, command: Command, real: &Path) -> io::Result<(Command, Kept)> {
        if std::fs::canonicalize(real)? != real || !real.is_dir() {
            return Err(io::ErrorKind::NotADirectory.into());
        }
        let mut entering = Command::new("/bin/sh");
        entering
            .args(["-c", ENTER, "sh"])
            .arg(real)
            .arg(command.get_program())
            .args(command.get_args());
        for (name, value) in command.get_envs() {
            match value {
                Some(value) => entering.env(name, value),
                None => entering.env_remove(name),
            };
        }
        Ok((entering, Box::new(())))
    }
}

#[cfg(test)]
#[path = "workplaces_test.rs"]
mod tests;
