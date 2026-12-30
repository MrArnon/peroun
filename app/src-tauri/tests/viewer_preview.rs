use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use peroun_lib::ResolvedPaths;
use peroun_lib::viewer::access::ViewerState;
use peroun_lib::viewer::isolated::{ReaderPool, ReaderSpec};
use peroun_lib::viewer::limits::{PREVIEW_NONE, READER_MISSING};
use peroun_lib::viewer::preview::system_preview_with;

fn real_dir() -> (tempfile::TempDir, PathBuf) {
    let tmp = tempfile::tempdir().unwrap();
    let real = fs::canonicalize(tmp.path()).unwrap();
    (tmp, real)
}

fn pool(program: Option<PathBuf>) -> ReaderPool {
    let now: Arc<dyn Fn() -> Instant + Send + Sync> = Arc::new(Instant::now);
    ReaderPool::new(
        ReaderSpec {
            program,
            limits_env: None,
        },
        now,
    )
}

fn reader() -> PathBuf {
    std::env::var_os("PEROUN_READER")
        .map(PathBuf::from)
        .or_else(peroun_lib::viewer::reader_program)
        .expect("PEROUN_READER names the built reader")
}

fn grant(state: &ViewerState, root: &Path, path: &Path) -> String {
    let known = [root.to_path_buf()];
    let (id, _granted) = state
        .admit(path.to_str().unwrap(), &ResolvedPaths::new(8), &known)
        .unwrap_or_else(|e| panic!("{}: refused with {e:?}", path.display()));
    id
}

#[test]
fn system_preview_asks_a_one_shot_reader() {
    let (_tmp, root) = real_dir();
    let file = root.join("fake-drawing.bin");
    fs::write(&file, b"fake bytes the system cannot draw").unwrap();
    let state = ViewerState::default();
    let id = grant(&state, &root, &file);

    let readers = pool(Some(reader()));
    let answer = system_preview_with(&state, &readers, &id);
    #[cfg(not(windows))]
    assert_eq!(answer, Err(PREVIEW_NONE.to_string()));
    #[cfg(windows)]
    match &answer {
        Ok(bytes) => assert!(bytes.starts_with(b"\x89PNG\r\n\x1a\n"), "not a PNG"),
        Err(line) => assert_eq!(line, PREVIEW_NONE),
    }
    assert_eq!(readers.live(), 0, "the one-shot reader is still running");

    let folder = root.join("fake-folder.bin");
    fs::write(&folder, b"fake bytes").unwrap();
    let folder_id = grant(&state, &root, &folder);
    fs::remove_file(&folder).unwrap();
    fs::create_dir(&folder).unwrap();
    let missing = pool(None);
    let refused = system_preview_with(&state, &missing, &folder_id);
    assert!(refused.is_err(), "a folder was previewed");
    assert_ne!(
        refused,
        Err(READER_MISSING.to_string()),
        "a reader was asked for a folder"
    );
    assert!(system_preview_with(&state, &readers, &folder_id).is_err());
    assert_eq!(readers.live(), 0);

    assert_eq!(
        system_preview_with(&state, &missing, &id),
        Err(READER_MISSING.to_string())
    );
    assert_eq!(missing.live(), 0);
}

const LIST_ACTIVATABLE: [&str; 8] = [
    "call",
    "--session",
    "--dest",
    "org.freedesktop.DBus",
    "--object-path",
    "/org/freedesktop/DBus",
    "--method",
    "org.freedesktop.DBus.ListActivatableNames",
];

const LIST_OWNED: [&str; 8] = [
    "call",
    "--session",
    "--dest",
    "org.freedesktop.DBus",
    "--object-path",
    "/org/freedesktop/DBus",
    "--method",
    "org.freedesktop.DBus.ListNames",
];

const WITHOUT_NAME: &str = "(['org.freedesktop.DBus', ':1.2', 'org.freedesktop.Notifications'],)\n";

const WITH_NAME: &str =
    "(['org.freedesktop.DBus', ':1.7', 'org.gnome.NautilusPreviewer', 'org.fake.Other'],)\n";

