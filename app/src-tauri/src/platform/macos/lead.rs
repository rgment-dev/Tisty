use std::io::{Result, Write};
use std::os::unix::process::CommandExt;
use std::process::{Child, Command, Stdio};

use tisty_platform::Processes;
use tisty_talks::open::{Held, Leash};

use crate::platform::{Current, Lead};

const GUARD: &str = include_str!("lead_guard.sh");
/// Told to the agent and handed down by it to all it starts, so one that left its group and lost its parent is known still.
const MARK: &str = "TISTY_LEASH";

/// A shell apart from Tisty that knows what the agent runs, and ends it all when Tisty lets go of its input or is gone.
struct Guard {
    shell: Child,
    group: u32,
}

impl Guard {
    fn posted(mark: &str) -> Result<Child> {
        Command::new("/bin/sh")
            .args(["-c", GUARD, "tisty-guard", mark])
            .env_clear()
            .process_group(0)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
    }

    fn told(&mut self, line: &str) -> Result<()> {
        match &mut self.shell.stdin {
            Some(into) => writeln!(into, "{line}"),
            None => Ok(()),
        }
    }
}

impl Leash for Guard {
    fn count(&mut self) {
        let _ = self.told("");
    }
}

impl Drop for Guard {
    fn drop(&mut self) {
        drop(self.shell.stdin.take());
        let ended = self.shell.wait().is_ok_and(|how| how.success());
        // Somebody ended the guard before its time: its group at least goes, which is all that is known without it.
        if !ended {
            Current.left_behind(self.group);
        }
    }
}

impl Lead for Current {
    fn led(&self, mut command: Command) -> Result<Held> {
        // Posted first: were Tisty to end between the two, the guard finds nobody named and leaves.
        let mark = ulid::Ulid::generate().to_string();
        let mut shell = Guard::posted(&format!("{MARK}={mark}"))?;
        command.process_group(0).env(MARK, mark);
        let mut child = match command.spawn() {
            Ok(child) => child,
            Err(why) => {
                drop(shell.stdin.take());
                let _ = shell.wait();
                return Err(why);
            }
        };
        let group = child.id();
        let mut guard = Guard { shell, group };
        if let Err(why) = guard.told(&group.to_string()) {
            drop(guard);
            let _ = child.kill();
            let _ = child.wait();
            return Err(why);
        }
        Ok(Held {
            child,
            leash: Box::new(guard),
        })
    }
}
