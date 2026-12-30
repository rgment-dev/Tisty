//! An agent is started by a guard, which is Tisty itself run apart. macOS remembers who answers for each program, however
//! often it changes parent, group or environment, so whatever the guard answers for is the agent's and nobody else's.

use std::ffi::{CStr, CString, OsStr, OsString, c_char, c_int};
use std::fs::File;
use std::io::{Error, ErrorKind, Read, Result};
use std::os::fd::{AsRawFd, FromRawFd, RawFd};
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use tisty_platform::Identity;
use tisty_talks::open::{Held, Leash};

use crate::platform::{Current, Lead};

const ANSWERS: &CStr = c"responsibility_get_pid_responsible_for_pid";
const LEASH: &str = "TISTY_GUARD_LEASH";
const AGENT: &str = "TISTY_GUARD_AGENT";
const TISTY: &str = "TISTY_GUARD_OF";
const SWEPT_WITHIN: Duration = Duration::from_secs(5);
/// One that starts another and ends may be between the two as they are counted.
const QUIET_COUNTS: u32 = 5;
const BETWEEN_COUNTS: Duration = Duration::from_millis(10);
const LOOKED_FOR_TISTY: Duration = Duration::from_secs(1);

type Answers = unsafe extern "C" fn(libc::pid_t) -> libc::pid_t;
type Disclaims = unsafe extern "C" fn(*mut libc::posix_spawnattr_t, c_int) -> c_int;

// Two at once would each hand the other's leash down to its own guard, before it is marked as nobody's to inherit.
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

struct Guarded {
    leash: Option<File>,
    guard: libc::pid_t,
}

impl Leash for Guarded {
    fn is_over(&self, _: &mut Child) -> bool {
        standing(self.guard) != Standing::Runs
    }
}

impl Drop for Guarded {
    fn drop(&mut self) {
        self.leash.take();
        let began = Instant::now();
        while standing(self.guard) == Standing::Runs
            && began.elapsed() < SWEPT_WITHIN + Duration::from_secs(1)
        {
            std::thread::sleep(BETWEEN_COUNTS);
        }
        // Nothing is left by now, unless somebody ended or held up the guard. Once its end was taken note of, its number may be
        // another's.
        if standing(self.guard) != Standing::Unknown {
            swept(self.guard);
        }
    }
}

impl Lead for Current {
    fn led(&self, mut command: Command) -> Result<Held> {
        // Only the guard would find out, too late for whoever asked.
        let program = Path::new(command.get_program());
        if program.is_absolute() && !program.is_file() {
            return Err(Error::from(ErrorKind::NotFound));
        }
        let agent: Vec<String> = std::iter::once(command.get_program())
            .chain(command.get_args())
            .map(|one| one.to_str().map(str::to_owned))
            .collect::<Option<_>>()
            .ok_or_else(|| Error::from(ErrorKind::InvalidInput))?;
        let _one = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
        let (theirs, ours) = std::io::pipe()?;
        let held = theirs.as_raw_fd();
        let guard = Guard::new(&command, held, &agent)?;
        guard.takes_the_place_of(&mut command);
        let child = command.spawn()?;
        drop(theirs);
        let leash = Guarded {
            leash: Some(File::from(std::os::fd::OwnedFd::from(ours))),
            guard: child.id().cast_signed(),
        };
        Ok(Held {
            child,
            leash: Box::new(leash),
        })
    }

    fn leads(&self) -> bool {
        tells_who_starts(&self.os_version())
    }

    fn held_for_another(&self) -> bool {
        let told = [LEASH, AGENT, TISTY];
        if !told.iter().all(|one| std::env::var_os(one).is_some()) {
            return false;
        }
        let _ = guard();
        true
    }
}

/// Before 14.1 the system does not say who started a program, and the guard serves nobody it cannot tell.
fn tells_who_starts(version: &str) -> bool {
    let numbers = version.rsplit(' ').next().unwrap_or_default().split('.');
    let mut numbers = numbers.map(|one| one.parse::<u32>().unwrap_or(0));
    let mut next = || numbers.next().unwrap_or(0);
    (next(), next()) >= (14, 1)
}

/// All the guard is started with, laid out before the fork: nothing may be asked of the system for it after.
struct Guard {
    program: CString,
    args: Vec<CString>,
    vars: Vec<CString>,
    leash: RawFd,
    how: Box<libc::posix_spawnattr_t>,
}

