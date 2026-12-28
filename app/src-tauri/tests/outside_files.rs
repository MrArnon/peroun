use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use peroun_lib::outside::{
    FOLDER_FROM_OUTSIDE, Found, NOT_FROM_OUTSIDE, OUTSIDE_PATH_MAX, OUTSIDE_PENDING_MAX,
    OutsideLog, open_outside_with, paths_from_args, paths_from_urls,
};
use peroun_lib::viewer::access::ViewerState;
use url::Url;

const REFUSED: &str = "Peroun cannot open this file here";
const CHILD: &str = "PEROUN_FAKE_OUTSIDE_CHILD";

fn base() -> (tempfile::TempDir, PathBuf) {
    let tmp = tempfile::tempdir().unwrap();
    let real = canon(tmp.path());
    (tmp, real)
}

// The plain form of a canonical path: Windows' verbatim prefix dropped.
fn canon(path: &Path) -> PathBuf {
    let real = fs::canonicalize(path).unwrap();
    if cfg!(windows) {
        let text = real.to_string_lossy();
        if let Some(rest) = text.strip_prefix(r"\\?\UNC\") {
            return PathBuf::from(format!(r"\\{rest}"));
        }
        if let Some(rest) = text.strip_prefix(r"\\?\") {
            return PathBuf::from(rest);
        }
    }
    real
}

fn file(path: &Path, text: &str) -> PathBuf {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
    canon(path)
}

fn arg(path: &Path) -> OsString {
    path.as_os_str().to_os_string()
}

fn s(path: &Path) -> String {
    path.to_str().unwrap().to_string()
}

fn numbered(dir: &Path, n: usize) -> Vec<PathBuf> {
    (0..n)
        .map(|i| file(&dir.join(format!("fake-{i:03}.txt")), "fake text"))
        .collect()
}

fn found(paths: Vec<PathBuf>) -> Found {
    Found { paths, folders: 0 }
}

// An argument of exactly `len` bytes naming `target` inside `dir`, padded with `./`.
fn padded(dir: &Path, name: &str, len: usize) -> OsString {
    let head = format!("{}/", dir.display());
    let pad = len - head.len() - name.len();
    let mut text = head;
    text.push_str(&"./".repeat(pad / 2));
    if pad % 2 == 1 {
        text.push('/');
    }
    text.push_str(name);
    assert_eq!(text.len(), len);
    OsString::from(text)
}

#[test]
fn args_keep_existing_files_only() {
    let (_tmp, base) = base();
    let a = file(&base.join("a.txt"), "fake a");
    let b = file(&base.join("b.md"), "# Fake b");
    let folder = base.join("folder");
    fs::create_dir_all(&folder).unwrap();
    let args = vec![
        OsString::from("--fake-option"),
        OsString::from("-psn_0_12345"),
        arg(&a),
        arg(&base.join("missing.txt")),
        arg(&folder),
        arg(&b),
        arg(&a),
    ];
    let got = paths_from_args(&args, &base);
    assert_eq!(got.paths, vec![a.clone(), b.clone()]);
    assert_eq!(got.folders, 1);

    assert_eq!(OUTSIDE_PATH_MAX, 4096);
    if cfg!(unix) {
        let kept = file(&base.join("kept.txt"), "fake kept");
        file(&base.join("over.txt"), "fake over");
        let long = vec![
            padded(&base, "over.txt", OUTSIDE_PATH_MAX + 1),
            padded(&base, "kept.txt", OUTSIDE_PATH_MAX),
        ];
        let got = paths_from_args(&long, &base);
        assert_eq!(got.paths, vec![kept]);
        assert_eq!(got.folders, 0);
    }
}

#[test]
fn relative_args_use_the_launch_folder() {
    let (_tmp, base) = base();
    let launch = base.join("launch");
    let a = file(&launch.join("a.txt"), "fake a");
    let b = file(&launch.join("sub").join("b.txt"), "fake b");
    file(&base.join("only-above.txt"), "fake above");
    let args = vec![
        OsString::from("a.txt"),
        OsString::from(format!("sub{}b.txt", std::path::MAIN_SEPARATOR)),
        OsString::from("only-above.txt"),
    ];
    let got = paths_from_args(&args, &launch);
    assert_eq!(got.paths, vec![a, b]);
    assert_eq!(got.folders, 0);
}

