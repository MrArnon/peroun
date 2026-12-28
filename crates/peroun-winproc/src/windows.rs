#![allow(unsafe_code)]

use std::io;
use std::ptr;

use windows_sys::Win32::Foundation::{
    CloseHandle, ERROR_MORE_DATA, FILETIME, HANDLE, WAIT_FAILED, WAIT_OBJECT_0,
};
use windows_sys::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    JOBOBJECT_BASIC_LIMIT_INFORMATION, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
    JobObjectBasicProcessIdList, JobObjectExtendedLimitInformation, QueryInformationJobObject,
    SetInformationJobObject, TerminateJobObject,
};
use windows_sys::Win32::System::Threading::{
    GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SET_QUOTA,
    PROCESS_SYNCHRONIZE, PROCESS_TERMINATE, WaitForSingleObject,
};

use crate::{Started, filetime_to_unix_ms, open_error_means_gone};

// The process-id list is decoded from machine words in its 64-bit layout.
const _: () = assert!(size_of::<usize>() == 8);

const FIRST_IDS: usize = 64;
const MOST_IDS: usize = 65_536;

pub fn started(pid: u32) -> Started {
    // SAFETY: the call takes no pointers and no handles; a failure answers null, checked below.
    let raw = unsafe {
        OpenProcess(
            PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE,
            0,
            pid,
        )
    };
    let Some(process) = OwnedHandle::new(raw) else {
        let code = io::Error::last_os_error().raw_os_error().unwrap_or(0);
        return if open_error_means_gone(code.cast_unsigned()) {
            Started::Gone
        } else {
            Started::Unknown
        };
    };
    // SAFETY: `process` owns an open handle with `SYNCHRONIZE` access and outlives the call.
    match unsafe { WaitForSingleObject(process.raw(), 0) } {
        WAIT_OBJECT_0 => return Started::Gone,
        WAIT_FAILED => return Started::Unknown,
        _ => {}
    }
    let mut creation = FILETIME::default();
    let mut exit = FILETIME::default();
    let mut kernel = FILETIME::default();
    let mut user = FILETIME::default();
    // SAFETY: `process` owns an open handle with `PROCESS_QUERY_LIMITED_INFORMATION` access and
    // outlives the call; each pointer is to a distinct live local `FILETIME`, which the call
    // only writes.
    let ok = unsafe {
        GetProcessTimes(
            process.raw(),
            &mut creation,
            &mut exit,
            &mut kernel,
            &mut user,
        )
    };
    if ok == 0 {
        return Started::Unknown;
    }
    let ticks = (u64::from(creation.dwHighDateTime) << 32) | u64::from(creation.dwLowDateTime);
    filetime_to_unix_ms(ticks).map_or(Started::Unknown, Started::At)
}

/// The raw handle as an integer, so `Job` is `Send` and `Sync` without an `unsafe impl`.
#[derive(Debug)]
struct OwnedHandle(usize);

impl OwnedHandle {
    /// Owns a handle a call answered open; `None` for the null a failed call answers.
    fn new(raw: HANDLE) -> Option<OwnedHandle> {
        (!raw.is_null()).then(|| OwnedHandle(raw.addr()))
    }

    fn raw(&self) -> HANDLE {
        ptr::without_provenance_mut(self.0)
    }
}

impl Drop for OwnedHandle {
    fn drop(&mut self) {
        let raw = self.raw();
        // SAFETY: `raw` is an open handle that only this value owns; the value is neither `Clone`
        // nor `Copy`, so the handle is closed exactly once.
        let _ = unsafe { CloseHandle(raw) };
    }
}

/// The last system error, its message starting with the name of the call that failed.
fn failed(call: &str) -> io::Error {
    named(call, io::Error::last_os_error())
}

fn named(call: &str, err: io::Error) -> io::Error {
    io::Error::new(err.kind(), format!("{call}: {err}"))
}

#[derive(Debug)]
pub struct Job {
    handle: OwnedHandle,
}

