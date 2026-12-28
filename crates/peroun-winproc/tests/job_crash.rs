#![cfg(windows)]

use peroun_winproc::Job;

const KILL_ON_JOB_CLOSE: u32 = 0x2000;
const PROCESS_MEMORY: u32 = 0x100;
const DIE_ON_UNHANDLED_EXCEPTION: u32 = 0x400;

#[test]
fn a_crash_in_the_job_ends_without_a_report() {
    let job = Job::kill_on_close().unwrap();
    job.limit_memory(64 * 1024 * 1024).unwrap();
    assert_eq!(job.limit_flags().unwrap() & DIE_ON_UNHANDLED_EXCEPTION, 0);
    job.die_on_unhandled_exception().unwrap();
    let flags = job.limit_flags().unwrap();
    assert_ne!(flags & DIE_ON_UNHANDLED_EXCEPTION, 0, "{flags:#x}");
    assert_ne!(
        flags & PROCESS_MEMORY,
        0,
        "the memory limit is kept: {flags:#x}"
    );
    assert_ne!(flags & KILL_ON_JOB_CLOSE, 0, "{flags:#x}");
}
