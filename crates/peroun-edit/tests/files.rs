use std::fs;
use std::path::{Path, PathBuf};

use peroun_edit::files::{
    Counted, FileError, MAX_COUNTED, MAX_NAME_BYTES, NameError, SystemTrash, Trash, check_name,
    count_items, create_folder, rename_no_replace,
};

const TRASH_SWITCH: &str = "PEROUN_SYSTEM_TRASH_TESTS";

fn base() -> (tempfile::TempDir, PathBuf) {
    let tmp = tempfile::tempdir().unwrap();
    let real = fs::canonicalize(tmp.path()).unwrap();
    (tmp, real)
}

fn file(path: &Path, text: &str) -> PathBuf {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
    path.to_path_buf()
}

fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap()
}

fn names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

fn done(r: Result<(), FileError>, what: &str) {
    if r.is_err() {
        panic!("{what}: refused");
    }
}

fn name_ok(name: &str, windows: bool) {
    assert!(
        check_name(name, windows).is_ok(),
        "{name:?} (windows rules {windows}) refused"
    );
}

fn trash_switch_on(test: &str) -> bool {
    if std::env::var(TRASH_SWITCH).as_deref() == Ok("1") {
        return true;
    }
    eprintln!(
        "{test} skipped: {TRASH_SWITCH} is not 1; the system Trash is used only in the Linux \
         gate's container and on the hosted runners, never on a desk"
    );
    false
}

fn fill(folder: &Path, n: u32) {
    fs::create_dir_all(folder).unwrap();
    for i in 0..n {
        fs::write(folder.join(format!("f{i}.txt")), "").unwrap();
    }
}

#[test]
fn names_follow_every_rule() {
    assert_eq!(MAX_NAME_BYTES, 255);
    assert!(matches!(check_name("", false), Err(NameError::Empty)));
    for dots in [".", ".."] {
        assert!(
            matches!(check_name(dots, false), Err(NameError::Dots)),
            "{dots}"
        );
    }
    for name in ["a/b", "a\\b", "/", "beta.ts/"] {
        assert!(
            matches!(check_name(name, false), Err(NameError::Separator)),
            "{name:?}"
        );
    }
    for name in [
        "a\0b", "a\u{1}b", "a\nb", "a\tb", "a\rb", "a\u{7f}b", "a\u{85}b",
    ] {
        assert!(
            matches!(check_name(name, false), Err(NameError::Control)),
            "{name:?}"
        );
    }
    for name in [".git", ".GIT", ".Git", ".gIt"] {
        assert!(
            matches!(check_name(name, false), Err(NameError::Git)),
            "{name}"
        );
    }

    let longest = "a".repeat(255);
    name_ok(&longest, false);
    assert!(matches!(
        check_name(&"a".repeat(256), false),
        Err(NameError::TooLong)
    ));
    let wide = format!("{}a", "é".repeat(127));
    assert_eq!(wide.len(), 255);
    name_ok(&wide, false);
    let wider = "é".repeat(128);
    assert_eq!(wider.len(), 256);
    assert!(matches!(check_name(&wider, false), Err(NameError::TooLong)));

    for name in [
        "beta.ts",
        ".gitignore",
        ".github",
        "git",
        "café.ts",
        "a b",
        "con.txt",
        "a:b",
        "name.",
        "name ",
        "what?",
    ] {
        name_ok(name, false);
    }
}

