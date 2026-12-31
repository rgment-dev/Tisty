use std::collections::BTreeMap;
use std::io::{Cursor, Read, Write};
use std::path::{Component, Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tisty_platform::{Current, Interpreters, Tether};

use super::{Approval, NotRun, Place, spelled};
use crate::agents::{Ledger, for_linux, hook_run};
use crate::processes::{self, Ends, Held, NotRan, Ran, Started};

const LOOKED_WITHIN: Duration = Duration::from_secs(20);
const LONGEST_PATH: usize = 4096;
const LONGEST_USER: usize = 64;
const SHARES: [&str; 2] = [r"\\wsl.localhost\", r"\\wsl$\"];
// Asked in the distro itself: only it follows its own links.
const REAL: &str = "cd -- \"$1\" && pwd -P";
const STALE_MINUTES: u32 = super::LONGEST_SECONDS / 60 * 2;
const LONGEST_WORD: usize = 32;
const RAN: &str = "ran";
const DONE: &str = "done ";
const PLACE: &str = "place";
const INTERPRETER: &str = "interpreter";
// The script comes ahead of its caller's input: a folder shared with Windows may not start a distro that is stopped. Its
// caller gone, this shell is hung up on and ends all in the script's session, where a group made by `timeout` is too. What
// a shell starts and does not wait for is deaf to INT and QUIT, and so would be all the script starts.
const HOLDING: &str = r#"mark=$1; size=$2; stale=$3; name=$4; at=$5; shift 5; led=
tell() { printf '\000%s %s\n' "$mark" "$1" >&2; }
away() { cd /; chmod u+rwx -- "$room" 2>/dev/null; rm -rf -- "$room" 2>/dev/null; }
ours() {
  line=
  { while read -r part; do line=$part; done < "$1/stat"; } 2>/dev/null
  set -- ${line##*) }
  [ "$4" = "$led" ] && [ "$1" != Z ]
}
felled() {
  found=1
  for one in /proc/[0-9]*; do
    ours "$one" || continue
    found=0; kill -s KILL "${one#/proc/}" 2>/dev/null
  done
  return "$found"
}
held() {
  for one in /proc/[0-9]*; do
    ours "$one" || continue
    for end in "$one"/fd/[12]; do
      [ "$end" -ef "/proc/$$/fd/1" ] || [ "$end" -ef "/proc/$$/fd/2" ] || continue
      return 0
    done
  done
  return 1
}
over() {
  led=${led:-$!}; tries=0
  while [ -n "$led" ] && felled && [ "$tries" -lt 50 ]; do tries=$((tries + 1)); done
  away
}
mask=$(umask); umask 077
find /tmp -maxdepth 1 -name 'tisty-script.*' -user "$(id -u)" -mmin "+$stale" -exec rm -rf -- {} + 2>/dev/null
room=$(mktemp -d /tmp/tisty-script.XXXXXX) || exit 1
trap 'away; exit 1' HUP INT TERM
dd ibs=1 obs=65536 count="$size" of="$room/$name" 2>/dev/null
[ "$(wc -c < "$room/$name")" -eq "$size" ] || { away; exit 1; }
umask "$mask"
[ "$at" = . ] || cd -- "$room" || exit 1
if [ -n "$at" ] && [ "$at" != . ]; then
  cd -- "$at" 2>/dev/null && [ "$(pwd -P)" = "$at" ] || { away; tell place; exit 1; }
fi
command -v setsid >/dev/null && command -v "$1" >/dev/null || { away; tell interpreter; exit 1; }
trap 'kill -s KILL "$!" 2>/dev/null; over; exit 1' HUP INT TERM
hears='env --default-signal=INT,QUIT'
$hears true 2>/dev/null || hears=
exec 3<&0
tell ran
setsid $hears "$@" "$room/$name" <&3 3<&- &
led=$!
wait "$led"
code=$?
tell "done $code"
while held; do sleep 0.05; done
over
exit "$code""#;

/// A Linux distro of this computer, by the id it is registered with, since one made again under the same name is another,
/// and the user of it that runs the script.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Distro {
    pub id: String,
    /// What it was called when it was approved, to say it. It runs under the name it has now.
    pub name: String,
    pub user: String,
}

impl Distro {
    /// The distro registered with that id, and whoever it runs programs as. It is started to ask.
    pub fn of(id: &str) -> std::io::Result<Self> {
        let id = Ledger::distro_key(id).ok_or_else(missing)?;
        let name = Current.distro_named(&id).ok_or_else(missing)?;
        let user = asked(wsl(&name, None, false).ok_or_else(missing)?, &["id", "-un"])?;
        let distro = Self { id, name, user };
        match distro.fits() {
            true => Ok(distro),
            false => Err(missing()),
        }
    }

    pub(super) fn fits(&self) -> bool {
        Ledger::distro_key(&self.id).is_some_and(|key| key == self.id)
            && !self.name.is_empty()
            && !self.name.contains(['\\', '/'])
            && (1..=LONGEST_USER).contains(&self.user.len())
            && !self.user.starts_with('-')
            && !self
                .user
                .chars()
                .any(|one| one.is_control() || one.is_whitespace())
    }

    // All of it but the name, which the person may change.
    pub(super) fn apart(&self) -> (&str, &str) {
        (&self.id, &self.user)
    }

    pub(super) fn called_now(&self) -> Option<String> {
        Current.distro_named(&self.id)
    }

    /// The folder `at` as the distro writes it, whether it came that way or as Windows reaches it.
    fn inner(&self, at: &Path) -> Option<String> {
        let said = at.to_str()?;
        if inner_path(said) {
            return Some(said.to_string());
        }
        let (name, inner) = reached(at)?;
        name.eq_ignore_ascii_case(&self.name).then_some(inner)
    }
}

fn missing() -> std::io::Error {
    std::io::ErrorKind::NotFound.into()
}

fn share_of(at: &str) -> Option<&'static str> {
    SHARES.into_iter().find(|share| {
        at.get(..share.len())
            .is_some_and(|its| its.eq_ignore_ascii_case(share))
    })
}

const MOST_LINKS: usize = 40;

/// The distro a path leads into, by its words and by the links on its way, each read and none followed: looking at what is
/// inside one that is stopped would start it.
pub fn leads_into(at: &Path, link: &dyn Fn(&Path) -> Option<PathBuf>) -> Option<String> {
    let mut at = at.to_owned();
    for _ in 0..MOST_LINKS {
        if let Some(name) = named_in(&at) {
            return Some(name);
        }
        let mut here = PathBuf::new();
        let mut parts = at.components();
        let next = parts.by_ref().find_map(|part| {
            here.push(part);
            let to = matches!(part, Component::Normal(_)).then(|| link(&here))??;
            Some(match (to.is_absolute(), here.parent()) {
                (false, Some(folder)) => folder.join(to),
                _ => to,
            })
        });
        at = next?.join(parts.as_path());
    }
    None
}

// \\wsl.localhost\Ubuntu\home, however it is written.
fn named_in(at: &Path) -> Option<String> {
    let said = unresolved(at).replace('/', "\\").to_lowercase();
    let rest = SHARES.iter().find_map(|root| said.strip_prefix(root))?;
    rest.split('\\').next().map(str::to_owned)
}

// A share as it is written, without what Windows puts before one it resolved.
fn unresolved(at: &Path) -> String {
    let said = at.to_string_lossy();
    match said.strip_prefix(r"\\?\UNC\") {
        Some(rest) => format!(r"\\{rest}"),
        None => said.into_owned(),
    }
}

/// The distro this computer reaches a folder through, and the folder as that distro writes it.
fn reached(at: &Path) -> Option<(String, String)> {
    let said = unresolved(at);
    let share = share_of(&said)?;
    let (name, rest) = said[share.len()..].split_once('\\')?;
    let inner = format!("/{}", rest.replace('\\', "/"));
    inner_path(&inner).then(|| (name.to_owned(), inner))
}

fn inner_path(at: &str) -> bool {
    at.starts_with('/') && at.len() <= LONGEST_PATH && !at.chars().any(char::is_control)
}

impl Place {
    /// A folder of `distro`, which is started to look at it.
    pub fn within(id: &str, distro: &Distro, at: &Path) -> std::io::Result<Self> {
        let inner = distro.inner(at).ok_or_else(missing)?;
        let name = distro.called_now().ok_or_else(missing)?;
        let command = wsl(&name, Some(&distro.user), false).ok_or_else(missing)?;
        let real = asked(command, &["/bin/sh", "-c", REAL, "sh", &inner])?;
        match inner_path(&real) {
            true => Ok(Self {
                id: id.to_owned(),
                at: inner.into(),
                real: real.into(),
                in_a_distro: true,
            }),
            false => Err(std::io::ErrorKind::NotADirectory.into()),
        }
    }

    pub fn is_in_a_distro(&self) -> bool {
        self.in_a_distro
    }

    /// Whether it is this folder of its distro, by the way this computer reaches it, whatever the distro is called now.
    pub fn is_reached_at(&self, at: &Path) -> bool {
        self.in_a_distro && reached(at).is_some_and(|(_, inner)| self.at == Path::new(&inner))
    }

    /// Whether looking at it from here could start a distro, or wait for one.
    pub(super) fn on_a_distros_share(&self) -> bool {
        self.at.to_str().is_some_and(|at| share_of(at).is_some())
    }
}

fn asked(mut command: Command, words: &[&str]) -> std::io::Result<String> {
    command.args(words);
    let started = Started {
        command,
        heard: Vec::new(),
        timeout: LOOKED_WITHIN,
        asked_at: Instant::now(),
    };
    let held = Held {
        stopped: &|| false,
        tied: &|child| Current.tethered(child),
        lets_go: false,
    };
    let (ran, output) =
        processes::run_read(started, held, LONGEST_PATH + 1).map_err(|why| match why {
            NotRan::Unstarted(why) | NotRan::Untied(why) => why,
        })?;
    let said = String::from_utf8(output.bytes).unwrap_or_default();
    match ran.code {
        Some(0) => Ok(said.strip_suffix('\n').unwrap_or(&said).to_string()),
        _ => Err(std::io::ErrorKind::NotADirectory.into()),
    }
}

fn wsl(name: &str, user: Option<&str>, where_called: bool) -> Option<Command> {
    let at = Current.wsl()?;
    let mut command = Command::new(&at);
    command
        // What it says of itself comes in a way other programs read, and nothing of its caller's goes in unasked: a distro
        // adds the folders of this PATH to its own, where one of them could stand in for a program it lacks.
        .env("WSL_UTF8", "1")
        .env("WSLENV", "")
        .env("PATH", at.parent()?)
        .args(["-d", name]);
    if let Some(user) = user {
        command.args(["-u", user]);
    }
    // Told no folder, WSL starts in the one of whoever calls it.
    if !where_called {
        command.args(["--cd", "/"]);
    }
    command.arg("--exec");
    Some(command)
}

/// An approved script about to run in its distro.
pub(super) struct There {
    pub command: Command,
    script: Vec<u8>,
    mark: String,
}

pub(super) fn laid(
    distro: &Distro,
    approval: &Approval,
    ending: &'static str,
    script: &[u8],
    vars: &BTreeMap<String, String>,
) -> Result<There, NotRun> {
    let name = distro.called_now().ok_or(NotRun::Distro)?;
    let (program, args) = hook_run::linux_interpreter(ending).ok_or(NotRun::NoInterpreter)?;
    let called = approval.manner.where_called;
    let mut command = wsl(&name, Some(&distro.user), called).ok_or(NotRun::Distro)?;
    let script = spelled(ending, &for_linux(script.to_vec()));
    let mark = ulid::Ulid::generate().to_string();
    let at = approval
        .place
        .as_ref()
        .map(|one| one.real.to_string_lossy());
    let at = match called {
        true => ".".into(),
        false => at.unwrap_or_default(),
    };
    command
        .args(["/bin/sh", "-c", HOLDING, "sh", &mark])
        .args([script.len().to_string(), STALE_MINUTES.to_string()])
        .args([&approval.name, &*at, program])
        .args(args);
    let mut passed: Vec<&str> = Vec::new();
    for (named, said) in vars {
        command.env(named, said);
        passed.push(named);
    }
    // Named here, they go in with it, and out again to a line of Tisty that the script may call.
    command.env("WSLENV", passed.join(":"));
    Ok(There {
        command,
        script,
        mark,
    })
}

impl There {
    pub fn run(
        self,
        timeout: Duration,
        asked_at: Instant,
        held: Held<'_>,
        caller: Ends,
    ) -> Result<Ran, NotRun> {
        let told = Told::default();
        let ends = Ends {
            input: Box::new(Cursor::new(self.script).chain(caller.input)),
            output: Box::new(Followed {
                to: caller.output,
                told: told.clone(),
            }),
            errors: Box::new(Marked::on(caller.errors, &self.mark, told.clone())),
        };
        // The shell there waits for whoever holds the output, and only here is it known whether anything still comes.
        let stopped = || (held.stopped)() || told.left_silent();
        let held = Held {
            stopped: &stopped,
            ..held
        };
        let ran = processes::run_through(self.command, timeout, asked_at, held, ends)
            .map_err(super::unstarted)?;
        told.answered(ran)
    }
}

/// What that shell said of the run, apart from what the script wrote.
#[derive(Clone)]
struct Told(Arc<Heard>);

struct Heard {
    words: Mutex<Vec<String>>,
    last: Mutex<Instant>,
    handing: AtomicBool,
    /// Whoever called has stopped reading what the script writes, and the shell's next words wait behind it.
    stuck: AtomicBool,
}

impl Default for Told {
    fn default() -> Self {
        Self(Arc::new(Heard {
            words: Mutex::default(),
            last: Mutex::new(Instant::now()),
            handing: AtomicBool::new(false),
            stuck: AtomicBool::new(false),
        }))
    }
}

impl Told {
    fn came(&self) {
        if let Ok(mut last) = self.0.last.lock() {
            *last = Instant::now();
        }
    }

    fn done(&self) -> Option<i32> {
        let words = self.0.words.lock().ok()?;
        let done = |one: &String| one.strip_prefix(DONE)?.parse().ok();
        words.iter().find_map(done)
    }

    /// Whether the script ended and what it left has said nothing for as long as anyone waits.
    fn left_silent(&self) -> bool {
        let handing = [&self.0.handing, &self.0.stuck];
        let silent = |last: &Instant| last.elapsed() >= processes::SILENT_AT_MOST;
        !handing.iter().any(|one| one.load(Ordering::SeqCst))
            && self.0.last.lock().is_ok_and(|last| silent(&last))
            && self.done().is_some()
    }

    /// The script's own answer, when it is one: the shell may have ended before the script, or both with their distro.
    fn answered(&self, ran: Ran) -> Result<Ran, NotRun> {
        let words = self.0.words.lock();
        let words = words.map(|one| one.clone()).unwrap_or_default();
        let said = |word: &str| words.iter().any(|one| one == word);
        let done = self.done();
        match () {
            // Its time may run out while it is waited for what it left, and it had ended before.
            () if done.is_some() => Ok(Ran {
                code: done,
                timed_out: false,
                ..ran
            }),
            () if said(RAN) && self.0.stuck.load(Ordering::SeqCst) => Ok(ran),
            () if said(RAN) => Ok(Ran { code: None, ..ran }),
            () if said(PLACE) => Err(NotRun::Place),
            () if said(INTERPRETER) => Err(NotRun::NoInterpreter),
            () => Err(NotRun::Distro),
        }
    }
}

/// Hands on what the script writes to its output, and knows when it last did.
struct Followed {
    to: Box<dyn Write + Send>,
    told: Told,
}

impl Followed {
    fn handing<T>(&mut self, hands: impl FnOnce(&mut dyn Write) -> T) -> T {
        self.told.0.handing.store(true, Ordering::SeqCst);
        let handed = hands(&mut *self.to);
        self.told.came();
        self.told.0.handing.store(false, Ordering::SeqCst);
        handed
    }
}

impl Write for Followed {
    fn write(&mut self, chunk: &[u8]) -> std::io::Result<usize> {
        self.handing(|to| to.write(chunk))
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.handing(|to| to.flush())
    }
}

/// Takes that shell's words out of what the script writes to its errors, and lets the rest through as it comes.
struct Marked {
    to: Box<dyn Write + Send>,
    begins: Vec<u8>,
    held: Vec<u8>,
    told: Told,
    listening: bool,
}

impl Marked {
    fn on(to: Box<dyn Write + Send>, mark: &str, told: Told) -> Self {
        Self {
            to,
            begins: format!("\0{mark} ").into_bytes(),
            held: Vec::new(),
            told,
            listening: true,
        }
    }

    // Whoever stopped listening still needs to be told how it ended.
    fn passed(&mut self, up_to: usize) {
        let out: Vec<u8> = self.held.drain(..up_to).collect();
        if !self.listening || out.is_empty() {
            return;
        }
        self.told.0.stuck.store(true, Ordering::SeqCst);
        self.listening = self.to.write_all(&out).is_ok();
        self.told.came();
        self.told.0.stuck.store(false, Ordering::SeqCst);
    }
}

impl Write for Marked {
    fn write(&mut self, chunk: &[u8]) -> std::io::Result<usize> {
        self.held.extend_from_slice(chunk);
        let size = self.begins.len();
        while let Some(at) = self.held.windows(size).position(|one| one == self.begins) {
            self.passed(at);
            let mut word = self.held[size..].iter().take(LONGEST_WORD);
            let Some(end) = word.position(|one| *one == b'\n').map(|end| size + end) else {
                if self.held.len() < size + LONGEST_WORD {
                    return Ok(chunk.len());
                }
                // Not one of its words, then: the script wrote it.
                self.passed(size);
                continue;
            };
            let word = String::from_utf8_lossy(&self.held[size..end]).into_owned();
            self.held.drain(..=end);
            if let Ok(mut told) = self.told.0.words.lock() {
                told.push(word);
            }
            self.told.came();
        }
        let begun = (1..size.min(self.held.len() + 1))
            .rev()
            .find(|length| self.held.ends_with(&self.begins[..*length]))
            .unwrap_or(0);
        self.passed(self.held.len() - begun);
        Ok(chunk.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.listening = self.listening && self.to.flush().is_ok();
        Ok(())
    }
}

impl Drop for Marked {
    fn drop(&mut self) {
        self.passed(self.held.len());
        let _ = self.flush();
    }
}

#[cfg(test)]
#[path = "distro_test.rs"]
mod tests;
