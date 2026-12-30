use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use peroun_lib::ResolvedPaths;
use peroun_lib::open_with::{
    Chooser, OpenWithOutcome, PROGRAMS_REFUSED, WINDOWS_PROGRAM_EXTENSIONS, is_windows_program,
    open_with_pick_with,
};
use peroun_lib::viewer::access::ViewerState;
use serde_json::json;

struct FakeChooser {
    answer: Result<OpenWithOutcome, String>,
    asked: Mutex<Vec<PathBuf>>,
}

impl FakeChooser {
    fn answering(answer: OpenWithOutcome) -> Self {
        Self {
            answer: Ok(answer),
            asked: Mutex::new(Vec::new()),
        }
    }

    fn asked(&self) -> Vec<PathBuf> {
        self.asked.lock().unwrap().clone()
    }
}

impl Chooser for FakeChooser {
    fn pick_and_open(&self, file: &Path) -> Result<OpenWithOutcome, String> {
        self.asked.lock().unwrap().push(file.to_path_buf());
        self.answer.clone()
    }
}

fn base() -> (tempfile::TempDir, PathBuf) {
    let tmp = tempfile::tempdir().unwrap();
    let real = fs::canonicalize(tmp.path()).unwrap();
    (tmp, real)
}

fn s(p: &Path) -> String {
    p.to_str().unwrap().to_string()
}

fn grant(state: &ViewerState, root: &Path, name: &str, bytes: &[u8]) -> (String, PathBuf) {
    let path = root.join(name);
    fs::create_dir_all(root).unwrap();
    fs::write(&path, bytes).unwrap();
    let known = [root.to_path_buf()];
    match state.admit(&s(&path), &ResolvedPaths::new(8), &known) {
        Ok((id, granted)) => (id, granted.path),
        Err(e) => panic!("{name}: not granted: {e:?}"),
    }
}

fn refusal_of(state: &ViewerState, id: &str) -> String {
    match state.granted_in(id) {
        Ok(_) => panic!("{id}: still granted"),
        Err(e) => e,
    }
}

fn refused(chooser: &FakeChooser, state: &ViewerState, id: &str, what: &str) -> String {
    match open_with_pick_with(chooser, state, id) {
        Ok(outcome) => panic!("{what}: answered {outcome:?}"),
        Err(e) => e,
    }
}

#[test]
fn open_with_goes_by_viewer_id() {
    let (_tmp, base) = base();
    let root = base.join("root");
    let state = ViewerState::default();
    let (id, granted) = grant(&state, &root, "fake notes.txt", b"fake text");

    let chooser = FakeChooser::answering(OpenWithOutcome::Opened);
    assert_eq!(
        open_with_pick_with(&chooser, &state, &id),
        Ok(OpenWithOutcome::Opened)
    );
    let asked = chooser.asked();
    assert_eq!(asked, vec![granted.clone()]);
    assert!(asked[0].is_absolute(), "{:?}", asked[0]);
    #[cfg(unix)]
    assert_eq!(
        asked[0],
        fs::canonicalize(root.join("fake notes.txt")).unwrap()
    );

    let unknown = "0123456789abcdef0123456789abcdef";
    let chooser = FakeChooser::answering(OpenWithOutcome::Opened);
    let e = refused(&chooser, &state, unknown, "unknown id");
    assert_eq!(e, refusal_of(&state, unknown));
    assert!(chooser.asked().is_empty());

    state.close(&id);
    let e = refused(&chooser, &state, &id, "closed id");
    assert_eq!(e, refusal_of(&state, &id));
    assert!(chooser.asked().is_empty());
}