#[test]
fn windows_names_follow_their_rules() {
    for name in [
        "CON", "con", "Con.txt", "con.txt", "PRN", "prn.log", "AUX", "aux.md", "NUL", "nul.md",
        "COM1", "com9.log", "Com5", "LPT1", "lpt9", "LPT3.txt",
    ] {
        assert!(
            matches!(check_name(name, true), Err(NameError::Reserved)),
            "{name}"
        );
    }
    for c in ['<', '>', ':', '"', '|', '?', '*'] {
        let name = format!("a{c}b.txt");
        assert!(
            matches!(check_name(&name, true), Err(NameError::BadChar)),
            "{name}"
        );
    }
    for name in ["name.", "name ", "a.txt.", "a.txt ", "a. "] {
        assert!(
            matches!(check_name(name, true), Err(NameError::TrailingDot)),
            "{name:?}"
        );
    }
    assert!(matches!(check_name("", true), Err(NameError::Empty)));
    assert!(matches!(check_name("..", true), Err(NameError::Dots)));
    assert!(matches!(
        check_name("a\\b", true),
        Err(NameError::Separator)
    ));
    assert!(matches!(
        check_name("a\u{1}b", true),
        Err(NameError::Control)
    ));
    assert!(matches!(check_name(".GIT", true), Err(NameError::Git)));
    assert!(matches!(
        check_name(&"a".repeat(256), true),
        Err(NameError::TooLong)
    ));
    for name in [
        "CONSOLE",
        "con-file.txt",
        "com10",
        "lpt",
        "beta.ts",
        ".gitignore",
        "a.b.c",
    ] {
        name_ok(name, true);
    }
}

#[test]
fn rename_never_replaces_a_file() {
    let (_tmp, dir) = base();
    let a = file(&dir.join("a.txt"), "fake a\n");
    let b = file(&dir.join("b.txt"), "fake b\n");
    assert!(matches!(rename_no_replace(&a, &b), Err(FileError::Exists)));
    assert_eq!(read(&a), "fake a\n");
    assert_eq!(read(&b), "fake b\n");

    let folder = dir.join("folder");
    fs::create_dir(&folder).unwrap();
    assert!(matches!(
        rename_no_replace(&folder, &b),
        Err(FileError::Exists)
    ));
    assert!(folder.is_dir());
    assert_eq!(read(&b), "fake b\n");
    assert_eq!(names(&dir), ["a.txt", "b.txt", "folder"]);
}

#[test]
fn rename_never_replaces_a_folder() {
    let (_tmp, dir) = base();
    let a = dir.join("a");
    file(&a.join("inside.txt"), "fake inside\n");
    let empty = dir.join("empty");
    fs::create_dir(&empty).unwrap();
    assert!(matches!(
        rename_no_replace(&a, &empty),
        Err(FileError::Exists)
    ));
    assert_eq!(read(&a.join("inside.txt")), "fake inside\n");
    assert!(names(&empty).is_empty());

    let f = file(&dir.join("f.txt"), "fake f\n");
    assert!(matches!(rename_no_replace(&f, &a), Err(FileError::Exists)));
    assert_eq!(read(&f), "fake f\n");
    assert_eq!(names(&a), ["inside.txt"]);
}

#[test]
fn rename_moves_into_another_folder() {
    let (_tmp, dir) = base();
    let a = file(&dir.join("a.txt"), "fake a\n");
    let sub = dir.join("sub");
    fs::create_dir(&sub).unwrap();
    done(rename_no_replace(&a, &sub.join("a.txt")), "file");
    assert!(!a.exists());
    assert_eq!(read(&sub.join("a.txt")), "fake a\n");

    let d = dir.join("d");
    file(&d.join("x.txt"), "fake x\n");
    done(rename_no_replace(&d, &sub.join("d")), "folder");
    assert!(!d.exists());
    assert_eq!(read(&sub.join("d").join("x.txt")), "fake x\n");

    assert!(matches!(
        rename_no_replace(&dir.join("missing.txt"), &dir.join("other.txt")),
        Err(FileError::NotFound)
    ));
    assert!(!dir.join("other.txt").exists());
}

#[cfg(unix)]
mod without_the_flag {
    use std::cell::Cell;
    use std::fs;
    use std::os::unix::fs::{MetadataExt, symlink};
    use std::path::Path;

    use peroun_edit::files::{FileError, rename_no_replace_with};

    use super::{base, done, file, names, read};

    const EINVAL: i32 = 22;
    #[cfg(target_os = "macos")]
    const ENOTSUP: i32 = 45;
    #[cfg(not(target_os = "macos"))]
    const ENOTSUP: i32 = 95;