#[derive(Clone, Copy)]
enum Reply {
    Lists(&'static str),
    Fails,
    Nothing,
}

type Calls = Vec<(PathBuf, Vec<String>)>;

// `linux_previewer` with a `run` that answers each list as told and records every call.
fn ask(login_path: &std::ffi::OsStr, activatable: Reply, owned: Reply) -> (Option<PathBuf>, Calls) {
    use std::cell::RefCell;
    use std::process::Output;

    let calls = RefCell::new(Calls::new());
    let run = |program: &Path, args: &[&str]| -> Option<Output> {
        calls.borrow_mut().push((
            program.to_path_buf(),
            args.iter().map(|a| a.to_string()).collect(),
        ));
        let reply = if args.contains(&"org.freedesktop.DBus.ListActivatableNames") {
            activatable
        } else if args.contains(&"org.freedesktop.DBus.ListNames") {
            owned
        } else {
            Reply::Nothing
        };
        match reply {
            Reply::Lists(text) => Some(Output {
                status: exit_status(0),
                stdout: text.as_bytes().to_vec(),
                stderr: Vec::new(),
            }),
            Reply::Fails => Some(Output {
                status: exit_status(1),
                stdout: Vec::new(),
                stderr: b"Error: fake bus error\n".to_vec(),
            }),
            Reply::Nothing => None,
        }
    };
    let found = peroun_lib::viewer::preview::linux_previewer(login_path, &run);
    (found, calls.into_inner())
}

#[cfg(unix)]
fn exit_status(code: i32) -> std::process::ExitStatus {
    use std::os::unix::process::ExitStatusExt;
    std::process::ExitStatus::from_raw(code << 8)
}

#[cfg(windows)]
fn exit_status(code: i32) -> std::process::ExitStatus {
    use std::os::windows::process::ExitStatusExt;
    std::process::ExitStatus::from_raw(code as u32)
}

// The previewer check only finds the program; `run` stands in for running it.
fn fake_program(dir: &Path, name: &str, script: &str) -> PathBuf {
    let path = dir.join(name);
    fs::write(&path, script).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    }
    path
}

fn assert_lists_only(calls: &Calls) {
    for (_program, args) in calls {
        for arg in args {
            assert!(
                !arg.contains("NautilusPreviewer"),
                "a call named the previewer: {args:?}"
            );
            assert!(!arg.contains("Introspect"), "a call introspected: {args:?}");
        }
        assert!(
            *args == LIST_ACTIVATABLE || *args == LIST_OWNED,
            "an unexpected call: {args:?}"
        );
    }
}

#[test]
fn linux_previewer_arguments() {
    use std::ffi::OsString;

    use peroun_lib::viewer::preview::linux_command;

    let (_tmp, base) = real_dir();
    #[cfg(unix)]
    assert!(
        base.to_str()
            .unwrap()
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "/._-".contains(c)),
        "the temporary folder's own name needs encoding: {}",
        base.display()
    );
    let folder = base.join("dir with space");
    fs::create_dir_all(&folder).unwrap();
    let file = folder.join("alpha beta #1.txt");
    fs::write(&file, b"fake text\n").unwrap();
    let gdbus = Path::new("/fake/bin/gdbus");

    let (program, args) = linux_command(gdbus, &file).expect("a command for an absolute path");
    #[cfg(unix)]
    let uri = format!(
        "file://{}/dir%20with%20space/alpha%20beta%20%231.txt",
        base.display()
    );
    // A drive path's URL is `file:///C:/…`; the folder's own part is the system's.
    #[cfg(windows)]
    let uri = format!(
        "{}dir%20with%20space/alpha%20beta%20%231.txt",
        url::Url::from_directory_path(&base).unwrap()
    );
    assert_eq!(uri, url::Url::from_file_path(&file).unwrap().to_string());
    assert_eq!(program, gdbus);
    let expected: Vec<OsString> = [
        "call",
        "--session",
        "--dest",
        "org.gnome.NautilusPreviewer",
        "--object-path",
        "/org/gnome/NautilusPreviewer",
        "--method",
        "org.gnome.NautilusPreviewer.ShowFile",
        uri.as_str(),
        "0",
        "false",
    ]
    .iter()
    .map(OsString::from)
    .collect();
    assert_eq!(args, expected);

    assert_eq!(
        linux_command(gdbus, Path::new("notes/alpha beta.txt")),
        None
    );
    assert_eq!(linux_command(gdbus, Path::new("alpha.txt")), None);
}