#[test]
fn open_with_refuses_programs_and_aliases() {
    let (_tmp, base) = base();
    let root = base.join("root");
    let state = ViewerState::default();
    let chooser = FakeChooser::answering(OpenWithOutcome::Opened);

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;

        let executable = |name: &str, bytes: &[u8]| {
            let (id, path) = grant(&state, &root, name, bytes);
            fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
            id
        };
        let program = executable("fake-tool", b"\x7fELF fake program bytes");
        assert_eq!(
            refused(&chooser, &state, &program, "program"),
            PROGRAMS_REFUSED
        );
        let script = executable("fake-run.sh", b"#!/bin/sh\necho fake\n");
        assert_eq!(
            refused(&chooser, &state, &script, "script"),
            PROGRAMS_REFUSED
        );

        let (alias, path) = grant(&state, &root, "fake-alias.txt", b"plain for now");
        let mut bookmark = b"book\0\0\0\0mark".to_vec();
        bookmark.extend_from_slice(&[0; 64]);
        fs::write(&path, bookmark).unwrap();
        let facts = peroun_lib::entry_facts(&path, &fs::metadata(&path).unwrap());
        #[cfg(target_os = "macos")]
        assert!(facts.alias, "a bookmark file is an alias on macOS");
        if facts.alias {
            assert_eq!(refused(&chooser, &state, &alias, "alias"), PROGRAMS_REFUSED);
        }
        assert!(chooser.asked().is_empty(), "{:?}", chooser.asked());

        let (plain, path) = grant(&state, &root, "fake-setup.exe", b"not run here");
        assert_eq!(
            open_with_pick_with(&chooser, &state, &plain),
            Ok(OpenWithOutcome::Opened),
            "no extension list off Windows"
        );
        assert_eq!(chooser.asked(), vec![path]);
    }

    #[cfg(windows)]
    {
        for name in [
            "fake-tool.exe",
            "fake-run.bat",
            "fake-link.lnk",
            "fake-other.EXE",
        ] {
            let (id, _path) = grant(&state, &root, name, b"fake bytes, never run");
            assert_eq!(refused(&chooser, &state, &id, name), PROGRAMS_REFUSED);
        }
        assert!(chooser.asked().is_empty(), "{:?}", chooser.asked());
    }
}

fn cased(ext: &str) -> Vec<String> {
    let mut mixed = ext.to_string();
    if let Some(first) = mixed.get(..1) {
        mixed = format!("{}{}", first.to_uppercase(), &ext[1..]);
    }
    vec![ext.to_lowercase(), ext.to_uppercase(), mixed]
}

fn program(name: &str, pathext: Option<&OsStr>) -> bool {
    is_windows_program(&Path::new("fake-dir").join(name), pathext)
}

#[test]
fn windows_program_extensions() {
    assert_eq!(
        WINDOWS_PROGRAM_EXTENSIONS,
        &[
            "lnk",
            "url",
            "appref-ms",
            "msi",
            "msc",
            "scr",
            "cpl",
            "hta",
            "ps1",
            "vbs",
            "wsf"
        ]
    );

    let pathext = OsStr::new(".COM;.EXE;.BAT;.CMD;.FakePx;.fakeq");
    for ext in ["com", "exe", "bat", "cmd", "fakepx", "fakeq"] {
        for e in cased(ext) {
            let name = format!("fake-tool.{e}");
            assert!(program(&name, Some(pathext)), "{name} with PATHEXT");
        }
    }

    let other = OsStr::new(".FAKEPX");
    for ext in WINDOWS_PROGRAM_EXTENSIONS {
        for e in cased(ext) {
            let name = format!("fake-item.{e}");
            assert!(program(&name, Some(other)), "{name} with PATHEXT");
            assert!(program(&name, None), "{name} without PATHEXT");
        }
    }

    let defaults = [
        "com", "exe", "bat", "cmd", "vbs", "vbe", "js", "jse", "wsf", "wsh", "msc",
    ];
    for ext in defaults {
        for e in cased(ext) {
            let name = format!("fake-tool.{e}");
            assert!(program(&name, None), "{name} by the default list");
            assert!(
                program(&name, Some(OsStr::new(""))),
                "{name} with an empty PATHEXT"
            );
        }
    }
    assert!(!program("fake-tool.fakepx", None));
    assert!(!program("fake-tool.fakepx", Some(OsStr::new(""))));

    for name in [
        "fake-paper.pdf",
        "fake-data.json",
        "FAKE.PDF",
        "Makefile",
        "fake-readme",
    ] {
        assert!(!program(name, None), "{name} without PATHEXT");
        assert!(
            !program(name, Some(OsStr::new(""))),
            "{name} with an empty PATHEXT"
        );
        assert!(!program(name, Some(pathext)), "{name} with PATHEXT");
    }
}

