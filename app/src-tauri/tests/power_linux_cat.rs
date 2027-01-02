#![cfg(target_os = "linux")]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use peroun_lib::power::{PowerState, PowerView, linux_backend_in};

const HELPER_DIRS: &str = "PEROUN_FAKE_CAT_DIRS";
const NO_CAT: &str = "Keeping awake needs cat, which was not found.";

fn script(path: &Path, body: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, body).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

// A fake `systemd-inhibit` that records its pid and arguments in `log`, then runs its last
// argument, the held program.
fn fake_inhibit(dir: &Path, log: &Path) {
    let l = log.display();
    let body = format!(
        "#!/bin/sh\nif [ \"$1\" = \"--help\" ]; then\n\
         \x20 echo 'systemd-inhibit [OPTIONS...] COMMAND ...'\n\
         \x20 echo '     --what=WHAT          Operations to inhibit'\n\
         \x20 exit 0\nfi\n\
         for a in \"$@\"; do printf '%s\\n' \"$a\"; done > '{l}/args.tmp'\n\
         mv '{l}/args.tmp' '{l}/args'\n\
         echo $$ > '{l}/pid.tmp'\nmv '{l}/pid.tmp' '{l}/pid'\n\
         for a in \"$@\"; do last=\"$a\"; done\n\
         exec \"$last\"\n"
    );
    script(&dir.join("systemd-inhibit"), &body);
}

// A fake `cat` that notes it ran, then reads its input to the end.
fn fake_cat(dir: &Path, log: &Path) {
    let l = log.display();
    let body = format!(
        "#!/bin/sh\necho $$ > '{l}/cat.tmp'\nmv '{l}/cat.tmp' '{l}/cat'\n\
         while read -r _; do :; done\n"
    );
    script(&dir.join("cat"), &body);
}

fn wait_for(limit: Duration, mut done: impl FnMut() -> bool) -> bool {
    let start = Instant::now();
    while start.elapsed() < limit {
        if done() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    done()
}

fn helper_dirs() -> Option<(PathBuf, Vec<PathBuf>)> {
    let joined = std::env::var_os(HELPER_DIRS)?;
    let mut paths: Vec<PathBuf> = std::env::split_paths(&joined).collect();
    let log = paths.remove(0);
    Some((log, paths))
}

// Re-runs this test binary for one test, in helper mode: the log folder, then the folders the
// backend looks in.
fn helper(test: &str, log: &Path, folders: &[PathBuf]) -> Command {
    let mut all = vec![log.to_path_buf()];
    all.extend(folders.iter().cloned());
    let mut command = Command::new(std::env::current_exe().unwrap());
    command
        .args(["--exact", test, "--nocapture", "--test-threads=1"])
        .env(HELPER_DIRS, std::env::join_paths(all).unwrap())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    command
}

fn held_program(log: &Path) -> String {
    let recorded = fs::read_to_string(log.join("args")).expect("the inhibitor never ran");
    recorded.lines().last().expect("no arguments").to_string()
}

#[test]
fn cat_is_found_beside_the_inhibitor() {
    if let Some((log, folders)) = helper_dirs() {
        let backend = linux_backend_in(folders);
        backend.hold(false).expect("the fake holds");
        assert!(
            wait_for(Duration::from_secs(10), || log.join("cat").exists()),
            "the fake cat never started"
        );
        backend.release();
        return;
    }

    let tmp = tempfile::tempdir().unwrap();
    let log = tmp.path().join("log");
    fs::create_dir_all(&log).unwrap();
    let first = tmp.path().join("first");
    let second = tmp.path().join("second");
    fake_inhibit(&first, &log);
    fake_cat(&first, &log);
    fake_cat(&second, &log);
    let folders = [first.clone(), second.clone()];
    let status = helper("cat_is_found_beside_the_inhibitor", &log, &folders)
        .status()
        .unwrap();
    assert!(status.success(), "the helper failed beside the inhibitor");
    assert_eq!(held_program(&log), first.join("cat").to_string_lossy());

    let tmp = tempfile::tempdir().unwrap();
    let log = tmp.path().join("log");
    fs::create_dir_all(&log).unwrap();
    let first = tmp.path().join("first");
    let second = tmp.path().join("second");
    fake_inhibit(&first, &log);
    fake_cat(&second, &log);
    let folders = [first.clone(), second.clone()];
    let status = helper("cat_is_found_beside_the_inhibitor", &log, &folders)
        .status()
        .unwrap();
    assert!(
        status.success(),
        "the helper failed with cat in the next folder"
    );
    assert_eq!(held_program(&log), second.join("cat").to_string_lossy());
}

#[test]
fn no_cat_means_missing_with_the_note() {
    let tmp = tempfile::tempdir().unwrap();
    let log = tmp.path().join("log");
    fs::create_dir_all(&log).unwrap();
    let dir = tmp.path().join("bin");
    fake_inhibit(&dir, &log);

    let backend = linux_backend_in(vec![dir.clone()]);
    assert_eq!(backend.note().as_deref(), Some(NO_CAT));

    let power = PowerState::new(
        linux_backend_in(vec![dir]),
        Box::new(Instant::now),
        Box::new(|_: &PowerView| {}),
    );
    let view = power.view();
    assert!(!view.held);
    assert_eq!(view.note.as_deref(), Some(NO_CAT));

    power.chat_running(1);
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(2) {
        power.tick();
        assert!(!power.view().held, "held with no cat");
        std::thread::sleep(Duration::from_millis(100));
    }
    let view = power.view();
    assert!(!view.held);
    assert_eq!(view.note.as_deref(), Some(NO_CAT));
    assert!(
        !log.join("pid").exists(),
        "the inhibitor ran with no cat to hold"
    );
    power.release_all();
}