#[test]
fn linux_previewer_uses_the_login_path() {
    use std::ffi::OsStr;

    let (_tmp, bin) = real_dir();
    let gdbus = fake_program(&bin, "gdbus", "#!/bin/sh\nexit 1\n");
    let login = bin.clone().into_os_string();
    let mut all = Calls::new();

    let (found, calls) = ask(
        &login,
        Reply::Lists(WITHOUT_NAME),
        Reply::Lists(WITHOUT_NAME),
    );
    assert_eq!(found, None, "found a previewer the bus does not list");
    assert_eq!(calls.len(), 2, "{calls:?}");
    assert_eq!(calls[0].1, LIST_ACTIVATABLE);
    assert_eq!(calls[1].1, LIST_OWNED);
    for (program, _args) in &calls {
        assert_eq!(fs::canonicalize(program).unwrap(), gdbus);
    }
    all.extend(calls);

    let (found, calls) = ask(&login, Reply::Lists(WITH_NAME), Reply::Lists(WITHOUT_NAME));
    let found = found.expect("the activatable name finds the previewer");
    assert_eq!(fs::canonicalize(found).unwrap(), gdbus);
    all.extend(calls);

    let (found, calls) = ask(&login, Reply::Lists(WITHOUT_NAME), Reply::Lists(WITH_NAME));
    let found = found.expect("the owned name finds the previewer");
    assert_eq!(fs::canonicalize(found).unwrap(), gdbus);
    all.extend(calls);
    assert_lists_only(&all);

    let (found, calls) = ask(
        OsStr::new(""),
        Reply::Lists(WITH_NAME),
        Reply::Lists(WITH_NAME),
    );
    assert_eq!(found, None);
    assert!(
        calls.is_empty(),
        "run was called with no login path: {calls:?}"
    );

    let (_other_tmp, empty) = real_dir();
    let (found, calls) = ask(
        empty.as_os_str(),
        Reply::Lists(WITH_NAME),
        Reply::Lists(WITH_NAME),
    );
    assert_eq!(found, None);
    assert!(
        calls.is_empty(),
        "run was called without a gdbus: {calls:?}"
    );
}

#[test]
fn no_previewer_no_button() {
    let (_tmp, bin) = real_dir();
    fake_program(&bin, "gdbus", "#!/bin/sh\nexit 1\n");
    let login = bin.into_os_string();

    for reply in [Reply::Nothing, Reply::Fails] {
        let (found, calls) = ask(&login, reply, reply);
        assert_eq!(found, None);
        assert_eq!(calls.len(), 2, "{calls:?}");
        assert_lists_only(&calls);
    }
}

#[cfg(target_os = "linux")]
fn alive(pid: u32) -> bool {
    Path::new(&format!("/proc/{pid}")).exists()
        && !fs::read_to_string(format!("/proc/{pid}/stat"))
            .map(|s| {
                s.rsplit(')')
                    .next()
                    .unwrap_or("")
                    .trim_start()
                    .starts_with('Z')
            })
            .unwrap_or(true)
}

#[cfg(target_os = "linux")]
fn wait_for(what: &str, done: impl Fn() -> bool) {
    use std::time::Duration;

    let deadline = Instant::now() + Duration::from_secs(10);
    while !done() {
        assert!(Instant::now() < deadline, "{what} within 10 s");
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[cfg(target_os = "linux")]
#[test]
fn linux_quick_look_runs_the_command() {
    use std::ffi::OsString;
    use std::time::Duration;

    use peroun_lib::viewer::preview::linux_command;
    use peroun_lib::viewer::quicklook::QuickLookState;

    let (_tmp, dir) = real_dir();
    let gdbus = fake_program(
        &dir,
        "gdbus",
        "#!/bin/sh\nd=$(dirname \"$0\")\nprintf '%s\\n' \"$@\" > \"$d/.args-$$.tmp\"\nmv \"$d/.args-$$.tmp\" \"$d/args-$$\"\nexec sleep 30\n",
    );
    let files = dir.join("fake files");
    fs::create_dir_all(&files).unwrap();
    let first_file = files.join("first file.txt");
    let second_file = files.join("second #2.txt");
    fs::write(&first_file, b"fake first\n").unwrap();
    fs::write(&second_file, b"fake second\n").unwrap();

    let start = |state: &QuickLookState, file: &Path| -> (u32, Vec<OsString>) {
        let (program, args) = linux_command(&gdbus, file).expect("a previewer command");
        let mut started = state.start_with(&program, &args, &dir);
        for _ in 0..5 {
            if started.is_ok() {
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
            started = state.start_with(&program, &args, &dir);
        }
        started.unwrap();
        (state.pid().expect("a running previewer"), args)
    };
    let written = |pid: u32| dir.join(format!("args-{pid}"));
    let lines = |args: &[OsString]| -> String {
        args.iter()
            .map(|a| format!("{}\n", a.to_str().unwrap()))
            .collect()
    };

    let state = QuickLookState::default();
    let (first, first_args) = start(&state, &first_file);
    wait_for("the first previewer wrote its arguments", || {
        written(first).exists()
    });
    assert_eq!(
        fs::read_to_string(written(first)).unwrap(),
        lines(&first_args)
    );

    let (second, second_args) = start(&state, &second_file);
    assert_ne!(first, second);
    wait_for("the first previewer ended", || !alive(first));
    wait_for("the second previewer wrote its arguments", || {
        written(second).exists()
    });
    assert!(written(first).exists());
    assert_eq!(
        fs::read_to_string(written(second)).unwrap(),
        lines(&second_args)
    );

    state.stop();
}
