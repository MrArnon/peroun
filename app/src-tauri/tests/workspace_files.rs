use std::cell::Cell;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use peroun_git::{Entry, EntryKind, FileList, GitError};
use peroun_lib::files::{CACHE_FOLDERS, CACHE_TTL, FileListCache};
use peroun_lib::known_folder::check_known;

const REFUSED: &str = "Not a folder Peroun knows";

fn s(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}

fn named(name: &str) -> FileList {
    FileList {
        entries: vec![Entry {
            path: name.to_string(),
            kind: EntryKind::File,
        }],
        truncated: false,
        repo: false,
    }
}

fn folders(base: &Path, count: usize) -> Vec<PathBuf> {
    (0..count)
        .map(|n| {
            let dir = base.join(format!("f{n}"));
            fs::create_dir_all(&dir).unwrap();
            dir.canonicalize().unwrap()
        })
        .collect()
}

#[test]
fn unknown_folders_are_refused() {
    let base = tempfile::tempdir().unwrap();
    let repo = base.path().join("repo");
    let other = base.path().join("other");
    fs::create_dir_all(repo.join("src")).unwrap();
    fs::create_dir_all(&other).unwrap();
    let known = vec![repo.clone()];

    assert_eq!(
        check_known(&s(&repo), &known),
        Ok(repo.canonicalize().unwrap())
    );
    assert_eq!(
        check_known(&s(&repo.join("src")), &known),
        Ok(repo.join("src").canonicalize().unwrap())
    );

    let elsewhere = tempfile::tempdir().unwrap();
    assert_eq!(
        check_known(&s(elsewhere.path()), &known),
        Err(REFUSED.to_string())
    );
    assert_eq!(check_known(&s(&other), &known), Err(REFUSED.to_string()));
    assert_eq!(
        check_known(&s(&repo.join("..").join("other")), &known),
        Err(REFUSED.to_string())
    );

    #[cfg(unix)]
    {
        let link = repo.join("out");
        std::os::unix::fs::symlink(&other, &link).unwrap();
        assert_eq!(check_known(&s(&link), &known), Err(REFUSED.to_string()));
    }
}

#[test]
fn cache_reuses_within_its_ttl() {
    assert_eq!(CACHE_TTL, Duration::from_secs(15));
    assert_eq!(CACHE_FOLDERS, 8);
    let base = tempfile::tempdir().unwrap();
    let dirs = folders(base.path(), CACHE_FOLDERS + 1);
    let t0 = Instant::now();
    let loads = Cell::new(0);
    let load = |name: &str| -> Result<FileList, GitError> {
        loads.set(loads.get() + 1);
        Ok(named(name))
    };

    let cache = FileListCache::default();
    assert_eq!(
        cache.get_or_load(&dirs[0], t0, || load("first")),
        Ok(named("first"))
    );
    assert_eq!(
        cache.get_or_load(&dirs[0], t0 + Duration::from_secs(10), || load("second")),
        Ok(named("first"))
    );
    assert_eq!(loads.get(), 1);

    let cache = FileListCache::default();
    loads.set(0);
    cache.get_or_load(&dirs[0], t0, || load("first")).unwrap();
    assert_eq!(
        cache.get_or_load(&dirs[0], t0 + Duration::from_secs(16), || load("second")),
        Ok(named("second"))
    );
    assert_eq!(loads.get(), 2);

    let cache = FileListCache::default();
    loads.set(0);
    for (n, dir) in dirs.iter().take(CACHE_FOLDERS).enumerate() {
        cache
            .get_or_load(dir, t0, || load(&format!("f{n}")))
            .unwrap();
    }
    assert_eq!(loads.get(), CACHE_FOLDERS);
    let t1 = t0 + Duration::from_secs(1);
    assert_eq!(
        cache.get_or_load(&dirs[0], t1, || load("again")),
        Ok(named("f0"))
    );
    assert_eq!(loads.get(), CACHE_FOLDERS);

    let t2 = t0 + Duration::from_secs(2);
    cache
        .get_or_load(&dirs[CACHE_FOLDERS], t2, || load("ninth"))
        .unwrap();
    assert_eq!(loads.get(), CACHE_FOLDERS + 1);

    let t3 = t0 + Duration::from_secs(3);
    assert_eq!(
        cache.get_or_load(&dirs[0], t3, || load("again")),
        Ok(named("f0"))
    );
    assert_eq!(loads.get(), CACHE_FOLDERS + 1);
    assert_eq!(
        cache.get_or_load(&dirs[1], t3, || load("reloaded")),
        Ok(named("reloaded"))
    );
    assert_eq!(loads.get(), CACHE_FOLDERS + 2);
}

#[test]
fn load_errors_are_not_cached() {
    let base = tempfile::tempdir().unwrap();
    let dir = folders(base.path(), 1).remove(0);
    let t0 = Instant::now();
    let cache = FileListCache::default();

    assert_eq!(
        cache.get_or_load(&dir, t0, || Err(GitError::Failed(
            "fake failure".to_string()
        ))),
        Err(GitError::Failed("fake failure".to_string()))
    );
    assert_eq!(
        cache.get_or_load(&dir, t0 + Duration::from_secs(1), || Ok(named("good"))),
        Ok(named("good"))
    );
    assert_eq!(
        cache.get_or_load(&dir, t0 + Duration::from_secs(2), || Ok(named("later"))),
        Ok(named("good"))
    );
}
