use std::os::windows::process::CommandExt;
use std::process::{Child, ExitStatus};
use std::time::{Duration, Instant};

use crate::platform::plain::distros::running_in;
use crate::platform::{Current, Distros};
use crate::wiring::places::{DistroHome, Os, Registered};

const DOCKER_ENGINE_ONLY: &str = "docker-desktop";
const ANSWERS_WITHIN: Duration = Duration::from_secs(5);
#[cfg(tisty_flag = "plugin_api_next")]
const STARTS_WITHIN: Duration = Duration::from_secs(60);

impl Distros for Current {
    const OS: Os = Os::Windows;

    fn registered(&self) -> Vec<Registered> {
        use winreg::RegKey;
        use winreg::enums::HKEY_CURRENT_USER;
        let Ok(lxss) = RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey("Software\\Microsoft\\Windows\\CurrentVersion\\Lxss")
        else {
            return Vec::new();
        };
        let mut found: Vec<Registered> = lxss
            .enum_keys()
            .flatten()
            .filter_map(|id| {
                let one = lxss.open_subkey(&id).ok()?;
                let name: String = one.get_value("DistributionName").ok()?;
                let uid: u32 = one.get_value("DefaultUid").unwrap_or(1000);
                Some(Registered { name, uid, id })
            })
            .filter(|one| !one.name.starts_with(DOCKER_ENGINE_ONLY))
            .collect();
        found.sort();
        found
    }

    fn running(&self) -> Vec<String> {
        let known: Vec<String> = self.registered().into_iter().map(|one| one.name).collect();
        if known.is_empty() {
            return Vec::new();
        }
        let child = std::process::Command::new("wsl.exe")
            .args(["--list", "--running", "--quiet"])
            .creation_flags(0x0800_0000)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::null())
            .spawn();
        child
            .ok()
            .and_then(answered)
            .map_or_else(Vec::new, |said| running_in(&said, &known))
    }

    fn owned_by(&self, name: &str, home: &DistroHome) -> bool {
        let child = std::process::Command::new("wsl.exe")
            .args(["-d", name, "--exec", "stat", "-c", "%u", &home.linux])
            .creation_flags(0x0800_0000)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::null())
            .spawn();
        child
            .ok()
            .and_then(answered)
            .and_then(|said| String::from_utf8_lossy(&said).trim().parse::<u32>().ok())
            == Some(home.uid)
    }

    #[cfg(tisty_flag = "plugin_api_next")]
    fn starts(&self, name: &str) -> bool {
        let child = std::process::Command::new("wsl.exe")
            .args(["-d", name, "--exec", "true"])
            .creation_flags(0x0800_0000)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn();
        child
            .ok()
            .and_then(|child| ended(child, STARTS_WITHIN))
            .is_some_and(|(_, how)| how.success())
    }
}

fn answered(child: Child) -> Option<Vec<u8>> {
    use std::io::Read;
    let (mut child, _) = ended(child, ANSWERS_WITHIN)?;
    let mut said = Vec::new();
    child.stdout.take()?.read_to_end(&mut said).ok()?;
    Some(said)
}

// A WSL service that is stuck or updating never answers, and the look goes on without it.
fn ended(mut child: Child, within: Duration) -> Option<(Child, ExitStatus)> {
    let until = Instant::now() + within;
    loop {
        match child.try_wait() {
            Ok(Some(how)) => return Some((child, how)),
            Ok(None) if Instant::now() <= until => {
                std::thread::sleep(Duration::from_millis(25));
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
}

#[cfg(test)]
#[path = "distros_test.rs"]
mod tests;
