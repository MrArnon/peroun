use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use peroun_lsp::table::{Row, find_program, root_for, row_for};
use serde_json::{Value, json};

fn no_settings() -> Value {
    json!({})
}

fn leak(items: &[&str]) -> &'static [&'static str] {
    let owned: Vec<&'static str> = items
        .iter()
        .map(|s| &*Box::leak(s.to_string().into_boxed_str()))
        .collect();
    Box::leak(owned.into_boxed_slice())
}

fn row(
    group: &str,
    files: &[(&str, &str)],
    programs: &[&str],
    markers: &[&str],
    topmost: bool,
) -> Row {
    let files: Vec<(&'static str, &'static str)> = files
        .iter()
        .map(|(ext, id)| {
            (
                &*Box::leak(ext.to_string().into_boxed_str()),
                &*Box::leak(id.to_string().into_boxed_str()),
            )
        })
        .collect();
    Row {
        group: Box::leak(group.to_string().into_boxed_str()),
        name: Box::leak(format!("Fake {group}").into_boxed_str()),
        files: Box::leak(files.into_boxed_slice()),
        programs: leak(programs),
        args: leak(&["--stdio"]),
        root_markers: leak(markers),
        topmost_root: topmost,
        hint: "fake-install fake-server",
        settings: no_settings,
        init_options: no_settings,
    }
}

struct TempDir(PathBuf);

impl TempDir {
    fn new() -> TempDir {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let name = format!(
            "peroun-lsp-table-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::SeqCst)
        );
        let path = std::env::temp_dir().join(name);
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        TempDir(path.canonicalize().unwrap())
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn touch(path: &Path) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, b"fake").unwrap();
}

#[cfg(unix)]
fn executable(path: &Path, on: bool) {
    use std::os::unix::fs::PermissionsExt;
    touch(path);
    let mode = if on { 0o755 } else { 0o644 };
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
}

#[cfg(windows)]
fn executable(path: &Path, _on: bool) {
    touch(path);
}

#[test]
fn rows_find_their_files() {
    let rows = vec![
        row("fake-rust", &[("rs", "rust")], &["fake-ra"], &[], false),
        row(
            "python",
            &[("py", "python"), ("pyi", "python")],
            &["fake-py"],
            &[],
            false,
        ),
        row(
            "fake-late",
            &[("py", "fake-late-python")],
            &["fake-late"],
            &[],
            false,
        ),
    ];
    for path in ["src/alpha.PY", "beta.py", "gamma.Py", "/fake/abs/delta.pyi"] {
        let found = row_for(&rows, Path::new(path)).map(|(row, id)| (row.group, id));
        assert_eq!(found, Some(("python", "python")), "{path}");
    }
    let found = row_for(&rows, Path::new("lib.rs")).map(|(row, id)| (row.group, id));
    assert_eq!(found, Some(("fake-rust", "rust")));
    for path in ["notes.txt", "Makefile", "archive.py.bak", "py"] {
        assert!(row_for(&rows, Path::new(path)).is_none(), "{path}");
    }
    assert!(row_for(&[], Path::new("beta.py")).is_none());
}

fn path_of(dirs: &[&Path]) -> OsString {
    std::env::join_paths(dirs).unwrap()
}

/// Windows compares names without case, and a found name may carry `PATHEXT`'s spelling.
fn norm(path: Option<PathBuf>) -> Option<String> {
    let text = path?.to_string_lossy().into_owned();
    Some(if cfg!(windows) {
        text.to_lowercase()
    } else {
        text
    })
}

#[test]
fn programs_are_found_on_the_path_in_order() {
    let tmp = TempDir::new();
    let (one, two, empty) = (tmp.0.join("one"), tmp.0.join("two"), tmp.0.join("empty"));
    std::fs::create_dir_all(&empty).unwrap();
    let ext = if cfg!(windows) { ".exe" } else { "" };
    executable(&one.join(format!("fake-second-ls{ext}")), true);
    executable(&two.join(format!("fake-first-ls{ext}")), true);
    let fake = row(
        "fake",
        &[("fake", "fake")],
        &["fake-first-ls", "fake-second-ls"],
        &[],
        false,
    );

    let first = norm(Some(two.join(format!("fake-first-ls{ext}"))));
    let found = find_program(&fake, &path_of(&[&one, &two]), None);
    assert_eq!(norm(found), first);
    let found = find_program(&fake, &path_of(&[&empty, &one]), None);
    assert_eq!(
        norm(found),
        norm(Some(one.join(format!("fake-second-ls{ext}"))))
    );
    assert_eq!(find_program(&fake, &path_of(&[&empty]), None), None);
    assert_eq!(find_program(&fake, &OsString::new(), None), None);

    let absent = tmp.0.join("absent");
    let found = find_program(&fake, &path_of(&[&absent, &two]), None);
    assert_eq!(norm(found), first);
}

