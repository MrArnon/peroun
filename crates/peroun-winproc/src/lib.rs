#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Started {
    Gone,
    At(u64),
    Unknown,
}

pub const ERROR_ACCESS_DENIED: u32 = 5;
pub const ERROR_INVALID_PARAMETER: u32 = 87;
pub const FILETIME_UNIX_EPOCH: u64 = 116_444_736_000_000_000;

/// Unix milliseconds of a FILETIME (100 ns ticks since 1601-01-01 UTC); `None` before 1970.
pub fn filetime_to_unix_ms(ticks: u64) -> Option<u64> {
    ticks
        .checked_sub(FILETIME_UNIX_EPOCH)
        .map(|since| since / 10_000)
}

/// Whether `OpenProcess` failing with `code` means there is no such process.
pub fn open_error_means_gone(code: u32) -> bool {
    code == ERROR_INVALID_PARAMETER
}

pub mod open_with;
#[cfg(windows)]
pub mod pipe;
#[cfg(windows)]
pub mod power;
#[cfg_attr(not(windows), allow(dead_code))]
mod shell;
#[cfg(windows)]
pub mod thumbnail;
#[cfg(windows)]
mod windows;

#[cfg(windows)]
pub use windows::{Job, JobLimits, current_job_limits, started};
