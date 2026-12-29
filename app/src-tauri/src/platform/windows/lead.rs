use std::io::{Error, Result};
use std::os::windows::io::{FromRawHandle, OwnedHandle};
use std::os::windows::process::CommandExt;
use std::process::{Child, Command};

use tisty_core::processes::Tied;
use tisty_talks::open::{Held, Leash};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, TH32CS_SNAPTHREAD, THREADENTRY32, Thread32First, Thread32Next,
};
use windows::Win32::System::Threading::{
    CREATE_NO_WINDOW, CREATE_SUSPENDED, OpenThread, ResumeThread, THREAD_SUSPEND_RESUME,
};

use crate::platform::{Current, Lead, Tether};

struct Job(#[allow(dead_code, reason = "held only to be dropped")] Tied);

impl Leash for Job {}

impl Lead for Current {
    // Held before it runs: one tied a moment late has already started another, which the job never knows of.
    fn led(&self, mut command: Command) -> Result<Held> {
        command.creation_flags(CREATE_NO_WINDOW.0 | CREATE_SUSPENDED.0);
        let mut child = command.spawn()?;
        let held = self.tethered(&child).and_then(|tied| {
            woken(&child)?;
            Ok(tied)
        });
        match held {
            Ok(tied) => Ok(Held {
                child,
                leash: Box::new(Job(tied)),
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
    let snapshot =
        windows::Win32::Foundation::HANDLE(std::os::windows::io::AsRawHandle::as_raw_handle(&all));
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
