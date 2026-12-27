#![allow(unsafe_code)]

use std::io;

use windows_sys as _;

use crate::Started;

pub fn started(pid: u32) -> Started {
    let _ = pid;
    Started::Unknown
}

/// The raw handle as an integer, so `Job` is `Send` and `Sync` without an `unsafe impl`.
#[derive(Debug)]
struct OwnedHandle(usize);

impl Drop for OwnedHandle {
    fn drop(&mut self) {
        let _ = self.0;
    }
}

#[derive(Debug)]
pub struct Job {
    handle: OwnedHandle,
}

impl Job {
    pub fn kill_on_close() -> io::Result<Job> {
        Err(io::Error::other("not available yet"))
    }

    pub fn assign(&self, pid: u32) -> io::Result<()> {
        let _ = (&self.handle, pid);
        Err(io::Error::other("not available yet"))
    }

    pub fn terminate(&self) -> io::Result<()> {
        let _ = &self.handle;
        Err(io::Error::other("not available yet"))
    }

    pub fn process_ids(&self) -> io::Result<Vec<u32>> {
        let _ = &self.handle;
        Err(io::Error::other("not available yet"))
    }
}
