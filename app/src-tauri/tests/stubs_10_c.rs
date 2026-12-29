use std::fs;

use peroun_edit::files::{FileError, SystemTrash, Trash};

#[test]
fn system_trash_stub_answers_no_trash() {
    let tmp = tempfile::tempdir().unwrap();
    let file = tmp.path().join("fake-kept.txt");
    let folder = tmp.path().join("fake-folder");
    fs::write(&file, "fake kept\n").unwrap();
    fs::create_dir_all(&folder).unwrap();
    for path in [&file, &folder] {
        assert!(
            matches!(SystemTrash.delete(path), Err(FileError::NoTrash)),
            "{}",
            path.display()
        );
    }
    assert_eq!(fs::read_to_string(&file).unwrap(), "fake kept\n");
    assert!(folder.is_dir());
}
