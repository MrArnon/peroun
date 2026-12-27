use peroun_winproc::{
    ERROR_ACCESS_DENIED, ERROR_INVALID_PARAMETER, FILETIME_UNIX_EPOCH, Started,
    filetime_to_unix_ms, open_error_means_gone,
};

fn is_copy<T: Copy>() {}

#[test]
fn winproc_arithmetic_is_declared() {
    assert_eq!(ERROR_ACCESS_DENIED, 5u32);
    assert_eq!(ERROR_INVALID_PARAMETER, 87u32);
    assert_eq!(FILETIME_UNIX_EPOCH, 116_444_736_000_000_000u64);

    let _: Option<u64> = filetime_to_unix_ms(0);
    let _: bool = open_error_means_gone(0);

    assert_ne!(Started::At(1), Started::Gone);
    is_copy::<Started>();
    let first = Started::Unknown;
    let second = first;
    assert_eq!(first, second);
}

#[cfg(windows)]
#[test]
fn winproc_windows_api_is_declared() {
    use std::io;

    use peroun_winproc::{Job, started};

    fn needs<T: Send + Sync>() {}

    let _: fn(u32) -> Started = started;
    let _: fn() -> io::Result<Job> = Job::kill_on_close;
    let _: fn(&Job, u32) -> io::Result<()> = Job::assign;
    let _: fn(&Job) -> io::Result<()> = Job::terminate;
    let _: fn(&Job) -> io::Result<Vec<u32>> = Job::process_ids;
    needs::<Job>();
}