impl Job {
    pub fn kill_on_close() -> io::Result<Job> {
        // SAFETY: a null security-attributes pointer gives the job default security and a handle
        // that children do not inherit; a null name leaves the job unnamed.
        let raw = unsafe { CreateJobObjectW(ptr::null(), ptr::null()) };
        let handle = OwnedHandle::new(raw).ok_or_else(|| failed("CreateJobObjectW"))?;
        let limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION {
            BasicLimitInformation: JOBOBJECT_BASIC_LIMIT_INFORMATION {
                LimitFlags: JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
                ..Default::default()
            },
            ..Default::default()
        };
        let size = u32::try_from(size_of_val(&limits)).expect("the limits fit in u32 bytes");
        // SAFETY: `handle` owns the job just created, with all access, and outlives the call; the
        // pointer is to `limits`, a live `JOBOBJECT_EXTENDED_LIMIT_INFORMATION` of `size` bytes,
        // which the call only reads.
        let ok = unsafe {
            SetInformationJobObject(
                handle.raw(),
                JobObjectExtendedLimitInformation,
                (&raw const limits).cast(),
                size,
            )
        };
        if ok == 0 {
            return Err(failed("SetInformationJobObject"));
        }
        Ok(Job { handle })
    }

    pub fn assign(&self, pid: u32) -> io::Result<()> {
        // SAFETY: the call takes no pointers and no handles; a failure answers null, checked below.
        let raw = unsafe { OpenProcess(PROCESS_SET_QUOTA | PROCESS_TERMINATE, 0, pid) };
        let process = OwnedHandle::new(raw).ok_or_else(|| failed("OpenProcess"))?;
        // SAFETY: `self.handle` owns an open job handle with all access and `process` an open
        // process handle with the `PROCESS_SET_QUOTA | PROCESS_TERMINATE` access the call needs;
        // both outlive the call.
        let ok = unsafe { AssignProcessToJobObject(self.handle.raw(), process.raw()) };
        if ok == 0 {
            return Err(failed("AssignProcessToJobObject"));
        }
        Ok(())
    }

    pub fn terminate(&self) -> io::Result<()> {
        // SAFETY: `self.handle` owns an open job handle with all access and outlives the call.
        let ok = unsafe { TerminateJobObject(self.handle.raw(), 1) };
        if ok == 0 {
            return Err(failed("TerminateJobObject"));
        }
        Ok(())
    }

    pub fn process_ids(&self) -> io::Result<Vec<u32>> {
        let mut ids = FIRST_IDS;
        loop {
            // Word 0 holds the two counts and the ids follow, so `usize` words align the buffer as
            // the structure.
            let mut words = vec![0usize; 1 + ids];
            let size =
                u32::try_from(size_of_val(words.as_slice())).expect("the list fits in u32 bytes");
            // SAFETY: `self.handle` owns an open job handle with all access and outlives the call;
            // the pointer is to the start of `words`, `size` bytes aligned as a `usize` like the
            // structure, which the call only writes; a null length pointer asks for no length.
            let ok = unsafe {
                QueryInformationJobObject(
                    self.handle.raw(),
                    JobObjectBasicProcessIdList,
                    words.as_mut_ptr().cast(),
                    size,
                    ptr::null_mut(),
                )
            };
            let mut cut = false;
            if ok == 0 {
                let err = io::Error::last_os_error();
                if err.raw_os_error().map(i32::cast_unsigned) != Some(ERROR_MORE_DATA) {
                    return Err(named("QueryInformationJobObject", err));
                }
                cut = true;
            }
            let header = words[0] as u64;
            let assigned = header & 0xFFFF_FFFF;
            let listed = header >> 32;
            if cut || assigned > listed {
                if ids < MOST_IDS {
                    ids *= 2;
                    continue;
                }
                return Err(io::Error::other(format!(
                    "QueryInformationJobObject: more than {MOST_IDS} processes"
                )));
            }
            let listed = usize::try_from(listed).map_or(ids, |n| n.min(ids));
            return Ok(words[1..=listed].iter().map(|&id| id as u32).collect());
        }
    }
}

/// The limits of a job, as the system reports them; `None` where none is set.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JobLimits {
    pub process_memory: Option<u64>,
    pub active_processes: Option<u32>,
}

use windows_sys::Win32::System::JobObjects::{
    IsProcessInJob, JOB_OBJECT_LIMIT_ACTIVE_PROCESS, JOB_OBJECT_LIMIT_DIE_ON_UNHANDLED_EXCEPTION,
    JOB_OBJECT_LIMIT_PROCESS_MEMORY,
};
use windows_sys::Win32::System::Threading::GetCurrentProcess;

