use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use peroun_secrets::install_helper;

fn source(dir: &Path, bytes: &[u8]) -> PathBuf {
    let path = dir.join("bundled-helper");
    fs::write(&path, bytes).unwrap();
    path
}

fn expected(data: &Path) -> PathBuf {
    data.join("bin")
        .join(format!("peroun-mcp-env{}", std::env::consts::EXE_SUFFIX))
}

fn leftovers(data: &Path) -> Vec<String> {
    fs::read_dir(data.join("bin"))
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|n| n.starts_with('.'))
        .collect()
}

#[test]
fn installs_a_copy_in_a_stable_folder() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("data").join("peroun");
    let src = source(dir.path(), b"helper v1");
    let path = install_helper(&src, &data).unwrap();
    assert_eq!(path, expected(&data));
    assert_eq!(fs::read(&path).unwrap(), b"helper v1");
    assert!(leftovers(&data).is_empty());
}

#[cfg(unix)]
#[test]
fn folder_and_copy_are_user_only() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("data");
    fs::create_dir(&data).unwrap();
    fs::create_dir(data.join("bin")).unwrap();
    fs::set_permissions(data.join("bin"), fs::Permissions::from_mode(0o777)).unwrap();
    let path = install_helper(&source(dir.path(), b"helper"), &data).unwrap();
    let mode = |p: &Path| fs::metadata(p).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode(&data.join("bin")), 0o700);
    assert_eq!(mode(&path), 0o700);
    fs::set_permissions(&path, fs::Permissions::from_mode(0o777)).unwrap();
    install_helper(&source(dir.path(), b"helper"), &data).unwrap();
    assert_eq!(mode(&path), 0o700);
}

#[test]
fn installing_again_is_idempotent() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("data");
    let src = source(dir.path(), b"helper v1");
    let first = install_helper(&src, &data).unwrap();
    #[cfg(unix)]
    let inode = {
        use std::os::unix::fs::MetadataExt;
        fs::metadata(&first).unwrap().ino()
    };
    let second = install_helper(&src, &data).unwrap();
    assert_eq!(first, second);
    assert_eq!(fs::read(&second).unwrap(), b"helper v1");
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        assert_eq!(fs::metadata(&second).unwrap().ino(), inode);
    }
    assert!(leftovers(&data).is_empty());
}

#[test]
fn a_changed_helper_replaces_the_copy() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("data");
    install_helper(&source(dir.path(), b"helper v1"), &data).unwrap();
    let path = install_helper(&source(dir.path(), b"helper v2, longer"), &data).unwrap();
    assert_eq!(fs::read(&path).unwrap(), b"helper v2, longer");
    let path = install_helper(&source(dir.path(), b"helper v3, longer"), &data).unwrap();
    assert_eq!(fs::read(&path).unwrap(), b"helper v3, longer");
    assert!(leftovers(&data).is_empty());
}

#[test]
fn relative_data_folders_are_refused() {
    let dir = tempfile::tempdir().unwrap();
    let src = source(dir.path(), b"helper");
    let err = install_helper(&src, Path::new("data")).unwrap_err();
    assert_eq!(err.kind(), ErrorKind::InvalidInput);
    assert!(!Path::new("data").exists());
}

#[test]
fn a_missing_source_is_an_error() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("data");
    assert!(install_helper(&dir.path().join("none"), &data).is_err());
    assert!(!expected(&data).exists());
}

#[cfg(unix)]
#[test]
fn linked_folders_are_refused() {
    use std::os::unix::fs::symlink;
    let dir = tempfile::tempdir().unwrap();
    let src = source(dir.path(), b"helper");
    let real = dir.path().join("real");
    fs::create_dir(&real).unwrap();
    let link = dir.path().join("link");
    symlink(&real, &link).unwrap();
    assert_eq!(
        install_helper(&src, &link).unwrap_err().kind(),
        ErrorKind::InvalidInput
    );
    assert!(!real.join("bin").exists());

    let data = dir.path().join("data");
    fs::create_dir(&data).unwrap();
    symlink(&real, data.join("bin")).unwrap();
    assert_eq!(
        install_helper(&src, &data).unwrap_err().kind(),
        ErrorKind::InvalidInput
    );
    assert!(fs::read_dir(&real).unwrap().next().is_none());
}

#[cfg(unix)]
#[test]
fn a_linked_copy_is_replaced_not_followed() {
    use std::os::unix::fs::symlink;
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("data");
    fs::create_dir_all(data.join("bin")).unwrap();
    let elsewhere = dir.path().join("elsewhere");
    fs::write(&elsewhere, b"helper").unwrap();
    symlink(&elsewhere, expected(&data)).unwrap();
    let path = install_helper(&source(dir.path(), b"helper"), &data).unwrap();
    assert!(
        !fs::symlink_metadata(&path)
            .unwrap()
            .file_type()
            .is_symlink()
    );
    assert_eq!(fs::read(&path).unwrap(), b"helper");
    assert_eq!(fs::read(&elsewhere).unwrap(), b"helper");
}
