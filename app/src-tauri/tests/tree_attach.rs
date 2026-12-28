use std::fs;
use std::path::{Path, PathBuf};

use peroun_lib::attachments::tree::{TREE_ATTACH_MAX, admit_tree_paths};

struct Folders {
    _known_dir: tempfile::TempDir,
    _other_dir: tempfile::TempDir,
    known: PathBuf,
    other: PathBuf,
}

fn folders() -> Folders {
    let known_dir = tempfile::tempdir().unwrap();
    let other_dir = tempfile::tempdir().unwrap();
    let known = fs::canonicalize(known_dir.path()).unwrap();
    let other = fs::canonicalize(other_dir.path()).unwrap();
    fs::create_dir_all(known.join("src")).unwrap();
    fs::write(known.join("src").join("fake-app.txt"), b"fake app text\n").unwrap();
    fs::write(known.join("fake-readme.txt"), b"fake readme\n").unwrap();
    fs::write(
        other.join("fake-secret.txt"),
        b"fake secret, not for attaching\n",
    )
    .unwrap();
    Folders {
        _known_dir: known_dir,
        _other_dir: other_dir,
        known,
        other,
    }
}

fn text(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}

#[test]
fn tree_attach_refuses_paths_outside_the_folder() {
    let f = folders();
    let known = [f.known.clone()];
    let outside = text(&f.other.join("fake-secret.txt"));

    let alone = admit_tree_paths(std::slice::from_ref(&outside), &known);
    assert!(
        alone.is_err(),
        "a path outside every known folder was admitted: {alone:?}"
    );

    let mixed = admit_tree_paths(&[text(&f.known.join("fake-readme.txt")), outside], &known);
    assert!(
        mixed.is_err(),
        "one refused path must refuse the call: {mixed:?}"
    );

    let climbing = text(
        &f.known
            .join("src")
            .join("..")
            .join("..")
            .join(f.other.file_name().unwrap())
            .join("fake-secret.txt"),
    );
    let escaped = admit_tree_paths(&[climbing], &known);
    assert!(
        escaped.is_err(),
        "a path climbing out of the folder was admitted: {escaped:?}"
    );

    let unknown = admit_tree_paths(&[text(&f.known.join("fake-readme.txt"))], &[]);
    assert!(
        unknown.is_err(),
        "a path was admitted with no known folder: {unknown:?}"
    );
}

#[cfg(unix)]
#[test]
fn tree_attach_refuses_links_out() {
    let f = folders();
    let known = [f.known.clone()];
    let file_link = f.known.join("fake-link.txt");
    std::os::unix::fs::symlink(f.other.join("fake-secret.txt"), &file_link).unwrap();
    let dir_link = f.known.join("fake-dir-link");
    std::os::unix::fs::symlink(&f.other, &dir_link).unwrap();

    for path in [
        file_link.clone(),
        dir_link.clone(),
        dir_link.join("fake-secret.txt"),
    ] {
        let answer = admit_tree_paths(&[text(&path)], &known);
        assert!(
            answer.is_err(),
            "{} resolves outside but was admitted: {answer:?}",
            path.display()
        );
    }

    let inner_link = f.known.join("fake-inner-link.txt");
    std::os::unix::fs::symlink(f.known.join("fake-readme.txt"), &inner_link).unwrap();
    let inside = admit_tree_paths(&[text(&inner_link)], &known).unwrap();
    assert_eq!(inside.len(), 1, "a link that stays inside is admitted");
}

#[test]
fn tree_attach_takes_a_folder() {
    let f = folders();
    let known = [f.known.clone()];

    let folder = admit_tree_paths(&[text(&f.known.join("src"))], &known).unwrap();
    assert_eq!(folder, vec![f.known.join("src")]);

    let both = admit_tree_paths(
        &[
            text(&f.known.join("src")),
            text(&f.known.join("src").join("fake-app.txt")),
        ],
        &known,
    )
    .unwrap();
    assert_eq!(
        both,
        vec![
            f.known.join("src"),
            f.known.join("src").join("fake-app.txt")
        ]
    );

    let missing = admit_tree_paths(&[text(&f.known.join("fake-missing"))], &known);
    assert!(missing.is_err(), "a missing path was admitted: {missing:?}");
}

#[test]
fn tree_attach_is_capped() {
    assert_eq!(TREE_ATTACH_MAX, 20);
    let f = folders();
    let known = [f.known.clone()];
    let files: Vec<String> = (0..=TREE_ATTACH_MAX)
        .map(|i| {
            let path = f.known.join(format!("fake-{i:02}.txt"));
            fs::write(&path, format!("fake file {i}\n")).unwrap();
            text(&path)
        })
        .collect();

    let admitted = admit_tree_paths(&files[..TREE_ATTACH_MAX], &known).unwrap();
    assert_eq!(admitted.len(), TREE_ATTACH_MAX);

    let over = admit_tree_paths(&files, &known).unwrap_err();

    // The cap's reason, not a path's, shows the count was checked before any path was read.
    let missing: Vec<String> = (0..=TREE_ATTACH_MAX)
        .map(|i| text(&f.known.join(format!("fake-missing-{i:02}.txt"))))
        .collect();
    let over_missing = admit_tree_paths(&missing, &known).unwrap_err();
    assert_eq!(over_missing, over);

    let mut outside_first = files.clone();
    outside_first[0] = text(&f.other.join("fake-secret.txt"));
    assert_eq!(admit_tree_paths(&outside_first, &known).unwrap_err(), over);

    let missing_under_cap = admit_tree_paths(&missing[..TREE_ATTACH_MAX], &known).unwrap_err();
    assert_ne!(missing_under_cap, over);
}
