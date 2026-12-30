use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use peroun_lib::{PathFs, ResolvedPaths, resolve_inside_with, resolve_path};

const DOTS: &str = "2026-01-01T0700..2026-01-02T0700.record.md";

struct Layout {
    tmp: tempfile::TempDir,
    home: PathBuf,
    session: PathBuf,
    known_a: PathBuf,
    known_b: PathBuf,
    elsewhere: PathBuf,
}

impl Layout {
    fn known(&self) -> Vec<PathBuf> {
        vec![
            self.known_a.clone(),
            self.known_b.clone(),
            self.home.join("work"),
            self.tmp.path().join("fake-user"),
            self.tmp.path().join("sessions"),
        ]
    }
}

fn write(path: &Path) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, "fake").unwrap();
}

fn layout() -> Layout {
    let tmp = tempfile::tempdir().unwrap();
    let base = tmp.path().to_path_buf();
    let home = base.join("home");
    let session = base.join("sessions").join("project");
    let known_a = base.join("known-a");
    let known_b = base.join("known-b");
    let elsewhere = base.join("elsewhere");
    for path in [
        home.join("work").join("today.md"),
        home.join("work").join("reports").join(DOTS),
        home.join("private.md"),
        base.join("fake-user").join("work").join("today.md"),
        session.join("src").join("main.rs"),
        base.join("sessions").join("summary.md"),
        known_a.join("notes").join("a b.md"),
        known_a.join("notes.v2.final.md"),
        known_b.join("reports").join(DOTS),
        elsewhere.join("report.md"),
    ] {
        write(&path);
    }
    Layout {
        tmp,
        home,
        session,
        known_a,
        known_b,
        elsewhere,
    }
}

fn s(p: &Path) -> String {
    p.to_str().unwrap().to_string()
}

fn ask(
    l: &Layout,
    links: &ResolvedPaths,
    known: &[PathBuf],
    home: Option<&Path>,
    path: &str,
) -> Result<Option<String>, String> {
    let cwd = s(&l.session);
    resolve_path(links, [cwd.as_str()], known, home, &cwd, path)
}

fn resolves_to(got: Result<Option<String>, String>, file: &Path, links: &ResolvedPaths) {
    let shown = match got {
        Ok(Some(shown)) => shown,
        other => panic!("expected {} to resolve, got {other:?}", file.display()),
    };
    assert_eq!(
        fs::canonicalize(&shown).unwrap(),
        fs::canonicalize(file).unwrap()
    );
    assert!(links.check(&shown).is_ok(), "not remembered: {shown}");
}

#[test]
fn tilde_paths_expand_in_the_core() {
    let l = layout();
    let known = l.known();
    let links = ResolvedPaths::new(32);
    let home = Some(l.home.as_path());

    resolves_to(
        ask(&l, &links, &known, home, "~/work/today.md"),
        &l.home.join("work").join("today.md"),
        &links,
    );
    resolves_to(
        ask(&l, &links, &known, home, &format!("~/work/reports/{DOTS}")),
        &l.home.join("work").join("reports").join(DOTS),
        &links,
    );
    if cfg!(windows) {
        resolves_to(
            ask(&l, &links, &known, home, r"~\work\today.md"),
            &l.home.join("work").join("today.md"),
            &links,
        );
    }

    assert_eq!(
        ask(&l, &links, &known, home, "~fake-user/work/today.md"),
        Ok(None)
    );
    assert_eq!(ask(&l, &links, &known, home, "~/private.md"), Ok(None));
    assert_eq!(ask(&l, &links, &known, None, "~/work/today.md"), Ok(None));
    assert_eq!(
        ask(&l, &links, &known, home, "~/../elsewhere/report.md"),
        Ok(None)
    );
}

#[test]
fn absolute_paths_in_any_known_folder_resolve() {
    let l = layout();
    let known = l.known();
    let links = ResolvedPaths::new(32);
    let home = Some(l.home.as_path());

    let record = l.known_b.join("reports").join(DOTS);
    resolves_to(ask(&l, &links, &known, home, &s(&record)), &record, &links);

    let spaced = l.known_a.join("notes").join("a b.md");
    resolves_to(ask(&l, &links, &known, home, &s(&spaced)), &spaced, &links);

    let dotted = l.known_a.join("notes.v2.final.md");
    resolves_to(ask(&l, &links, &known, home, &s(&dotted)), &dotted, &links);

    let winding = l
        .known_b
        .join("reports")
        .join(".")
        .join("..")
        .join("reports")
        .join(DOTS);
    resolves_to(ask(&l, &links, &known, home, &s(&winding)), &record, &links);

    let canonical = fs::canonicalize(&l.known_b)
        .unwrap()
        .join("reports")
        .join(DOTS);
    resolves_to(
        ask(&l, &links, &known, home, &s(&canonical)),
        &record,
        &links,
    );

    let parent = l.tmp.path().join("sessions").join("summary.md");
    resolves_to(ask(&l, &links, &known, home, &s(&parent)), &parent, &links);

    resolves_to(
        ask(&l, &links, &known, home, "src/main.rs"),
        &l.session.join("src").join("main.rs"),
        &links,
    );

    let missing = l.known_b.join("reports").join("missing.md");
    assert_eq!(ask(&l, &links, &known, home, &s(&missing)), Ok(None));
}

