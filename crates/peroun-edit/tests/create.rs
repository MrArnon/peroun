use std::fs;
use std::path::Path;

use peroun_edit::save::create;
use peroun_edit::text::{EditError, hash_hex};

const BYTES: &[u8] = b"{\n  \"model\": \"fake-model\"\n}\n";

fn names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

#[test]
fn create_never_replaces() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = fs::canonicalize(tmp.path()).unwrap();

    let new = dir.join("settings.json");
    let stamp = create(&new, BYTES, true).unwrap_or_else(|e| panic!("create failed: {e:?}"));
    assert_eq!(stamp.hash, hash_hex(BYTES));
    assert_eq!(fs::read(&new).unwrap(), BYTES);
    assert_eq!(create(&new, b"{}\n", true), Err(EditError::Exists));
    assert_eq!(fs::read(&new).unwrap(), BYTES);

    let plain = dir.join("agent.md");
    fs::write(&plain, "fake agent\n").unwrap();
    assert_eq!(create(&plain, b"replaced\n", false), Err(EditError::Exists));
    assert_eq!(fs::read_to_string(&plain).unwrap(), "fake agent\n");

    #[cfg(unix)]
    {
        use std::os::unix::fs::symlink;
        let target = dir.join("target.md");
        fs::write(&target, "fake target\n").unwrap();
        let link = dir.join("link.md");
        symlink(&target, &link).unwrap();
        assert!(create(&link, b"through\n", false).is_err());
        assert_eq!(fs::read_to_string(&target).unwrap(), "fake target\n");

        let dangling = dir.join("dangling.md");
        let missing = dir.join("missing-target.md");
        symlink(&missing, &dangling).unwrap();
        assert!(create(&dangling, b"through\n", false).is_err());
        assert!(!missing.exists(), "created through a dangling link");
    }

    let before = names(&dir);
    assert!(create(&dir.join("no-such-folder").join("a.md"), BYTES, false).is_err());
    let folder = dir.join("a-folder");
    fs::create_dir(&folder).unwrap();
    assert!(create(&folder, BYTES, false).is_err());
    let mut after = before.clone();
    after.push("a-folder".to_string());
    after.sort();
    assert_eq!(names(&dir), after, "a failed create left a file");
}