#[cfg(unix)]
#[test]
fn non_utf8_args_are_kept_or_skipped_whole() {
    use std::os::unix::ffi::{OsStrExt, OsStringExt};

    let (_tmp, base) = base();
    let plain = file(&base.join("plain.txt"), "fake plain");
    let mut name = b"fake-".to_vec();
    name.extend_from_slice(&[0xff, 0xfe]);
    name.extend_from_slice(b".txt");
    let odd = base.join(std::ffi::OsStr::from_bytes(&name));
    let missing = base.join(std::ffi::OsStr::from_bytes(b"gone-\xff.txt"));
    let lossy = OsString::from(odd.to_string_lossy().into_owned());

    // Some file systems refuse names that are not UTF-8; the skipped cases still hold there.
    let made = fs::write(&odd, "fake odd").is_ok();
    let got = paths_from_args(&[arg(&missing), arg(&odd), lossy, arg(&plain)], &base);
    if made {
        let kept = canon(&odd);
        assert_eq!(kept.as_os_str().as_bytes(), odd.as_os_str().as_bytes());
        assert_eq!(got.paths, vec![kept, plain]);
        let back = got.paths[0].clone().into_os_string().into_vec();
        assert!(
            back.windows(2).any(|w| w == [0xff, 0xfe]),
            "the name was cut"
        );
    } else {
        eprintln!("this file system refuses names that are not UTF-8");
        assert_eq!(got.paths, vec![plain]);
    }
    assert_eq!(got.folders, 0);
}

fn file_url(path: &Path) -> Url {
    Url::from_file_path(path).unwrap()
}

#[test]
fn urls_keep_file_urls_only() {
    let (_tmp, base) = base();
    let spaced = file(&base.join("fake notes with spaces.md"), "# Fake");
    let accented = file(&base.join("fäke-ñame-ü.txt"), "fake accented");
    let folder = base.join("fake folder");
    fs::create_dir_all(&folder).unwrap();
    let spaced_url = file_url(&spaced);
    assert!(spaced_url.as_str().contains("%20"), "{spaced_url}");
    let accented_url = file_url(&accented);
    assert!(accented_url.as_str().contains('%'), "{accented_url}");

    let urls = vec![
        Url::parse("https://fake.invalid/fake.txt").unwrap(),
        spaced_url,
        Url::parse("peroun://fake/open?path=fake.txt").unwrap(),
        file_url(&base.join("missing.txt")),
        file_url(&folder),
        accented_url,
    ];
    let got = paths_from_urls(&urls);
    assert_eq!(got.paths, vec![spaced, accented]);
    assert_eq!(got.folders, 1);
}

fn child_output(name: &str) -> Option<(String, String)> {
    if std::env::var_os(CHILD).is_some() {
        return None;
    }
    let out = Command::new(std::env::current_exe().unwrap())
        .args([name, "--exact", "--nocapture", "--test-threads=1"])
        .env(CHILD, "1")
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
    assert!(out.status.success(), "{stdout}{stderr}");
    assert!(stdout.contains("1 passed"), "{stdout}{stderr}");
    Some((stdout, stderr))
}

const START: &str = "--fake-mark-start--";
const END: &str = "--fake-mark-end--";

#[test]
fn outside_log_is_capped() {
    let secret = "fake-secret-name";
    if let Some((stdout, stderr)) = child_output("outside_log_is_capped") {
        let lines: Vec<&str> = stderr
            .lines()
            .skip_while(|l| !l.contains(START))
            .skip(1)
            .take_while(|l| !l.contains(END))
            .filter(|l| !l.trim().is_empty())
            .collect();
        assert_eq!(lines.len(), 1, "one log line for the refusal: {stderr}");
        assert!(lines[0].chars().any(|c| c.is_ascii_digit()), "{}", lines[0]);
        let all = format!("{stdout}{stderr}");
        assert!(!all.contains(secret), "a log line names the path");
        assert!(!all.contains("fake-0"), "a log line names a path");
        return;
    }
    assert_eq!(OUTSIDE_PENDING_MAX, 64);
    let (_tmp, base) = base();
    let dir = base.join(secret);
    let paths = numbered(&dir, OUTSIDE_PENDING_MAX + 1);
    let log = OutsideLog::default();
    assert_eq!(log.record(found(paths[..OUTSIDE_PENDING_MAX].to_vec())), 64);
    eprintln!("{START}");
    assert_eq!(log.record(found(vec![paths[64].clone()])), 0);
    eprintln!("{END}");
    let (taken, folders) = log.take();
    assert_eq!(taken, paths[..OUTSIDE_PENDING_MAX].to_vec());
    assert_eq!(folders, 0);
    assert!(!log.claim(&paths[64]));
}