#[test]
fn outside_paths_stay_text() {
    let l = layout();
    let known = l.known();
    let links = ResolvedPaths::new(32);
    let home = Some(l.home.as_path());
    let outside = l.elsewhere.join("report.md");

    assert_eq!(ask(&l, &links, &known, home, &s(&outside)), Ok(None));
    let climbing = l.known_a.join("..").join("elsewhere").join("report.md");
    assert_eq!(ask(&l, &links, &known, home, &s(&climbing)), Ok(None));
    assert_eq!(
        ask(&l, &links, &known, home, "../../elsewhere/report.md"),
        Ok(None)
    );
    assert!(links.check(&s(&outside)).is_err());

    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(&outside, l.known_a.join("escape.md")).unwrap();
        std::os::unix::fs::symlink(&l.elsewhere, l.known_a.join("out")).unwrap();
        let escape = l.known_a.join("escape.md");
        assert_eq!(ask(&l, &links, &known, home, &s(&escape)), Ok(None));
        let through = l.known_a.join("out").join("report.md");
        assert_eq!(ask(&l, &links, &known, home, &s(&through)), Ok(None));
        assert!(links.check(&s(&escape)).is_err());
    }
}

#[derive(Default)]
struct Recording {
    calls: Mutex<Vec<PathBuf>>,
}

impl PathFs for Recording {
    fn canonicalize(&self, p: &Path) -> io::Result<PathBuf> {
        self.calls.lock().unwrap().push(p.to_path_buf());
        Ok(p.to_path_buf())
    }
}

impl Recording {
    fn others(&self, roots: &[PathBuf]) -> Vec<PathBuf> {
        let calls = self.calls.lock().unwrap();
        calls
            .iter()
            .filter(|c| !roots.contains(c))
            .cloned()
            .collect()
    }
}

#[cfg(unix)]
const ROOT: &str = "/fake-known/work";
#[cfg(windows)]
const ROOT: &str = r"C:\fake-known\work";

#[test]
fn remote_paths_touch_no_file_system() {
    let roots = [PathBuf::from(ROOT)];

    let mut remote = vec![
        "/net/fake-host/share/report.md",
        "//fake-host/share/report.md",
        "file://fake-host/share/report.md",
    ];
    if cfg!(windows) {
        remote.extend([
            r"\\fake-host\share\report.md",
            r"\\?\UNC\fake-host\share\report.md",
            r"\\.\pipe\fake-pipe",
        ]);
    }
    for candidate in remote {
        let rec = Recording::default();
        assert_eq!(
            resolve_inside_with(&rec, &roots, candidate),
            None,
            "{candidate}"
        );
        assert_eq!(rec.others(&roots), Vec::<PathBuf>::new(), "{candidate}");
    }

    let inside = Path::new(ROOT).join("reports").join("a.md");
    let rec = Recording::default();
    assert_eq!(
        resolve_inside_with(&rec, &roots, inside.to_str().unwrap()),
        Some(inside.clone())
    );
    assert!(!rec.others(&roots).is_empty(), "the seam was never called");

    #[cfg(windows)]
    {
        let share = [PathBuf::from(r"\\fake-host\share\work")];
        let on_share = PathBuf::from(r"\\fake-host\share\work\a.md");
        let rec = Recording::default();
        assert_eq!(
            resolve_inside_with(&rec, &share, on_share.to_str().unwrap()),
            Some(on_share)
        );
        assert!(!rec.others(&share).is_empty());

        let rec = Recording::default();
        assert_eq!(
            resolve_inside_with(&rec, &share, r"\\other-host\share\work\a.md"),
            None
        );
        assert_eq!(rec.others(&share), Vec::<PathBuf>::new());
    }
}

#[cfg(windows)]
#[test]
fn windows_file_urls_with_drives_and_shares() {
    let l = layout();
    let known = l.known();
    let links = ResolvedPaths::new(32);
    let home = Some(l.home.as_path());
    let record = l.known_b.join("reports").join(DOTS);

    let drive = s(&record);
    assert_eq!(drive.as_bytes()[1], b':', "{drive}");
    resolves_to(ask(&l, &links, &known, home, &drive), &record, &links);
    resolves_to(
        ask(&l, &links, &known, home, &drive.replace('\\', "/")),
        &record,
        &links,
    );

    let letter = &drive[..1];
    let unc = |p: &Path| format!(r"\\localhost\{letter}$\{}", &s(p)[3..]);
    let through_share = unc(&record);
    assert_eq!(ask(&l, &links, &known, home, &through_share), Ok(None));

    // Windows keeps a share in a canonical path (`\\?\UNC\localhost\C$\…`), so the record is
    // compared as the share names it.
    let on_share = [PathBuf::from(unc(&l.known_b))];
    resolves_to(
        ask(&l, &links, &on_share, home, &through_share),
        Path::new(&through_share),
        &links,
    );
}
