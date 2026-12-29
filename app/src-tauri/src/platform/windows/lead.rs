use std::io::{Error, Result};
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::os::windows::process::CommandExt;
use std::process::{Child, Command};
use std::time::{Duration, Instant};

use tisty_talks::open::{Held, Leash};
use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, TH32CS_SNAPTHREAD, THREADENTRY32, Thread32First, Thread32Next,
};
use windows::Win32::System::JobObjects::{
    JOBOBJECT_BASIC_ACCOUNTING_INFORMATION, JobObjectBasicAccountingInformation,
    QueryInformationJobObject, TerminateJobObject,
};
use windows::Win32::System::Threading::{
    CREATE_NO_WINDOW, CREATE_SUSPENDED, OpenThread, ResumeThread, THREAD_SUSPEND_RESUME,
};

use super::tether::Job;
use crate::platform::{Current, Lead};

const EMPTIED_WITHIN: Duration = Duration::from_secs(5);

struct Emptied(Job);

impl Leash for Emptied {}

impl Emptied {
    #[allow(unsafe_code)]
    fn left(&self) -> u32 {
        let mut told = JOBOBJECT_BASIC_ACCOUNTING_INFORMATION::default();
        // SAFETY: the job is ours while this lives, and it writes no more than the room it is told of.
        let asked = unsafe {
            QueryInformationJobObject(
                Some(HANDLE(self.0.0.as_raw_handle())),
                JobObjectBasicAccountingInformation,
                (&raw mut told).cast(),
                std::mem::size_of_val(&told) as u32,
                None,
            )
        };
        asked.map_or(0, |()| told.ActiveProcesses)
    }
}

impl Drop for Emptied {
    // Letting go of the job ends them too, but it does not wait: whoever is told they are gone may look for them at once.
    #[allow(unsafe_code)]
    fn drop(&mut self) {
        // SAFETY: the job is ours, and nothing but the agent and what it started is in it.
        let _ = unsafe { TerminateJobObject(HANDLE(self.0.0.as_raw_handle()), 1) };
        let began = Instant::now();
        while self.left() > 0 && began.elapsed() < EMPTIED_WITHIN {
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

impl Lead for Current {
    // Held before it runs: one tied a moment late has already started another, which the job never knows of.
    fn led(&self, mut command: Command) -> Result<Held> {
        command.creation_flags(CREATE_NO_WINDOW.0 | CREATE_SUSPENDED.0);
        let mut child = command.spawn()?;
        let held = Job::holding(&child).and_then(|job| {
            woken(&child)?;
            Ok(job)
        });
        match held {
            Ok(job) => Ok(Held {
                child,
                leash: Box::new(Emptied(job)),
            }),
            Err(why) => {
                let _ = child.kill();
                let _ = child.wait();
                Err(why)
            }
        }
    }
}

// The standard library lets go of the handle of its one thread, so it is found again by the program it belongs to.
#[allow(unsafe_code)]
fn woken(child: &Child) -> Result<()> {
    // SAFETY: the snapshot is ours from here on.
    let all = unsafe {
        let all = CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0)?;
        OwnedHandle::from_raw_handle(all.0)
    };
    let snapshot = HANDLE(all.as_raw_handle());
    let mut one = THREADENTRY32 {
        dwSize: std::mem::size_of::<THREADENTRY32>() as u32,
        ..THREADENTRY32::default()
    };
    // SAFETY: the snapshot is alive and the entry says its own size.
    let mut more = unsafe { Thread32First(snapshot, &raw mut one) };
    while more.is_ok() {
        if one.th32OwnerProcessID == child.id() {
            // SAFETY: the thread is of a child of ours that has not run yet, and its handle is ours from here on.
            unsafe {
                let thread = OpenThread(THREAD_SUSPEND_RESUME, false, one.th32ThreadID)?;
                let ours = OwnedHandle::from_raw_handle(thread.0);
                let was = ResumeThread(thread);
                drop(ours);
                return match was {
                    u32::MAX => Err(Error::last_os_error()),
                    _ => Ok(()),
                };
            }
        }
        // SAFETY: as above.
        more = unsafe { Thread32Next(snapshot, &raw mut one) };
    }
    Err(Error::other("the program has no thread to wake"))
}