    fn refused_flags() -> Vec<i32> {
        if cfg!(target_os = "macos") {
            vec![EINVAL, ENOTSUP]
        } else {
            vec![EINVAL]
        }
    }

    fn with_errno(from: &Path, to: &Path, errno: i32, calls: &Cell<u32>) -> Result<(), FileError> {
        let call = |_: &Path, _: &Path| {
            calls.set(calls.get() + 1);
            errno
        };
        rename_no_replace_with(from, to, &call)
    }

    #[test]
    fn rename_falls_back_without_the_flag() {
        for errno in refused_flags() {
            let (_tmp, dir) = base();
            let calls = Cell::new(0);
            let a = file(&dir.join("a.txt"), "fake a\n");
            let b = dir.join("b.txt");
            done(with_errno(&a, &b, errno, &calls), "fallback");
            assert!(calls.get() >= 1, "the flag call was never tried");
            assert!(!a.exists(), "errno {errno}: the old name is left");
            assert_eq!(read(&b), "fake a\n");
            assert_eq!(fs::metadata(&b).unwrap().nlink(), 1);
            assert_eq!(names(&dir), ["b.txt"]);

            let c = file(&dir.join("c.txt"), "fake c\n");
            assert!(matches!(
                with_errno(&c, &b, errno, &calls),
                Err(FileError::Exists)
            ));
            assert_eq!(read(&c), "fake c\n");
            assert_eq!(read(&b), "fake a\n");
            assert_eq!(fs::metadata(&c).unwrap().nlink(), 1);
            assert_eq!(names(&dir), ["b.txt", "c.txt"]);
        }
    }

    #[test]
    fn folders_are_unsupported_without_the_flag() {
        for errno in refused_flags() {
            let (_tmp, dir) = base();
            let calls = Cell::new(0);
            let d = dir.join("d");
            file(&d.join("x.txt"), "fake x\n");
            let e = dir.join("e");
            assert!(matches!(
                with_errno(&d, &e, errno, &calls),
                Err(FileError::Unsupported)
            ));
            assert!(!e.exists());
            assert_eq!(read(&d.join("x.txt")), "fake x\n");
        }
    }

    #[test]
    fn links_never_fall_back_to_a_hard_link() {
        for errno in refused_flags() {
            let (_tmp, dir) = base();
            let calls = Cell::new(0);
            let target = file(&dir.join("target.txt"), "fake target\n");
            let link = dir.join("link.txt");
            symlink(&target, &link).unwrap();
            let moved = dir.join("moved.txt");
            assert!(matches!(
                with_errno(&link, &moved, errno, &calls),
                Err(FileError::Unsupported)
            ));
            assert!(fs::symlink_metadata(&moved).is_err());
            assert!(
                fs::symlink_metadata(&link)
                    .unwrap()
                    .file_type()
                    .is_symlink()
            );
            assert_eq!(fs::read_link(&link).unwrap(), target);
            assert_eq!(fs::metadata(&target).unwrap().nlink(), 1);
            assert_eq!(read(&target), "fake target\n");

            let folder = dir.join("folder");
            fs::create_dir(&folder).unwrap();
            let folder_link = dir.join("folder-link");
            symlink(&folder, &folder_link).unwrap();
            assert!(matches!(
                with_errno(&folder_link, &dir.join("other-link"), errno, &calls),
                Err(FileError::Unsupported)
            ));
            assert!(
                fs::symlink_metadata(&folder_link)
                    .unwrap()
                    .file_type()
                    .is_symlink()
            );
            assert!(fs::symlink_metadata(dir.join("other-link")).is_err());
        }
    }
}