impl Guard {
    #[allow(unsafe_code)]
    fn new(command: &Command, leash: RawFd, agent: &[String]) -> Result<Self> {
        let (this, told) = super::lead_as::guard()?;
        let mut vars: Vec<(OsString, OsString)> = std::env::vars_os().collect();
        for (name, value) in command.get_envs() {
            vars.retain(|(one, _)| one != name);
            vars.extend(value.map(|value| (name.to_owned(), value.to_owned())));
        }
        vars.push((LEASH.into(), leash.to_string().into()));
        vars.push((TISTY.into(), std::process::id().to_string().into()));
        vars.push((AGENT.into(), serde_json::to_string(agent)?.into()));
        let mut how: Box<libc::posix_spawnattr_t> = Box::new(std::ptr::null_mut());
        // SAFETY: the attributes are ours, set up here and let go of in `Drop`.
        unsafe {
            said(libc::posix_spawnattr_init(&raw mut *how))?;
            said(libc::posix_spawnattr_setflags(
                &raw mut *how,
                libc::POSIX_SPAWN_SETEXEC as libc::c_short,
            ))?;
            // Without the other of the two nothing could be told apart later, so none is started.
            let disclaims = known(ANSWERS)
                .and_then(|_| known(c"responsibility_spawnattrs_setdisclaim"))
                .ok_or_else(|| Error::from(ErrorKind::Unsupported))?;
            let disclaims = std::mem::transmute::<*mut libc::c_void, Disclaims>(disclaims);
            said(disclaims(&raw mut *how, 1))?;
        }
        let vars = vars.iter().map(|(name, value)| {
            let line = [name.as_bytes(), b"=", value.as_bytes()].concat();
            CString::new(line).map_err(Error::from)
        });
        let args = std::iter::once(this.as_os_str())
            .chain(told.iter().map(OsStr::new))
            .map(|one| CString::new(one.as_bytes()).map_err(Error::from));
        Ok(Self {
            program: CString::new(this.as_os_str().as_bytes())?,
            args: args.collect::<Result<_>>()?,
            vars: vars.collect::<Result<_>>()?,
            leash,
            how,
        })
    }

    // The command keeps what it was given to read, to write and where to start; only what runs in it is the guard.
    #[allow(unsafe_code)]
    fn takes_the_place_of(self, command: &mut Command) {
        let ended_with_null = |all: &[CString]| -> Vec<usize> {
            let each = all.iter().map(|one| one.as_ptr() as usize);
            each.chain(std::iter::once(0)).collect()
        };
        let (args, vars) = (ended_with_null(&self.args), ended_with_null(&self.vars));
        let how = &raw const *self.how as usize;
        let (program, leash) = (self.program.as_ptr() as usize, self.leash);
        let run = move || {
            // Kept until the command is let go of, for the lists above point into it.
            let _kept = &self;
            // SAFETY: after the fork only calls into the system are made, over memory laid out before it.
            unsafe {
                // A session of its own is what still tells whose they are if somebody ends the guard.
                if libc::setsid() < 0 || libc::fcntl(leash, libc::F_SETFD, 0) < 0 {
                    return Err(Error::last_os_error());
                }
                let mut same: libc::pid_t = 0;
                let failed = libc::posix_spawn(
                    &raw mut same,
                    program as *const c_char,
                    std::ptr::null(),
                    how as *const libc::posix_spawnattr_t,
                    args.as_ptr().cast::<*mut c_char>(),
                    vars.as_ptr().cast::<*mut c_char>(),
                );
                Err(Error::from_raw_os_error(failed))
            }
        };
        // SAFETY: as said of what it runs.
        unsafe { command.pre_exec(run) };
    }
}

// SAFETY: the attributes are read by nobody but the one child each guard is made for.
#[allow(unsafe_code)]
unsafe impl Send for Guard {}
// SAFETY: as above.
#[allow(unsafe_code)]
unsafe impl Sync for Guard {}

impl Drop for Guard {
    #[allow(unsafe_code)]
    fn drop(&mut self) {
        // SAFETY: set up in `new` and used by nobody after this.
        unsafe {
            libc::posix_spawnattr_destroy(&raw mut *self.how);
        }
    }
}

fn said(code: c_int) -> Result<()> {
    match code {
        0 => Ok(()),
        code => Err(Error::from_raw_os_error(code)),
    }
}

