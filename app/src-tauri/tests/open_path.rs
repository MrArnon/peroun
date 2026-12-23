use std::fs;
use std::path::Path;

use peroun_lib::resolve_inside;

fn layout() -> (tempfile::TempDir, std::path::PathBuf) {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("root");
    fs::create_dir_all(root.join("sub")).unwrap();
    fs::write(root.join("sub").join("inside.txt"), "in").unwrap();
    fs::write(tmp.path().join("outside.txt"), "out").unwrap();
    (tmp, root)
}

#[test]
fn open_resolves_inside_paths() {
    let (_tmp, root) = layout();
    let expected = fs::canonicalize(root.join("sub").join("inside.txt")).unwrap();
    assert_eq!(
        resolve_inside(&root, "sub/inside.txt"),
        Some(expected.clone())
    );
    assert_eq!(
        resolve_inside(&root, "sub/../sub/inside.txt"),
        Some(expected.clone())
    );
    let absolute = root.join("sub").join("inside.txt");
    assert_eq!(
        resolve_inside(&root, absolute.to_str().unwrap()),
        Some(expected)
    );
    assert_eq!(resolve_inside(&root, "sub/missing.txt"), None);
}

#[test]
fn open_refuses_outside_folder() {
    let (tmp, root) = layout();
    assert_eq!(resolve_inside(&root, "../outside.txt"), None);
    let elsewhere = tmp.path().join("outside.txt");
    assert!(Path::new(&elsewhere).exists());
    assert_eq!(resolve_inside(&root, elsewhere.to_str().unwrap()), None);
}

#[cfg(unix)]
#[test]
fn open_resolves_symlinks_before_check() {
    let (tmp, root) = layout();
    std::os::unix::fs::symlink(tmp.path().join("outside.txt"), root.join("link.txt")).unwrap();
    std::os::unix::fs::symlink(tmp.path(), root.join("dirlink")).unwrap();
    assert_eq!(resolve_inside(&root, "link.txt"), None);
    assert_eq!(resolve_inside(&root, "dirlink/outside.txt"), None);
}