#[test]
fn unclaimed_taken_paths_count_toward_the_cap() {
    let (_tmp, base) = base();
    let paths = numbered(&base.join("first"), OUTSIDE_PENDING_MAX);
    let later = file(&base.join("later.txt"), "fake later");
    let log = OutsideLog::default();
    assert_eq!(log.record(found(paths.clone())), 64);
    assert_eq!(log.take().0, paths);

    assert_eq!(log.record(found(vec![later.clone()])), 0);
    assert_eq!(log.take(), (vec![], 0));
    assert!(
        !log.claim(&paths[0]),
        "a later take drops what an earlier one gave"
    );

    assert_eq!(log.record(found(vec![later.clone()])), 1);
    assert_eq!(log.take().0, vec![later]);
}

#[test]
fn a_claimed_path_frees_its_place() {
    let (_tmp, base) = base();
    let paths = numbered(&base.join("first"), OUTSIDE_PENDING_MAX);
    let later = file(&base.join("later.txt"), "fake later");
    let log = OutsideLog::default();
    assert_eq!(log.record(found(paths.clone())), 64);
    assert_eq!(log.take().0, paths);
    assert!(log.claim(&paths[3]));
    assert_eq!(log.record(found(vec![later.clone()])), 1);
    let other = file(&base.join("other.txt"), "fake other");
    assert_eq!(log.record(found(vec![other])), 0);
}

#[test]
fn take_drains_the_log() {
    let (_tmp, base) = base();
    let a = file(&base.join("a.txt"), "fake a");
    let log = OutsideLog::default();
    assert_eq!(
        log.record(Found {
            paths: vec![a.clone()],
            folders: 2,
        }),
        1
    );
    assert_eq!(log.take(), (vec![a], 2));
    assert_eq!(log.take(), (vec![], 0));
}

fn recorded(log: &OutsideLog, paths: &[PathBuf]) {
    assert_eq!(log.record(found(paths.to_vec())), paths.len());
}

#[test]
fn unrecorded_paths_are_refused() {
    let (_tmp, base) = base();
    let a = file(&base.join("a.txt"), "fake a");
    let never = file(&base.join("never.txt"), "fake never");
    let state = ViewerState::default();
    let log = OutsideLog::default();
    recorded(&log, std::slice::from_ref(&a));
    log.take();

    let err = open_outside_with(&state, &log, &s(&never)).unwrap_err();
    assert_eq!(err, NOT_FROM_OUTSIDE);
    assert_eq!(NOT_FROM_OUTSIDE, "This file was not opened from outside");
    let err = open_outside_with(&state, &OutsideLog::default(), &s(&a)).unwrap_err();
    assert_eq!(err, NOT_FROM_OUTSIDE);
}

#[test]
fn a_path_is_claimed_once() {
    let (_tmp, base) = base();
    let a = file(&base.join("a.txt"), "fake a");
    let state = ViewerState::default();
    let log = OutsideLog::default();
    recorded(&log, std::slice::from_ref(&a));
    let (taken, _) = log.take();
    assert_eq!(taken, vec![a.clone()]);

    let opened = open_outside_with(&state, &log, &s(&a)).unwrap();
    assert_eq!(opened.name, "a.txt");
    let again = open_outside_with(&state, &log, &s(&a)).unwrap_err();
    assert_eq!(again, NOT_FROM_OUTSIDE);
}

