use std::fs;
use std::path::{Path, PathBuf};

use peroun_lib::editor::FolderList;
use peroun_lib::editor::tree::files_list_with;

// Git for Windows does not take verbatim `\\?\` paths.
fn plain(path: PathBuf) -> PathBuf {
    let text = path.to_string_lossy().into_owned();
    text.strip_prefix(r"\\?\").map_or(path, PathBuf::from)
}

fn write(dir: &Path, rel: &str, content: &str) {
    let path = dir.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
}

fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

fn repo_of(list: &FolderList, name: &str) -> bool {
    let names: Vec<&str> = list.entries.iter().map(|e| e.name.as_str()).collect();
    list.entries
        .iter()
        .find(|e| e.name == name)
        .unwrap_or_else(|| panic!("{name} missing from {names:?}"))
        .repo
}

#[test]
fn folders_holding_git_are_marked_repo() {
    let tmp = tempfile::tempdir().unwrap();
    let base = plain(fs::canonicalize(tmp.path()).unwrap());
    let dir = base.join("demo-folder");
    fs::create_dir_all(&dir).unwrap();

    write(&dir, "inner/.git/HEAD", "ref: refs/heads/fake-branch\n");
    write(&dir, "inner/a.txt", "fake content\n");
    write(&dir, "sub/.git", "gitdir: ../.git/modules/sub\n");
    write(&dir, "sub/b.txt", "fake content\n");
    write(&dir, "plainfolder/c.txt", "fake content\n");
    write(
        &dir,
        "plainfolder/deeper/.git/HEAD",
        "ref: refs/heads/fake-branch\n",
    );
    write(&dir, "loose.txt", "fake content\n");

    let outside = base.join("outside-repo");
    write(&outside, ".git/HEAD", "ref: refs/heads/fake-branch\n");
    #[cfg(unix)]
    std::os::unix::fs::symlink(&outside, dir.join("linked")).unwrap();

    let known = vec![dir.clone()];
    let list = files_list_with(&text(&dir), "", &known).unwrap();
    assert!(repo_of(&list, "inner"), "a folder holding a .git folder");
    assert!(repo_of(&list, "sub"), "a folder holding a .git file");
    assert!(!repo_of(&list, "plainfolder"), "a plain folder");
    assert!(!repo_of(&list, "loose.txt"), "a file");
    #[cfg(unix)]
    assert!(
        !repo_of(&list, "linked"),
        "a link to a repository outside the listed folder"
    );

    let deeper = files_list_with(&text(&dir), "plainfolder", &known).unwrap();
    assert!(repo_of(&deeper, "deeper"));
    assert!(!repo_of(&deeper, "c.txt"));

    let inside = files_list_with(&text(&dir), "inner", &known).unwrap();
    assert!(!repo_of(&inside, "a.txt"));
}