#[cfg(unix)]
#[test]
fn programs_are_found_only_as_executable_files_in_absolute_folders() {
    let tmp = TempDir::new();
    let (one, two, rel) = (tmp.0.join("one"), tmp.0.join("two"), tmp.0.join("rel"));
    executable(&one.join("fake-first-ls"), false);
    std::fs::create_dir_all(one.join("fake-second-ls")).unwrap();
    executable(&rel.join("fake-first-ls"), true);
    executable(&two.join("fake-first-ls"), true);
    let fake = row(
        "fake",
        &[("fake", "fake")],
        &["fake-first-ls", "fake-second-ls"],
        &[],
        false,
    );

    let cwd = std::env::current_dir().unwrap().canonicalize().unwrap();
    let mut relative = PathBuf::new();
    for _ in cwd.components().skip(1) {
        relative.push("..");
    }
    relative.push(rel.strip_prefix("/").unwrap());
    assert!(relative.is_relative() && relative.join("fake-first-ls").is_file());

    let found = find_program(&fake, &path_of(&[&relative, &one, &two]), None);
    assert_eq!(found, Some(two.join("fake-first-ls")));
}

#[cfg(windows)]
#[test]
fn programs_are_found_through_pathext() {
    let tmp = TempDir::new();
    let dir = tmp.0.join("shims");
    touch(&dir.join("fake-shim-ls.cmd"));
    let fake = row("fake", &[("fake", "fake")], &["fake-shim-ls"], &[], false);
    let expected = dir
        .join("fake-shim-ls.cmd")
        .to_string_lossy()
        .to_lowercase();
    for pathext in [Some(OsString::from(".COM;.EXE;.BAT;.CMD")), None] {
        let found = find_program(&fake, &path_of(&[&dir]), pathext.as_deref())
            .map(|p| p.to_string_lossy().to_lowercase());
        assert_eq!(found.as_deref(), Some(expected.as_str()), "{pathext:?}");
    }
    let found = find_program(&fake, &path_of(&[&dir]), Some(std::ffi::OsStr::new(".EXE")));
    assert_eq!(found, None);
    let named = row(
        "fake",
        &[("fake", "fake")],
        &["fake-shim-ls.cmd"],
        &[],
        false,
    );
    let found = find_program(
        &named,
        &path_of(&[&dir]),
        Some(std::ffi::OsStr::new(".EXE")),
    )
    .map(|p| p.to_string_lossy().to_lowercase());
    assert_eq!(found.as_deref(), Some(expected.as_str()));
}

#[test]
fn root_is_the_nearest_marker_inside_the_folder() {
    let tmp = TempDir::new();
    let outer = tmp.0.join("outer");
    let folder = outer.join("folder");
    touch(&outer.join("fake.toml"));
    touch(&folder.join("fake.toml"));
    touch(&folder.join("crate/fake.toml"));
    let file = folder.join("crate/src/deep/main.fake");
    touch(&file);
    let near = row(
        "fake",
        &[("fake", "fake")],
        &[],
        &["fake.toml", "other.marker"],
        false,
    );
    let top = row("fake", &[("fake", "fake")], &[], &["fake.toml"], true);
    assert_eq!(root_for(&near, &file, &folder), folder.join("crate"));
    assert_eq!(root_for(&top, &file, &folder), folder);

    let own = folder.join("crate/src/deep/fake.toml");
    touch(&own);
    assert_eq!(
        root_for(&near, &file, &folder),
        folder.join("crate/src/deep")
    );
    std::fs::remove_file(&own).unwrap();

    let bare = outer.join("bare");
    let lone = bare.join("x/y/lone.fake");
    touch(&lone);
    assert_eq!(root_for(&near, &lone, &bare), bare);
    assert_eq!(root_for(&top, &lone, &bare), bare);

    let dotnet = row(
        "fake-dotnet",
        &[("cs", "csharp")],
        &[],
        &["*.csproj"],
        false,
    );
    let project = folder.join("apps/Fake.App");
    touch(&project.join("Fake.App.csproj"));
    let source = project.join("src/Program.cs");
    touch(&source);
    assert_eq!(root_for(&dotnet, &source, &folder), project);
    touch(&project.join("src/notes.csproj.txt"));
    assert_eq!(root_for(&dotnet, &source, &folder), project);
}