#[test]
fn cross_device_moves_are_refused() {
    if std::env::var("PEROUN_LINUX_GATE").as_deref() != Ok("1") {
        eprintln!(
            "cross_device_moves_are_refused skipped: PEROUN_LINUX_GATE is not 1; only the Linux \
             gate's container has a volume on another disk than /tmp"
        );
        return;
    }
    let on_volume = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let in_tmp = tempfile::tempdir_in("/tmp").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        assert_ne!(
            fs::metadata(on_volume.path()).unwrap().dev(),
            fs::metadata(in_tmp.path()).unwrap().dev(),
            "the target folder and /tmp are on one disk"
        );
    }
    let a = file(&on_volume.path().join("a.txt"), "fake a\n");
    let to = in_tmp.path().join("a.txt");
    assert!(matches!(
        rename_no_replace(&a, &to),
        Err(FileError::CrossDevice)
    ));
    assert_eq!(read(&a), "fake a\n");
    assert!(!to.exists());

    let d = on_volume.path().join("d");
    file(&d.join("x.txt"), "fake x\n");
    let to = in_tmp.path().join("d");
    assert!(matches!(
        rename_no_replace(&d, &to),
        Err(FileError::CrossDevice)
    ));
    assert_eq!(read(&d.join("x.txt")), "fake x\n");
    assert!(!to.exists());
}

#[test]
fn create_folder_never_replaces() {
    let (_tmp, dir) = base();
    let new = dir.join("new");
    done(create_folder(&new), "new folder");
    assert!(new.is_dir());
    file(&new.join("kept.txt"), "fake kept\n");
    assert!(matches!(create_folder(&new), Err(FileError::Exists)));
    assert_eq!(names(&new), ["kept.txt"]);

    let f = file(&dir.join("f.txt"), "fake f\n");
    assert!(matches!(create_folder(&f), Err(FileError::Exists)));
    assert_eq!(read(&f), "fake f\n");

    let deep = dir.join("missing").join("child");
    assert!(create_folder(&deep).is_err());
    assert!(!dir.join("missing").exists());

    #[cfg(unix)]
    {
        let dangling = dir.join("dangling");
        std::os::unix::fs::symlink(dir.join("nowhere"), &dangling).unwrap();
        assert!(matches!(create_folder(&dangling), Err(FileError::Exists)));
        assert!(
            fs::symlink_metadata(&dangling)
                .unwrap()
                .file_type()
                .is_symlink()
        );
        assert!(!dir.join("nowhere").exists());
    }
}

fn assert_counted(got: Counted, items: u32, capped: bool, what: &str) {
    assert_eq!(got.items, items, "{what}: items");
    assert_eq!(got.capped, capped, "{what}: capped");
    assert!(!got.nested_git, "{what}: no nested repository");
}

#[test]
fn count_items_stops_at_the_cap() {
    assert_eq!(MAX_COUNTED, 10_000);
    let (_tmp, dir) = base();
    for (n, items, capped) in [
        (9_999, 9_999, false),
        (10_000, 10_000, false),
        (10_001, 10_000, true),
    ] {
        let folder = dir.join(format!("n{n}"));
        fill(&folder, n);
        assert_counted(
            count_items(&folder, MAX_COUNTED),
            items,
            capped,
            &format!("{n} files"),
        );
    }

    let small = dir.join("small");
    fill(&small, 5);
    assert_counted(count_items(&small, 3), 3, true, "a cap of 3");
    assert_counted(count_items(&small, 5), 5, false, "a cap of 5");

    let empty = dir.join("empty");
    fs::create_dir(&empty).unwrap();
    assert_counted(count_items(&empty, MAX_COUNTED), 0, false, "empty");
}