#[test]
fn open_with_refuses_folders() {
    let (_tmp, base) = base();
    let root = base.join("root");
    let state = ViewerState::default();
    let chooser = FakeChooser::answering(OpenWithOutcome::Opened);

    let (id, path) = grant(&state, &root, "fake-box", b"a file for now");
    fs::remove_file(&path).unwrap();
    fs::create_dir_all(path.join("inner")).unwrap();
    let expected = match state.granted_in(&id) {
        Ok(_) => PROGRAMS_REFUSED.to_string(),
        Err(e) => e,
    };
    assert_eq!(refused(&chooser, &state, &id, "swapped folder"), expected);

    let folder = root.join("fake-folder");
    fs::create_dir_all(&folder).unwrap();
    if let Ok((picked, _granted)) = state.admit_picked(&folder) {
        assert_eq!(
            refused(&chooser, &state, &picked, "picked folder"),
            PROGRAMS_REFUSED
        );
    }
    assert!(chooser.asked().is_empty(), "{:?}", chooser.asked());
}

#[test]
fn mac_open_args_are_separate_and_absolute() {
    use std::ffi::OsString;

    let (_tmp, base) = base();
    let app = base.join("Fake Viewer.app");
    fs::create_dir_all(&app).unwrap();
    let mut names = vec!["fake notes with spaces.txt", "-n fake.txt", "--fake-flag"];
    // Windows names cannot hold a double quote.
    if cfg!(unix) {
        names.push("fake 'single' and \"double\" quotes.txt");
    }
    for name in names {
        let file = base.join(name);
        fs::write(&file, b"fake").unwrap();
        let args = peroun_lib::open_with::mac_open_args(&app, &file);
        assert_eq!(
            args,
            vec![
                OsString::from("-a"),
                app.as_os_str().to_owned(),
                file.as_os_str().to_owned(),
            ],
            "{name}"
        );
        assert!(Path::new(&args[2]).is_absolute(), "{name}");
        assert!(!args[2].to_string_lossy().starts_with('-'), "{name}");
    }
}

#[test]
fn cancelled_pick_opens_nothing() {
    let (_tmp, base) = base();
    let root = base.join("root");
    let state = ViewerState::default();
    let (id, granted) = grant(&state, &root, "fake-report.md", b"# fake");

    let chooser = FakeChooser::answering(OpenWithOutcome::Cancelled);
    assert_eq!(
        open_with_pick_with(&chooser, &state, &id),
        Ok(OpenWithOutcome::Cancelled)
    );
    assert_eq!(chooser.asked(), vec![granted]);

    for (outcome, word) in [
        (OpenWithOutcome::Opened, "opened"),
        (OpenWithOutcome::Cancelled, "cancelled"),
        (OpenWithOutcome::Unsupported, "unsupported"),
    ] {
        assert_eq!(
            serde_json::to_value(outcome).unwrap(),
            json!({ "outcome": word })
        );
    }
}

#[cfg(target_os = "linux")]
#[test]
fn linux_answers_unsupported() {
    let (_tmp, base) = base();
    let root = base.join("root");
    let state = ViewerState::default();
    let (id, _granted) = grant(&state, &root, "fake-notes.txt", b"fake");

    let chooser = FakeChooser::answering(OpenWithOutcome::Unsupported);
    let answer = open_with_pick_with(&chooser, &state, &id);
    assert_eq!(answer, Ok(OpenWithOutcome::Unsupported));
    assert_eq!(
        serde_json::to_value(answer.unwrap()).unwrap(),
        json!({ "outcome": "unsupported" })
    );
}
