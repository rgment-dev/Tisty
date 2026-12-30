use std::collections::HashMap;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Child, Command, Stdio};

use crate::{Current, Interpreters, Processes, Program};

impl Processes for Current {
    fn alone(&self, command: &mut Command) {
        command.process_group(0);
    }

    fn felled(&self, child: &mut Child) {
        self.left_behind(child.id());
        let _ = child.kill();
    }

    // The shell's own kill, as POSIX writes it, reads `-- -pgid` as the whole group on Linux and macOS alike.
    fn left_behind(&self, led_by: u32) {
        let _ = Command::new("/bin/sh")
            .args(["-c", "kill -s KILL -- \"-$1\"", "sh", &led_by.to_string()])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }

    fn runnable(&self, at: &Path) -> bool {
        std::fs::metadata(at)
            .is_ok_and(|one| one.is_file() && one.permissions().mode() & 0o111 != 0)
    }

    fn parent_id(&self) -> Option<u32> {
        Some(std::os::unix::process::parent_id())
    }

    fn parent_name(&self) -> Option<String> {
        let parent = std::os::unix::process::parent_id().to_string();
        let said = ["/bin/ps", "/usr/bin/ps"].iter().find_map(|ps| {
            Command::new(ps)
                .args(["-o", "comm=", "-p", &parent])
                .stdin(Stdio::null())
                .stderr(Stdio::null())
                .output()
                .ok()
        })?;
        let comm = String::from_utf8_lossy(&said.stdout).trim().to_string();
        Path::new(&comm)
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
    }

    fn started_by(&self) -> Option<Vec<Program>> {
        let names = ps(&["-A", "-o", "pid=,ppid=,comm="])?;
        let all: HashMap<u32, (u32, &str)> = names
            .lines()
            .filter_map(|line| {
                let (pid, rest) = line.trim_start().split_once(char::is_whitespace)?;
                let (parent, name) = rest.trim_start().split_once(char::is_whitespace)?;
                Some((pid.parse().ok()?, (parent.parse().ok()?, name.trim())))
            })
            .collect();
        let mut chain: Vec<u32> = Vec::new();
        let mut at = all.get(&std::process::id())?.0;
        while all.contains_key(&at) && !chain.contains(&at) {
            chain.push(at);
            at = all[&at].0;
        }
        let asked: Vec<String> = chain.iter().map(u32::to_string).collect();
        let said = ps(&["-o", "pid=,args=", "-p", &asked.join(",")]).unwrap_or_default();
        let args: HashMap<u32, Vec<String>> = said
            .lines()
            .filter_map(|line| {
                let mut words = line.split_whitespace();
                let pid = words.next()?.parse().ok()?;
                Some((pid, words.map(str::to_string).collect()))
            })
            .collect();
        Some(
            chain
                .iter()
                .map(|pid| Program {
                    name: Path::new(all[pid].1)
                        .file_name()
                        .map(|name| name.to_string_lossy().into_owned())
                        .unwrap_or_default(),
                    words: args.get(pid).cloned().unwrap_or_default(),
                })
                .collect(),
        )
    }
}

fn ps(args: &[&str]) -> Option<String> {
    ["/bin/ps", "/usr/bin/ps"].iter().find_map(|ps| {
        Command::new(ps)
            .args(args)
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
            .ok()
            .filter(|out| out.status.success())
            .map(|out| String::from_utf8_lossy(&out.stdout).into_owned())
    })
}

impl Interpreters for Current {}