#[test]
fn count_items_finds_a_nested_git() {
    let (_tmp, dir) = base();
    let vendor = dir.join("vendor");
    file(&vendor.join("lib").join(".git").join("HEAD"), "ref: fake\n");
    file(&vendor.join("lib").join("a.txt"), "fake a\n");
    let got = count_items(&vendor, MAX_COUNTED);
    assert!(got.nested_git, "vendor/lib/.git");
    assert!(!got.capped);

    let gitlink = dir.join("gitlink");
    file(&gitlink.join("sub").join(".git"), "gitdir: ../fake\n");
    assert!(
        count_items(&gitlink, MAX_COUNTED).nested_git,
        "a .git file in sub"
    );

    let plain = dir.join("plain");
    file(&plain.join("a").join("b.txt"), "fake b\n");
    file(&plain.join(".gitignore"), "fake\n");
    file(&plain.join(".github").join("c.yml"), "fake\n");
    let got = count_items(&plain, MAX_COUNTED);
    assert!(!got.nested_git, "plain");
    assert!(got.items > 0 && !got.capped);

    #[cfg(unix)]
    {
        let linked = dir.join("linked");
        fs::create_dir(&linked).unwrap();
        std::os::unix::fs::symlink(&vendor, linked.join("ext")).unwrap();
        let got = count_items(&linked, MAX_COUNTED);
        assert!(!got.nested_git, "a link to a repository is not followed");
        assert_eq!(got.items, 1, "the link counts as one item");
    }
}

// The items the system Trash holds whose name or original folder mentions `needle`.
#[cfg(any(windows, all(unix, not(target_os = "macos"))))]
fn trash_holds(needle: &str) -> bool {
    trash::os_limited::list()
        .unwrap()
        .iter()
        .any(|item| format!("{:?} {:?}", item.name, item.original_parent).contains(needle))
}

#[cfg(target_os = "macos")]
fn trash_holds(needle: &str) -> bool {
    let Some(home) = std::env::var_os("HOME") else {
        return true;
    };
    match fs::read_dir(Path::new(&home).join(".Trash")) {
        Ok(entries) => entries
            .filter_map(Result::ok)
            .any(|e| e.file_name().to_string_lossy().contains(needle)),
        Err(e) => {
            eprintln!("the Trash folder is not readable here ({e}); only the removal is checked");
            true
        }
    }
}

fn unique(stem: &str) -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    format!("peroun-fake-{stem}-{}-{nanos}", std::process::id())
}

#[test]
fn system_trash_holds_the_file() {
    if !trash_switch_on("system_trash_holds_the_file") {
        return;
    }
    let (_tmp, dir) = base();
    let name = format!("{}.txt", unique("file"));
    let path = file(&dir.join(&name), "fake trashed\n");
    done(SystemTrash.delete(&path), "file");
    assert!(
        fs::symlink_metadata(&path).is_err(),
        "the file is still there"
    );
    assert!(trash_holds(&name), "the Trash does not hold {name}");

    let folder_name = unique("folder");
    let folder = dir.join(&folder_name);
    file(&folder.join("inside.txt"), "fake inside\n");
    done(SystemTrash.delete(&folder), "folder");
    assert!(!folder.exists());
    assert!(
        trash_holds(&folder_name),
        "the Trash does not hold {folder_name}"
    );
}

#[test]
fn system_trash_takes_a_link_not_its_target() {
    if !trash_switch_on("system_trash_takes_a_link_not_its_target") {
        return;
    }
    #[cfg(unix)]
    {
        let (_tmp, dir) = base();
        let target = file(
            &dir.join(format!("{}.txt", unique("target"))),
            "fake target\n",
        );
        let name = unique("link");
        let link = dir.join(&name);
        std::os::unix::fs::symlink(&target, &link).unwrap();
        match SystemTrash.delete(&link) {
            Ok(()) => {
                assert!(
                    fs::symlink_metadata(&link).is_err(),
                    "the link is still there"
                );
                assert!(trash_holds(&name), "the Trash does not hold {name}");
            }
            Err(FileError::LinkResolved) => {
                assert!(
                    fs::symlink_metadata(&link)
                        .unwrap()
                        .file_type()
                        .is_symlink()
                );
            }
            Err(_) => panic!("the link was refused with another error"),
        }
        assert_eq!(read(&target), "fake target\n");
    }
    #[cfg(not(unix))]
    eprintln!("system_trash_takes_a_link_not_its_target: links need privileges on this system");
}
