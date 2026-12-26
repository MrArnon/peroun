use std::fs;
use std::path::{Path, PathBuf};

use peroun_lib::editor::FolderList;
use peroun_lib::editor::tree::{
    CANNOT_LIST, MAX_FOLDER_ENTRIES, files_list_with, list_folder_with,
};

const REFUSED: &str = "Not a folder Peroun knows";

// Git for Windows does not take verbatim `\\?\` paths.
fn plain(path: PathBuf) -> PathBuf {
    let text = path.to_string_lossy().into_owned();
    text.strip_prefix(r"\\?\").map_or(path, PathBuf::from)
}

fn folder() -> (tempfile::TempDir, PathBuf) {
    let tmp = tempfile::tempdir().unwrap();
    let dir = plain(fs::canonicalize(tmp.path()).unwrap()).join("demo-folder");
    fs::create_dir_all(&dir).unwrap();
    (tmp, dir)
}

fn write(dir: &Path, rel: &str) {
    let path = dir.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, "fake content\n").unwrap();
}

fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

fn names(list: &FolderList) -> Vec<&str> {
    list.entries.iter().map(|e| e.name.as_str()).collect()
}

fn kind_of(list: &FolderList, name: &str) -> (String, bool) {
    let entry = list
        .entries
        .iter()
        .find(|e| e.name == name)
        .unwrap_or_else(|| panic!("{name} missing from {:?}", names(list)));
    let kind = serde_json::to_value(&entry.kind).unwrap();
    (kind.as_str().unwrap().to_string(), entry.inside)
}

fn refused(dir: &Path, rel: &str) {
    assert_eq!(
        list_folder_with(dir, rel).map(|_| ()),
        Err(CANNOT_LIST.to_string()),
        "rel {rel:?}"
    );
}

#[test]
fn lists_one_level_sorted() {
    let (_tmp, dir) = folder();
    write(&dir, "b.txt");
    write(&dir, "A.txt");
    write(&dir, "c/inner.txt");
    fs::create_dir_all(dir.join("D")).unwrap();

    let list = list_folder_with(&dir, "").unwrap();
    assert_eq!(names(&list), ["c", "D", "A.txt", "b.txt"]);
    assert_eq!(kind_of(&list, "c"), ("folder".to_string(), true));
    assert_eq!(kind_of(&list, "D"), ("folder".to_string(), true));
    assert_eq!(kind_of(&list, "A.txt"), ("file".to_string(), true));
    assert_eq!(kind_of(&list, "b.txt"), ("file".to_string(), true));
    assert_eq!((list.total, list.unreadable), (4, 0));
    assert_eq!(list.root, text(&dir));

    let inner = list_folder_with(&dir, "c").unwrap();
    assert_eq!(names(&inner), ["inner.txt"]);
    assert_eq!(inner.root, text(&dir));
}

#[test]
fn git_folder_is_hidden() {
    let (_tmp, dir) = folder();
    write(&dir, ".git/HEAD");
    write(&dir, ".gitignore");
    write(&dir, "a.txt");
    write(&dir, "sub/x.txt");
    fs::write(
        dir.join("sub").join(".git"),
        "gitdir: ../.git/modules/sub\n",
    )
    .unwrap();
    write(&dir, "nested/.git/HEAD");

    let top = list_folder_with(&dir, "").unwrap();
    assert_eq!(names(&top), ["nested", "sub", ".gitignore", "a.txt"]);
    let sub = list_folder_with(&dir, "sub").unwrap();
    assert_eq!(names(&sub), ["x.txt"]);
    let nested = list_folder_with(&dir, "nested").unwrap();
    assert!(names(&nested).is_empty(), "{:?}", names(&nested));
}

#[test]
fn rel_must_stay_inside() {
    let (_tmp, dir) = folder();
    write(&dir, "a/b/c.txt");
    #[cfg(unix)]
    for odd in ["a\\b", "C:x"] {
        fs::create_dir_all(dir.join(odd)).unwrap();
    }
    assert!(list_folder_with(&dir, "a").is_ok());
    assert!(list_folder_with(&dir, "a/b").is_ok());

    for rel in [
        "..", "a/../..", "a/..", "/etc", "C:x", "c:/x", "a\\b", "a//b", "a/", ".", "a/./b", "a\0b",
    ] {
        refused(&dir, rel);
    }
}

#[cfg(unix)]
#[test]
fn links_are_marked_not_followed() {
    use std::os::unix::fs::symlink;
    let (_tmp, dir) = folder();
    write(&dir, "f.txt");
    symlink("f.txt", dir.join("in")).unwrap();
    symlink("/tmp", dir.join("out")).unwrap();

    let list = list_folder_with(&dir, "").unwrap();
    assert_eq!(kind_of(&list, "in"), ("link".to_string(), true));
    assert_eq!(kind_of(&list, "out"), ("link".to_string(), false));
    assert_eq!(kind_of(&list, "f.txt"), ("file".to_string(), true));
    refused(&dir, "out");
}

#[test]
fn folders_are_bounded() {
    let (_tmp, dir) = folder();
    for i in 0..10_050 {
        fs::write(dir.join(format!("f{i:05}.txt")), "").unwrap();
    }

    let list = list_folder_with(&dir, "").unwrap();
    assert_eq!(list.entries.len(), MAX_FOLDER_ENTRIES);
    assert_eq!(list.total, 10_050);
    assert_eq!(list.root, text(&dir));
    let sorted = list.entries.windows(2).all(|pair| {
        let (a, b) = (pair[0].name.to_lowercase(), pair[1].name.to_lowercase());
        a <= b
    });
    assert!(sorted, "the kept entries are not sorted");
}

#[cfg(target_os = "linux")]
#[test]
fn odd_names_are_counted() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;
    let (_tmp, dir) = folder();
    write(&dir, "ok.txt");
    fs::write(dir.join(OsStr::from_bytes(b"bad-\xff.txt")), "").unwrap();

    let list = list_folder_with(&dir, "").unwrap();
    assert_eq!(names(&list), ["ok.txt"]);
    assert_eq!(list.unreadable, 1);
}

#[test]
fn files_list_needs_a_known_folder() {
    let (_tmp, dir) = folder();
    let other = dir.parent().unwrap().join("other-folder");
    write(&other, "a.txt");
    write(&dir, "b.txt");
    let known = vec![dir.clone()];

    assert_eq!(
        files_list_with(&text(&other), "", &known).map(|_| ()),
        Err(REFUSED.to_string())
    );
    let list = files_list_with(&text(&dir), "", &known).unwrap();
    assert_eq!(names(&list), ["b.txt"]);
    assert_eq!(list.root, text(&dir));
}