// Asked for by name: no header of the system gives these two, and one that lost them is told and not crashed into.
#[allow(unsafe_code)]
fn known(name: &CStr) -> Option<*mut libc::c_void> {
    // SAFETY: the name ends as C wants it, and nothing is called here.
    let at = unsafe { libc::dlsym(libc::RTLD_DEFAULT, name.as_ptr()) };
    (!at.is_null()).then_some(at)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Standing {
    Runs,
    /// Ended, with its number still its own.
    Ended,
    Unknown,
}

// Without taking its end from whoever waits for it.
#[allow(unsafe_code)]
fn standing(child: libc::pid_t) -> Standing {
    // SAFETY: the answer is ours, and is read after the call says it was written.
    unsafe {
        let mut how: libc::siginfo_t = std::mem::zeroed();
        let asked = libc::waitid(
            libc::P_PID,
            child.cast_unsigned(),
            &raw mut how,
            libc::WEXITED | libc::WNOHANG | libc::WNOWAIT,
        );
        match (asked, how.si_pid == child) {
            (0, true) => Standing::Ended,
            (0, false) => Standing::Runs,
            _ => Standing::Unknown,
        }
    }
}

/// Ends all that guard answers for, until none of it is left.
#[allow(unsafe_code)]
fn swept(guard: libc::pid_t) {
    let began = Instant::now();
    let mut quiet = 0;
    while quiet < QUIET_COUNTS && began.elapsed() < SWEPT_WITHIN {
        let left = of_the_agent(guard);
        for (one, group) in &left {
            // SAFETY: what is ended was told apart by the system itself just now, not by a number kept from before.
            unsafe {
                // The group too, at once: of a chain where each starts the next and ends, one by one comes always late.
                if *group > 1 && *group != guard && *group != libc::getpgrp() {
                    libc::killpg(*group, libc::SIGKILL);
                }
                libc::kill(*one, libc::SIGKILL);
            }
        }
        if left.is_empty() {
            quiet += 1;
            std::thread::sleep(BETWEEN_COUNTS);
        } else {
            quiet = 0;
        }
    }
}

/// Those the guard answers for, each with its group, asked for at once because one may have ended a moment later. With the
/// guard ended the system forgets it, and what is left to go by is its session and what hangs from it.
#[allow(unsafe_code)]
fn of_the_agent(guard: libc::pid_t) -> Vec<(libc::pid_t, libc::pid_t)> {
    // SAFETY: it is that function, by its name.
    let answers =
        known(ANSWERS).map(|it| unsafe { std::mem::transmute::<*mut libc::c_void, Answers>(it) });
    let (mut theirs, mut others): (Vec<_>, Vec<_>) = running()
        .into_iter()
        .filter(|one| *one > 1 && *one != guard)
        // SAFETY: it takes a number and gives another, whatever it is the number of.
        .map(|one| (one, unsafe { libc::getpgid(one) }))
        // SAFETY: as above, both of them.
        .partition(|(one, _)| unsafe {
            libc::getsid(*one) == guard || answers.is_some_and(|answers| answers(*one) == guard)
        });
    let mut at = 0;
    while let Some((parent, _)) = theirs.get(at).copied() {
        let (born, rest) = others
            .into_iter()
            .partition(|(one, _)| parent_of(*one) == parent);
        theirs.extend::<Vec<_>>(born);
        others = rest;
        at += 1;
    }
    theirs
}

#[allow(unsafe_code)]
fn parent_of(one: libc::pid_t) -> libc::pid_t {
    // SAFETY: it writes no more than the room it is told of, and what it leaves alone stays zero.
    unsafe {
        let mut told: libc::proc_bsdinfo = std::mem::zeroed();
        let room = std::mem::size_of_val(&told) as c_int;
        libc::proc_pidinfo(one, libc::PROC_PIDTBSDINFO, 0, (&raw mut told).cast(), room);
        told.pbi_ppid.cast_signed()
    }
}

#[allow(unsafe_code)]
fn running() -> Vec<libc::pid_t> {
    // SAFETY: with nowhere to write it only says how many there are.
    let many = unsafe { libc::proc_listallpids(std::ptr::null_mut(), 0) };
    let mut all: Vec<libc::pid_t> = vec![0; usize::try_from(many).unwrap_or_default() + 256];
    let room = c_int::try_from(std::mem::size_of_val(all.as_slice())).unwrap_or(c_int::MAX);
    // SAFETY: it writes no more than the room it is told of.
    let many = unsafe { libc::proc_listallpids(all.as_mut_ptr().cast(), room) };
    all.truncate(usize::try_from(many).unwrap_or_default());
    all
}

/// Whether that program is this very one and was so when it started this process: what the guard starts goes with the leave
/// macOS gave to Tisty, so nobody else may ask it to.
pub(super) fn is_this_one(parent: u32) -> bool {
    let this = std::env::current_exe().and_then(std::fs::canonicalize);
    let theirs = program_of(parent).map(std::fs::canonicalize);
    let same = matches!((this, theirs), (Ok(this), Some(Ok(theirs))) if this == theirs);
    // The system numbers each program that starts or takes the place of another, so one that became Tisty later is told.
    let (Some(this), Some(theirs)) = (turn_of(std::process::id()), turn_of(parent)) else {
        return false;
    };
    // Zero where the system does not say it yet, and there nobody can be told from one that became Tisty later.
    same && this.of_parent != 0 && this.of_parent == theirs.turn
}

#[allow(unsafe_code)]
fn program_of(number: u32) -> Option<PathBuf> {
    let mut room = vec![0_u8; libc::PROC_PIDPATHINFO_MAXSIZE as usize];
    // SAFETY: it writes no more than the room it is told of.
    let long = unsafe {
        let long = u32::try_from(room.len()).ok()?;
        libc::proc_pidpath(number.cast_signed(), room.as_mut_ptr().cast(), long)
    };
    room.truncate(usize::try_from(long).ok().filter(|long| *long > 0)?);
    Some(PathBuf::from(OsString::from_vec(room)))
}

#[repr(C)]
#[derive(Default)]
struct Told {
    file: [u8; 16],
    number: u64,
    parent: u64,
    turn: i32,
    of_parent: i32,
    kept: [u64; 2],
}

#[allow(unsafe_code)]
fn turn_of(number: u32) -> Option<Told> {
    const WHICH_ONE: c_int = 17;
    let mut told = Told::default();
    let long = c_int::try_from(std::mem::size_of::<Told>()).ok()?;
    // SAFETY: it writes no more than the room it is told of.
    let wrote = unsafe {
        let told = (&raw mut told).cast();
        libc::proc_pidinfo(number.cast_signed(), WHICH_ONE, 0, told, long)
    };
    (wrote == long).then_some(told)
}

static TOLD_TO_END: AtomicBool = AtomicBool::new(false);

extern "C" fn told_to_end(_: c_int) {
    TOLD_TO_END.store(true, Ordering::Relaxed);
}

/// What the guard does, in a process of its own: it starts the agent, and ends all of it once the agent ends or Tisty lets
/// go, which is what the end of Tisty does too.
#[allow(unsafe_code)]
fn guard() -> Option<()> {
    let leash: RawFd = std::env::var(LEASH).ok()?.parse().ok()?;
    let agent: Vec<String> = serde_json::from_str(&std::env::var(AGENT).ok()?).ok()?;
    let (program, args) = agent.split_first()?;
    let tisty: u32 = std::env::var(TISTY).ok()?.parse().ok()?;
    if std::os::unix::process::parent_id() != tisty || !super::lead_as::may_ask(tisty) {
        return None;
    }
    let nothing = File::options()
        .read(true)
        .write(true)
        .open("/dev/null")
        .ok()?;
    // Whoever ends every Tisty by its name ends this one too, and it has to end the agent first. The agent hears them as ever.
    for one in [libc::SIGTERM, libc::SIGINT, libc::SIGHUP, libc::SIGQUIT] {
        let ends: extern "C" fn(c_int) = told_to_end;
        // SAFETY: all it does is leave word in a place of its own.
        unsafe { libc::signal(one, ends as libc::sighandler_t) };
    }
    // SAFETY: Tisty opened it for this process and nobody else here knows of it.
    let mut leash = unsafe {
        libc::fcntl(leash, libc::F_SETFD, libc::FD_CLOEXEC);
        File::from_raw_fd(leash)
    };
    let mut command = Command::new(program);
    command
        .args(args)
        .env_remove(LEASH)
        .env_remove(AGENT)
        .env_remove(TISTY)
        .process_group(0);
    let mut agent = command.spawn().ok()?;
    // SAFETY: the agent has its own by now, and whoever reads it is told of its end only if nobody else holds it.
    unsafe {
        libc::dup2(nothing.as_raw_fd(), 0);
        libc::dup2(nothing.as_raw_fd(), 1);
        libc::dup2(nothing.as_raw_fd(), 2);
    }
    let (over, waits) = channel();
    let left = over.clone();
    std::thread::spawn(move || {
        let _ = agent.wait();
        let _ = left.send(());
    });
    std::thread::spawn(move || {
        while leash
            .read(&mut [0])
            .is_err_and(|why| why.kind() == ErrorKind::Interrupted)
        {}
        let _ = over.send(());
    });
    // Another program Tisty starts as the leash is made may keep it open past Tisty's end, so its end is looked for too.
    while waits.recv_timeout(LOOKED_FOR_TISTY) == Err(RecvTimeoutError::Timeout)
        && std::os::unix::process::parent_id() == tisty
        && !TOLD_TO_END.load(Ordering::Relaxed)
    {}
    swept(std::process::id().cast_signed());
    Some(())
}

#[cfg(test)]
#[path = "lead_test.rs"]
mod tests;
