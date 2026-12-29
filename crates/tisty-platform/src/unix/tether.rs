use std::collections::BTreeSet;
use std::io::Write;
use std::os::unix::process::CommandExt;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::{Mutex, MutexGuard, PoisonError};

use crate::{Current, Processes, Tether, Tie, Tied};

// Its input closes when Tisty ends, even killed: only then, with no word read, does it end the group.
const WATCH: &str = "read -r _ && exit 0; kill -s KILL -- \"-$1\"";

static HELD: Mutex<BTreeSet<u32>> = Mutex::new(BTreeSet::new());

// The group the child leads, since it started alone.
struct Group {
    led_by: u32,
    watch: Watch,
}

struct Watch {
    one: Child,
    word: Option<ChildStdin>,
}

impl Watch {
    fn over(led_by: u32) -> std::io::Result<Self> {
        let mut one = Command::new("/bin/sh")
            .args(["-c", WATCH, "sh", &led_by.to_string()])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            // Whoever ends Tisty's own group must not take the watch with it.
            .process_group(0)
            .spawn()?;
        let word = one.stdin.take();
        Ok(Self { one, word })
    }

    fn dismissed(&mut self) {
        if let Some(mut word) = self.word.take() {
            let _ = word.write_all(b"\n");
        }
        let _ = self.one.wait();
    }
}

impl Drop for Group {
    fn drop(&mut self) {
        // Whoever takes it out ends it, so it is never ended twice.
        if held().remove(&self.led_by) {
            Current.left_behind(self.led_by);
        }
        self.watch.dismissed();
    }
}

impl Tie for Group {
    fn loosed(self: Box<Self>) {
        held().remove(&self.led_by);
    }
}

impl Tether for Current {
    fn tethered(&self, child: &Child) -> std::io::Result<Tied> {
        let led_by = child.id();
        let watch = Watch::over(led_by)?;
        held().insert(led_by);
        Ok(Box::new(Group { led_by, watch }))
    }

    fn let_go_of_all(&self) {
        for led_by in std::mem::take(&mut *held()) {
            Current.left_behind(led_by);
        }
    }
}

fn held() -> MutexGuard<'static, BTreeSet<u32>> {
    HELD.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
#[path = "tether_test.rs"]
mod tests;
