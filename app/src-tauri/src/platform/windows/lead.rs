use std::io::{Error, Result};
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::os::windows::process::CommandExt;
use std::process::{Child, Command};
use std::time::{Duration, Instant};

use tisty_talks::open::{Held, Leash};
use windows::Win32::Foundation::{ERROR_MORE_DATA, HANDLE};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, TH32CS_SNAPTHREAD, THREADENTRY32, Thread32First, Thread32Next,
};
use windows::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, IsProcessInJob, JOB_OBJECT_LIMIT,
    JOB_OBJECT_LIMIT_ACTIVE_PROCESS, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    JOBOBJECT_BASIC_PROCESS_ID_LIST, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
    JobObjectBasicProcessIdList, JobObjectExtendedLimitInformation, QueryInformationJobObject,
    SetInformationJobObject, TerminateJobObject,
};
use windows::Win32::System::Threading::{
    CREATE_NO_WINDOW, CREATE_SUSPENDED, OpenProcess, OpenThread, PROCESS_QUERY_LIMITED_INFORMATION,
    PROCESS_SYNCHRONIZE, ResumeThread, THREAD_SUSPEND_RESUME, WaitForSingleObject,
};
use windows::core::BOOL;

use crate::platform::{Current, Lead};

const EMPTIED_WITHIN: Duration = Duration::from_secs(5);
const NUMBERS_AT_MOST: usize = 100_000;

/// Ends with its last handle, and Tisty holds the only one: however Tisty ends, so does all in it.
struct Emptied(OwnedHandle);

impl Leash for Emptied {}

impl Emptied {
    #[allow(unsafe_code)]
    fn holding(child: &Child) -> Result<Self> {
        // SAFETY: the job handle is ours from here on.
        let job = Self(unsafe { OwnedHandle::from_raw_handle(CreateJobObjectW(None, None)?.0) });
        job.limited(JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE, 0)?;
        // SAFETY: both handles are alive in this call: the job is ours and the child is in the caller's hands.
        unsafe { AssignProcessToJobObject(job.job(), HANDLE(child.as_raw_handle()))? };
        Ok(job)
    }

    fn job(&self) -> HANDLE {
        HANDLE(self.0.as_raw_handle())
    }

    #[allow(unsafe_code)]
    fn limited(&self, flags: JOB_OBJECT_LIMIT, many: u32) -> Result<()> {
        let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        limits.BasicLimitInformation.LimitFlags = flags;
        limits.BasicLimitInformation.ActiveProcessLimit = many;
        // SAFETY: the job handle is ours while this lives, and the limits are read during the call alone.
        unsafe {
            SetInformationJobObject(
                self.job(),
                JobObjectExtendedLimitInformation,
                (&raw const limits).cast(),
                std::mem::size_of_val(&limits) as u32,
            )?;
        }
        Ok(())
    }

    /// Nothing more may start in it. What already runs goes on.
    fn full(&self) -> Result<()> {
        let flags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE | JOB_OBJECT_LIMIT_ACTIVE_PROCESS;
        self.limited(flags, 1)
    }

    /// Every program in it, held by a handle, which is what tells when each is truly gone.
    fn all(&self) -> Vec<OwnedHandle> {
        self.numbers()
            .into_iter()
            .filter_map(|one| self.held(one))
            .collect()
    }

    #[allow(unsafe_code)]
    fn held(&self, number: u32) -> Option<OwnedHandle> {
        let mut ours = BOOL::default();
        // SAFETY: the handle is ours from here on, and the answer is read after the call says it was written.
        unsafe {
            let rights = PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION;
            let one = OpenProcess(rights, false, number).ok()?;
            let one = OwnedHandle::from_raw_handle(one.0);
            // One that ended may have left its number to another.
            IsProcessInJob(HANDLE(one.as_raw_handle()), Some(self.job()), &raw mut ours).ok()?;
            ours.as_bool().then_some(one)
        }
    }

    #[allow(unsafe_code)]
    fn numbers(&self) -> Vec<u32> {
        const HEAD: usize = std::mem::offset_of!(JOBOBJECT_BASIC_PROCESS_ID_LIST, ProcessIdList);
        const EACH: usize = std::mem::size_of::<usize>();
        let mut room = 64;
        loop {
            let mut told = vec![0_usize; HEAD / EACH + room];
            // SAFETY: the job is ours while this lives, and it writes no more than the room it is told of.
            let asked = unsafe {
                QueryInformationJobObject(
                    Some(self.job()),
                    JobObjectBasicProcessIdList,
                    told.as_mut_ptr().cast(),
                    std::mem::size_of_val(told.as_slice()) as u32,
                    None,
                )
            };
            let short = asked
                .as_ref()
                .is_err_and(|why| why.code() == ERROR_MORE_DATA.to_hresult());
            if short && room < NUMBERS_AT_MOST {
                room *= 4;
                continue;
            }
            // What the list does not fill stays zero, and no program has that number.
            let numbers = told.into_iter().skip(HEAD / EACH);
            return numbers
                .filter(|one| *one != 0)
                .map(|one| one as u32)
                .collect();
        }
    }
}

impl Drop for Emptied {
    // Ending them all does not wait, and the job counts none while they still end: whoever hears they are gone may look at once.
    #[allow(unsafe_code)]
    fn drop(&mut self) {
        let _ = self.full();
        let all = self.all();
        // SAFETY: the job is ours, and nothing but the agent and what it started is in it.
        let _ = unsafe { TerminateJobObject(self.job(), 1) };
        let began = Instant::now();
        for one in all {
            let left = EMPTIED_WITHIN.saturating_sub(began.elapsed());
            // SAFETY: the handle is ours until the end of this turn.
            unsafe { WaitForSingleObject(HANDLE(one.as_raw_handle()), left.as_millis() as u32) };
        }
    }
}

impl Lead for Current {
    // Held before it runs: one tied a moment late has already started another, which the job never knows of.
    fn led(&self, mut command: Command) -> Result<Held> {
        command.creation_flags(CREATE_NO_WINDOW.0 | CREATE_SUSPENDED.0);
        let mut child = command.spawn()?;
        let held = Emptied::holding(&child).and_then(|job| {
            woken(&child)?;
            Ok(job)
        });
        match held {
            Ok(job) => Ok(Held {
                child,
                leash: Box::new(job),
            }),
            Err(why) => {
                let _ = child.kill();
                let _ = child.wait();
                Err(why)
            }
        }
    }
}

// Every thread of it, for a watcher of the computer may have put one of its own beside the one that waits.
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
    let mut waited = false;
    while more.is_ok() {
        if one.th32OwnerProcessID == child.id() {
            // SAFETY: the thread is of a child of ours that has not run yet, and its handle is ours from here on.
            unsafe {
                let thread = OpenThread(THREAD_SUSPEND_RESUME, false, one.th32ThreadID)?;
                let ours = OwnedHandle::from_raw_handle(thread.0);
                match ResumeThread(thread) {
                    u32::MAX => return Err(Error::last_os_error()),
                    was => waited |= was > 0,
                }
                drop(ours);
            }
        }
        // SAFETY: as above.
        more = unsafe { Thread32Next(snapshot, &raw mut one) };
    }
    match waited {
        true => Ok(()),
        false => Err(Error::other("the program has no thread to wake")),
    }
}

#[cfg(test)]
#[path = "lead_test.rs"]
mod tests;
