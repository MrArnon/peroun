use std::fs;
use std::path::{Path, PathBuf};

use peroun_edit::save::{Saved, save};
use peroun_edit::text::{EditError, Stamp, TEXT_LIMIT, hash_hex, load};

const OLD: &[u8] = b"fake-sample old\nline two\n";
const NEW: &[u8] = b"fake-sample new\nline two\nline three\n";

fn setup(name: &str, bytes: &[u8]) -> (tempfile::TempDir, PathBuf) {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join(name);
    fs::write(&path, bytes).unwrap();
    (tmp, path)
}

fn base_of(path: &Path) -> String {
    load(path, TEXT_LIMIT).expect("loads").stamp.hash
}

fn leftovers(dir: &Path) -> Vec<String> {
    fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|n| n.starts_with(".peroun-") || n.ends_with(".tmp"))
        .collect()
}

fn written(result: Result<Saved, EditError>) -> Stamp {
    match result {
        Ok(Saved::Written(stamp)) => stamp,
        other => panic!("not written: {other:?}"),
    }
}

#[cfg(unix)]
fn mode(path: &Path) -> u32 {
    use std::os::unix::fs::PermissionsExt;
    fs::metadata(path).unwrap().permissions().mode() & 0o777
}

#[cfg(unix)]
fn set_mode(path: &Path, mode: u32) {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
}

// Root ignores permission bits, so tests that need a refusal check one first.
#[cfg(unix)]
fn folder_refuses_writes(dir: &Path) -> bool {
    let probe = dir.join("fake-probe");
    match fs::write(&probe, b"x") {
        Ok(()) => {
            let _ = fs::remove_file(&probe);
            false
        }
        Err(_) => true,
    }
}

#[test]
fn saves_replace_the_file_atomically() {
    let (tmp, path) = setup("a.txt", OLD);
    #[cfg(unix)]
    let before = {
        use std::os::unix::fs::MetadataExt;
        fs::metadata(&path).unwrap().ino()
    };
    let stamp = written(save(&path, NEW, &base_of(&path), TEXT_LIMIT));
    assert_eq!(stamp.hash, hash_hex(NEW));
    assert_eq!(stamp.bytes, NEW.len() as u64);
    assert_eq!(fs::read(&path).unwrap(), NEW);
    assert_eq!(leftovers(tmp.path()), Vec::<String>::new());
    assert_eq!(load(&path, TEXT_LIMIT).unwrap().stamp, stamp);
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        assert_ne!(
            fs::metadata(&path).unwrap().ino(),
            before,
            "not renamed over"
        );
    }
}

#[test]
fn a_changed_file_is_a_conflict() {
    let (tmp, path) = setup("a.txt", OLD);
    let base = base_of(&path);
    let theirs = b"fake-sample written by someone else\n";
    fs::write(&path, theirs).unwrap();
    match save(&path, NEW, &base, TEXT_LIMIT) {
        Ok(Saved::Conflict { disk: Some(disk) }) => {
            assert_eq!(disk.hash, hash_hex(theirs));
            assert_eq!(disk.bytes, theirs.len() as u64);
        }
        other => panic!("not a conflict with a base: {other:?}"),
    }
    assert_eq!(fs::read(&path).unwrap(), theirs);
    assert_eq!(leftovers(tmp.path()), Vec::<String>::new());
}

#[test]
fn a_gone_file_is_a_conflict_without_a_base() {
    let (tmp, path) = setup("a.txt", OLD);
    let base = base_of(&path);
    fs::remove_file(&path).unwrap();
    assert_eq!(
        save(&path, NEW, &base, TEXT_LIMIT),
        Ok(Saved::Conflict { disk: None })
    );
    assert!(!path.exists(), "a gone file was created");
    assert_eq!(leftovers(tmp.path()), Vec::<String>::new());
}

#[test]
fn keep_mine_saves_with_the_disk_hash() {
    let (_tmp, path) = setup("a.txt", OLD);
    let base = base_of(&path);
    fs::write(&path, b"fake-sample theirs\n").unwrap();
    let disk = match save(&path, NEW, &base, TEXT_LIMIT) {
        Ok(Saved::Conflict { disk: Some(disk) }) => disk,
        other => panic!("not a conflict with a base: {other:?}"),
    };
    let stamp = written(save(&path, NEW, &disk.hash, TEXT_LIMIT));
    assert_eq!(stamp.hash, hash_hex(NEW));
    assert_eq!(fs::read(&path).unwrap(), NEW);
}

#[cfg(unix)]
#[test]
fn permissions_are_kept() {
    let (_tmp, path) = setup("run.sh", OLD);
    set_mode(&path, 0o750);
    written(save(&path, NEW, &base_of(&path), TEXT_LIMIT));
    assert_eq!(mode(&path), 0o750);
    assert_eq!(fs::read(&path).unwrap(), NEW);
}