/// The extended limits of `job`, or of the calling process's own job when `job` is null.
fn job_limits(job: HANDLE) -> io::Result<JOBOBJECT_EXTENDED_LIMIT_INFORMATION> {
    let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
    let size = u32::try_from(size_of_val(&limits)).expect("the limits fit in u32 bytes");
    // SAFETY: `job` is an open job handle with query access that outlives the call, or null for
    // the caller's own job; the pointer is to `limits`, a live
    // `JOBOBJECT_EXTENDED_LIMIT_INFORMATION` of `size` bytes, which the call only writes; a null
    // length pointer asks for no length.
    let ok = unsafe {
        QueryInformationJobObject(
            job,
            JobObjectExtendedLimitInformation,
            (&raw mut limits).cast(),
            size,
            ptr::null_mut(),
        )
    };
    if ok == 0 {
        return Err(failed("QueryInformationJobObject"));
    }
    Ok(limits)
}

impl Job {
    /// Replaces the job's limits with `change` applied to them, so the others are kept.
    fn change_limits(
        &self,
        change: impl FnOnce(&mut JOBOBJECT_EXTENDED_LIMIT_INFORMATION),
    ) -> io::Result<()> {
        let mut limits = job_limits(self.handle.raw())?;
        change(&mut limits);
        let size = u32::try_from(size_of_val(&limits)).expect("the limits fit in u32 bytes");
        // SAFETY: `self.handle` owns an open job handle with all access and outlives the call;
        // the pointer is to `limits`, a live `JOBOBJECT_EXTENDED_LIMIT_INFORMATION` of `size`
        // bytes, which the call only reads.
        let ok = unsafe {
            SetInformationJobObject(
                self.handle.raw(),
                JobObjectExtendedLimitInformation,
                (&raw const limits).cast(),
                size,
            )
        };
        if ok == 0 {
            return Err(failed("SetInformationJobObject"));
        }
        Ok(())
    }

    pub fn limit_memory(&self, bytes: u64) -> io::Result<()> {
        let bytes = usize::try_from(bytes).map_err(io::Error::other)?;
        self.change_limits(|limits| {
            limits.BasicLimitInformation.LimitFlags |= JOB_OBJECT_LIMIT_PROCESS_MEMORY;
            limits.ProcessMemoryLimit = bytes;
        })
    }

    pub fn limit_active_processes(&self, count: u32) -> io::Result<()> {
        self.change_limits(|limits| {
            limits.BasicLimitInformation.LimitFlags |= JOB_OBJECT_LIMIT_ACTIVE_PROCESS;
            limits.BasicLimitInformation.ActiveProcessLimit = count;
        })
    }

    /// A process in the job that crashes ends at once, with no error report or dump of its
    /// memory.
    pub fn die_on_unhandled_exception(&self) -> io::Result<()> {
        self.change_limits(|limits| {
            limits.BasicLimitInformation.LimitFlags |= JOB_OBJECT_LIMIT_DIE_ON_UNHANDLED_EXCEPTION;
        })
    }

    /// The job's limit flags (`JOB_OBJECT_LIMIT_*`), as the system reports them.
    pub fn limit_flags(&self) -> io::Result<u32> {
        Ok(job_limits(self.handle.raw())?
            .BasicLimitInformation
            .LimitFlags)
    }
}

/// The limits of the job the calling process is in; both `None` when it is in none.
pub fn current_job_limits() -> io::Result<JobLimits> {
    // SAFETY: the call takes no arguments and answers the process's pseudo handle.
    let process = unsafe { GetCurrentProcess() };
    let mut in_job = 0;
    // SAFETY: `process` is the always-valid pseudo handle of this process; a null job handle asks
    // about any job; the pointer is to `in_job`, a live `BOOL` the call only writes.
    let ok = unsafe { IsProcessInJob(process, ptr::null_mut(), &raw mut in_job) };
    if ok == 0 {
        return Err(failed("IsProcessInJob"));
    }
    if in_job == 0 {
        return Ok(JobLimits::default());
    }
    let limits = job_limits(ptr::null_mut())?;
    let flags = limits.BasicLimitInformation.LimitFlags;
    Ok(JobLimits {
        process_memory: (flags & JOB_OBJECT_LIMIT_PROCESS_MEMORY != 0)
            .then_some(limits.ProcessMemoryLimit as u64),
        active_processes: (flags & JOB_OBJECT_LIMIT_ACTIVE_PROCESS != 0)
            .then_some(limits.BasicLimitInformation.ActiveProcessLimit),
    })
}
