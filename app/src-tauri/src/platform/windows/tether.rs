use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::process::Child;

use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT,
    JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
    JobObjectExtendedLimitInformation, SetInformationJobObject,
};

use tisty_core::processes::{Tie, Tied};

use crate::platform::{Current, Tether};

pub(super) struct Job(pub(super) OwnedHandle);

impl Job {
    #[allow(unsafe_code)]
    fn limited(&self, flags: JOB_OBJECT_LIMIT, many: u32) -> std::io::Result<()> {
        let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        limits.BasicLimitInformation.LimitFlags = flags;
        limits.BasicLimitInformation.ActiveProcessLimit = many;
        // SAFETY: the job handle is ours while this lives, and the limits are read during the call alone.
        unsafe {
            SetInformationJobObject(
                HANDLE(self.0.as_raw_handle()),
                JobObjectExtendedLimitInformation,
                (&raw const limits).cast(),
                std::mem::size_of_val(&limits) as u32,
            )?;
        }
        Ok(())
    }
}

impl Tie for Job {
    fn loosed(self: Box<Self>) {
        let _ = self.limited(JOB_OBJECT_LIMIT::default(), 0);
    }
}

impl Tether for Current {
    fn tethered(&self, child: &Child) -> std::io::Result<Tied> {
        Ok(Box::new(Job::holding(child)?))
    }
}

impl Job {
    /// Nothing more may start in it. What already runs goes on.
    #[cfg(test)]
    pub(super) fn full(&self) -> std::io::Result<()> {
        use windows::Win32::System::JobObjects::JOB_OBJECT_LIMIT_ACTIVE_PROCESS;
        let flags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE | JOB_OBJECT_LIMIT_ACTIVE_PROCESS;
        self.limited(flags, 1)
    }

    // The job ends with its last handle, and Tisty holds the only one: however Tisty ends, so does all in it.
    #[allow(unsafe_code)]
    pub(super) fn holding(child: &Child) -> std::io::Result<Self> {
        // SAFETY: the job handle is ours from here on.
        let job = Job(unsafe { OwnedHandle::from_raw_handle(CreateJobObjectW(None, None)?.0) });
        job.limited(JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE, 0)?;
        // SAFETY: both handles are alive in this call: the job is ours and the child is in the caller's hands.
        unsafe {
            AssignProcessToJobObject(HANDLE(job.0.as_raw_handle()), HANDLE(child.as_raw_handle()))?;
        }
        Ok(job)
    }
}