#[cfg(unix)]
#[test]
fn symlinks_keep_pointing_at_the_file() {
    let (tmp, target) = setup("real.txt", OLD);
    let link = tmp.path().join("link.txt");
    std::os::unix::fs::symlink(&target, &link).unwrap();
    let canonical = fs::canonicalize(&link).unwrap();
    written(save(&canonical, NEW, &base_of(&canonical), TEXT_LIMIT));
    assert!(
        fs::symlink_metadata(&link)
            .unwrap()
            .file_type()
            .is_symlink()
    );
    assert_eq!(fs::read(&link).unwrap(), NEW);
    assert_eq!(fs::read(&target).unwrap(), NEW);
}

#[cfg(unix)]
#[test]
fn hard_linked_files_are_refused() {
    let (tmp, path) = setup("a.txt", OLD);
    let other = tmp.path().join("b.txt");
    fs::hard_link(&path, &other).unwrap();
    assert_eq!(
        save(&path, NEW, &base_of(&path), TEXT_LIMIT),
        Err(EditError::Linked)
    );
    assert_eq!(fs::read(&path).unwrap(), OLD);
    assert_eq!(fs::read(&other).unwrap(), OLD);
    assert_eq!(leftovers(tmp.path()), Vec::<String>::new());
}

#[test]
fn long_names_save() {
    let name = format!("{}.txt", "n".repeat(246));
    assert_eq!(name.len(), 250);
    let (tmp, path) = setup(&name, OLD);
    written(save(&path, NEW, &base_of(&path), TEXT_LIMIT));
    assert_eq!(fs::read(&path).unwrap(), NEW);
    assert_eq!(leftovers(tmp.path()), Vec::<String>::new());
}

#[test]
fn a_file_grown_past_the_limit_is_a_conflict() {
    let limit = 64;
    let (tmp, path) = setup("a.txt", OLD);
    let base = load(&path, limit).unwrap().stamp.hash;
    let grown = vec![b'g'; 65];
    fs::write(&path, &grown).unwrap();
    assert_eq!(
        save(&path, NEW, &base, limit),
        Ok(Saved::Conflict { disk: None })
    );
    assert_eq!(fs::read(&path).unwrap(), grown);
    assert_eq!(leftovers(tmp.path()), Vec::<String>::new());
}

#[cfg(unix)]
#[test]
fn a_failed_write_leaves_the_old_file() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("locked");
    fs::create_dir(&dir).unwrap();
    let path = dir.join("a.txt");
    fs::write(&path, OLD).unwrap();
    let base = base_of(&path);
    set_mode(&dir, 0o555);
    if !folder_refuses_writes(&dir) {
        set_mode(&dir, 0o755);
        eprintln!("skipped: permissions are not enforced for this user");
        return;
    }
    let got = save(&path, NEW, &base, TEXT_LIMIT);
    let names = leftovers(&dir);
    set_mode(&dir, 0o755);
    assert!(got.is_err(), "saved into a read-only folder: {got:?}");
    assert_eq!(fs::read(&path).unwrap(), OLD);
    assert_eq!(names, Vec::<String>::new());
}

#[test]
fn read_only_files_are_refused() {
    let (tmp, path) = setup("a.txt", OLD);
    let base = base_of(&path);
    let mut readonly = fs::metadata(&path).unwrap().permissions();
    readonly.set_readonly(true);
    fs::set_permissions(&path, readonly).unwrap();
    let got = save(&path, NEW, &base, TEXT_LIMIT);
    let mut writable = fs::metadata(&path).unwrap().permissions();
    #[allow(clippy::permissions_set_readonly_false)]
    writable.set_readonly(false);
    fs::set_permissions(&path, writable).unwrap();
    assert_eq!(got, Err(EditError::ReadOnly));
    assert_eq!(fs::read(&path).unwrap(), OLD);
    assert_eq!(leftovers(tmp.path()), Vec::<String>::new());

    #[cfg(unix)]
    {
        let dir = tmp.path().join("locked");
        fs::create_dir(&dir).unwrap();
        let inner = dir.join("b.txt");
        fs::write(&inner, OLD).unwrap();
        let base = base_of(&inner);
        set_mode(&inner, 0o444);
        set_mode(&dir, 0o555);
        let got = save(&inner, NEW, &base, TEXT_LIMIT);
        set_mode(&dir, 0o755);
        set_mode(&inner, 0o644);
        assert_eq!(got, Err(EditError::ReadOnly));
        assert_eq!(fs::read(&inner).unwrap(), OLD);
        assert_eq!(leftovers(&dir), Vec::<String>::new());
    }
}

#[test]
fn too_large_bytes_are_refused() {
    let (tmp, path) = setup("a.txt", OLD);
    let base = base_of(&path);
    let limit = OLD.len() as u64;
    let bytes = vec![b'x'; OLD.len() + 1];
    assert_eq!(
        save(&path, &bytes, &base, limit),
        Err(EditError::TooLarge)
    );
    assert_eq!(fs::read(&path).unwrap(), OLD);
    assert_eq!(leftovers(tmp.path()), Vec::<String>::new());
}