#[test]
fn outside_files_are_their_own_root() {
    let (_tmp, base) = base();
    let dir = base.join("notes");
    let md = file(&dir.join("a.md"), "# Fake notes\n\n![fake](b.png)\n");
    let neighbour = file(&dir.join("b.png"), "not really a png");
    file(&dir.join("c.md"), "# Fake c");
    let state = ViewerState::default();
    let log = OutsideLog::default();
    recorded(&log, std::slice::from_ref(&md));
    log.take();

    let opened = open_outside_with(&state, &log, &s(&md)).unwrap();
    assert_eq!(opened.name, "a.md");
    for rel in ["b.png", "./c.md"] {
        match state.admit_relative(&opened.id, rel) {
            Ok(_) => panic!("{rel} beside a file from outside was granted"),
            Err(e) => assert_eq!(e, REFUSED, "{rel}"),
        }
    }
    let err = open_outside_with(&state, &log, &s(&neighbour)).unwrap_err();
    assert_eq!(err, NOT_FROM_OUTSIDE);
}

#[test]
fn a_folder_argument_gives_the_notice() {
    let (_tmp, base) = base();
    let folder = base.join("fake-project");
    fs::create_dir_all(&folder).unwrap();
    let got = paths_from_args(&[arg(&folder)], &base);
    assert!(got.paths.is_empty());
    assert_eq!(got.folders, 1);
    let log = OutsideLog::default();
    log.record(got);
    assert_eq!(log.take(), (vec![], 1));
    assert_eq!(
        FOLDER_FROM_OUTSIDE,
        "Peroun opens files from outside; add a folder from New session"
    );

    let turned = file(&base.join("turned"), "fake file for now");
    recorded(&log, std::slice::from_ref(&turned));
    log.take();
    fs::remove_file(&turned).unwrap();
    fs::create_dir_all(&turned).unwrap();
    let state = ViewerState::default();
    let err = open_outside_with(&state, &log, &s(&turned)).unwrap_err();
    assert_eq!(err, FOLDER_FROM_OUTSIDE);
}

#[test]
fn log_exists_before_setup() {
    use std::sync::{Arc, Mutex};
    use tauri::Manager;
    use tauri::test::{mock_builder, mock_context, noop_assets};

    let (_tmp, base) = base();
    let early = file(&base.join("fake early.md"), "# Fake early");
    type Taken = Option<(Vec<PathBuf>, usize)>;
    let first: Arc<Mutex<Taken>> = Arc::default();
    let seen = first.clone();
    let mut app = mock_builder()
        .manage(OutsideLog::default())
        .setup(move |app| {
            *seen.lock().unwrap() = Some(app.state::<OutsideLog>().take());
            Ok(())
        })
        .build(mock_context(noop_assets()))
        .unwrap();

    assert!(first.lock().unwrap().is_none(), "setup ran during build");
    let url = Url::from_file_path(&early).unwrap();
    let kept = app.state::<OutsideLog>().record(paths_from_urls(&[url]));
    assert_eq!(kept, 1);

    #[allow(deprecated)]
    app.run_iteration(|_, _| {});
    assert_eq!(*first.lock().unwrap(), Some((vec![early], 0)));
}

#[cfg(windows)]
#[test]
fn windows_args_with_drive_and_unc_paths() {
    use peroun_winproc::open_with::split_command_line;

    let (_tmp, base) = base();
    let target = file(
        &base.join("fake folder").join("fake notes.txt"),
        "fake windows",
    );
    let plain = s(&target);
    assert!(plain.as_bytes()[1] == b':', "a drive path: {plain}");

    let drive = paths_from_args(&[OsString::from(&plain)], &base);
    assert_eq!(drive.paths, vec![target.clone()]);

    let verbatim = paths_from_args(&[OsString::from(format!(r"\\?\{plain}"))], &base);
    assert_eq!(verbatim.paths, vec![target.clone()]);

    let unc = format!(r"\\localhost\{}${}", &plain[..1], &plain[2..]);
    let shared = paths_from_args(&[OsString::from(&unc)], &base);
    assert_eq!(shared.paths.len(), 1, "{unc}");
    let got = s(&shared.paths[0]);
    assert!(!got.starts_with(r"\\?\"), "{got}");
    assert_eq!(fs::read_to_string(&got).unwrap(), "fake windows");

    let exe = r"C:\Program Files\Fake Peroun\fake-peroun.exe";
    let line = format!("\"{exe}\" \"{plain}\"");
    let words = split_command_line(&line);
    assert_eq!(words, vec![OsString::from(exe), OsString::from(&plain)]);
    let from_line = paths_from_args(&words[1..], &base);
    assert_eq!(from_line.paths, vec![target]);
}
