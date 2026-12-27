use peroun_winproc::{FILETIME_UNIX_EPOCH, filetime_to_unix_ms, open_error_means_gone};

#[test]
fn filetime_converts_at_and_after_the_epoch() {
    assert_eq!(filetime_to_unix_ms(FILETIME_UNIX_EPOCH), Some(0));
    assert_eq!(filetime_to_unix_ms(FILETIME_UNIX_EPOCH + 9_999), Some(0));
    assert_eq!(filetime_to_unix_ms(FILETIME_UNIX_EPOCH + 10_000), Some(1));
    assert_eq!(
        filetime_to_unix_ms(134_429_760_000_000_000),
        Some(1_798_502_400_000)
    );
    assert_eq!(
        filetime_to_unix_ms(u64::MAX),
        Some((u64::MAX - FILETIME_UNIX_EPOCH) / 10_000)
    );
}

#[test]
fn filetime_before_1970_is_none() {
    assert_eq!(filetime_to_unix_ms(0), None);
    assert_eq!(filetime_to_unix_ms(FILETIME_UNIX_EPOCH - 1), None);
}

#[test]
fn open_errors_classify() {
    assert!(open_error_means_gone(87));
    for code in [0, 5, 6] {
        assert!(!open_error_means_gone(code), "{code} is not gone");
    }
}

#[cfg(windows)]
mod on_windows {
    use std::os::windows::process::CommandExt;
    use std::path::PathBuf;
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

    use peroun_winproc::{Started, started};

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    fn system32() -> PathBuf {
        std::env::var_os("SystemRoot")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .unwrap_or_else(|| PathBuf::from(r"C:\Windows"))
            .join("System32")
    }

    fn now_ms() -> u64 {
        u64::try_from(
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_millis(),
        )
        .unwrap()
    }

    fn quiet(program: PathBuf) -> Command {
        let mut command = Command::new(program);
        command
            .creation_flags(CREATE_NO_WINDOW)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        command
    }

    #[test]
    fn a_live_child_has_its_start_time() {
        let before = now_ms();
        let mut child = quiet(system32().join("PING.EXE"))
            .args(["-n", "30", "127.0.0.1"])
            .spawn()
            .unwrap();
        let after = now_ms();
        let answer = started(child.id());
        let _ = child.kill();
        let _ = child.wait();
        match answer {
            Started::At(ms) => assert!(
                before.saturating_sub(1_000) <= ms && ms <= after + 1_000,
                "start {ms} is outside {before}..={after} with a second's margin"
            ),
            other => panic!("expected a start time, got {other:?}"),
        }
    }

    #[test]
    fn an_exited_child_is_gone() {
        let mut child = quiet(system32().join("cmd.exe"))
            .args(["/d", "/c", "exit", "0"])
            .spawn()
            .unwrap();
        let pid = child.id();
        child.wait().unwrap();
        assert_eq!(started(pid), Started::Gone, "while the child is held");
        drop(child);
        assert_eq!(started(pid), Started::Gone, "after the child is dropped");
    }

    #[test]
    fn a_pid_that_never_existed_is_gone() {
        assert_eq!(started(0xFFFF_FFFC), Started::Gone);
    }

    #[test]
    fn start_times_are_quick() {
        let pid = std::process::id();
        let clock = Instant::now();
        for _ in 0..200 {
            let answer = started(pid);
            assert!(matches!(answer, Started::At(_)), "got {answer:?}");
        }
        let spent = clock.elapsed();
        assert!(spent < Duration::from_secs(2), "200 calls took {spent:?}");
    }
}
