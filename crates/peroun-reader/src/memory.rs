//! The reader's memory bounds and the seal after the first open.

use std::io;

use peroun_reader_protocol::limits::Limits;

use crate::alloc::Bounded;

/// The heap cap everywhere, and the address space on Linux; macOS refuses any finite one, so the
/// allocator is the bound there.
pub fn apply(alloc: &'static Bounded, limits: &Limits) -> io::Result<()> {
    alloc
        .set_limit(limits.heap)
        .map_err(|()| io::Error::other("the heap cap is below what is allocated"))?;
    #[cfg(target_os = "linux")]
    {
        use nix::sys::resource::{Resource, getrlimit, setrlimit};
        let (_, hard) = getrlimit(Resource::RLIMIT_AS)?;
        let limit = limits.address_space.min(hard);
        setrlimit(Resource::RLIMIT_AS, limit, limit)?;
    }
    Ok(())
}

pub fn seal() -> io::Result<()> {
    #[cfg(unix)]
    unix::seal()?;
    Ok(())
}

#[cfg(unix)]
mod unix {
    use std::fs::{self, File};
    use std::io;
    use std::os::fd::{AsRawFd, IntoRawFd, RawFd};

    use nix::sys::resource::{Resource, setrlimit};

    fn listed() -> io::Result<Vec<RawFd>> {
        let dir = if cfg!(target_os = "linux") {
            "/proc/self/fd"
        } else {
            "/dev/fd"
        };
        let mut listed = Vec::new();
        for entry in fs::read_dir(dir)? {
            if let Some(fd) = entry?.file_name().to_str().and_then(|n| n.parse().ok()) {
                listed.push(fd);
            }
        }
        // The listing's own descriptor took the lowest free slot and is free again now.
        let probe = File::open("/dev/null")?;
        listed.retain(|&fd| fd != probe.as_raw_fd());
        Ok(listed)
    }

    // No slot at or below the highest descriptor stays free, so no file or socket can open. Known
    // limits: macOS can still start a program with inherited standard streams, RLIMIT_NPROC does
    // not bind a reader run as root, and code running through a memory-safety bug can close a
    // descriptor and reopen its slot; the seal stops logic bugs, not code execution.
    pub(super) fn seal() -> io::Result<()> {
        let highest = listed()?.into_iter().max().unwrap_or(2);
        loop {
            let filler = File::open("/dev/null")?;
            if filler.as_raw_fd() > highest {
                break;
            }
            let _ = filler.into_raw_fd();
        }
        let open = u64::try_from(highest).map_err(io::Error::other)? + 1;
        setrlimit(Resource::RLIMIT_FSIZE, 0, 0)?;
        setrlimit(Resource::RLIMIT_NOFILE, open, open)?;
        #[cfg(target_os = "linux")]
        {
            setrlimit(Resource::RLIMIT_NPROC, 0, 0)?;
            nix::sys::prctl::set_no_new_privs()?;
        }
        Ok(())
    }
}
