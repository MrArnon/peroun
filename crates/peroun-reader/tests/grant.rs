mod reader_common;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use reader_common::*;
use serde_json::json;

fn refused(path: &Path, root: &Path, why: &str) {
    let mut reader = Reader::start(None);
    assert_eq!(
        reader.err(open(path, root, "parquet")),
        UNREADABLE,
        "{why}: {}",
        path.display()
    );
}

#[test]
fn reader_applies_the_grant_rules() {
    let root = Scratch::new("root");
    let outside = Scratch::new("outside");
    let granted = root.join("granted.parquet");
    fs::copy(epsilon("zstd"), &granted).unwrap();
    let away = outside.join("away.parquet");
    fs::copy(epsilon("zstd"), &away).unwrap();
    fs::create_dir(root.join("folder.parquet")).unwrap();

    refused(Path::new("granted.parquet"), root.path(), "a relative path");
    let name = outside.path().file_name().unwrap();
    let dotted = root.join("..").join(name).join("away.parquet");
    refused(&dotted, root.path(), "`..` out of the root");
    refused(&away, root.path(), "a file outside the root");
    refused(&root.join("folder.parquet"), root.path(), "a folder");

    #[cfg(unix)]
    {
        use std::os::unix::fs::symlink;

        let link = root.join("link.parquet");
        symlink(&away, &link).unwrap();
        refused(&link, root.path(), "a link out of the root");

        let fifo = root.join("fifo.parquet");
        let made = std::process::Command::new("mkfifo")
            .arg(&fifo)
            .status()
            .unwrap();
        assert!(made.success(), "mkfifo");
        refused(&fifo, root.path(), "a FIFO");

        let swapped = root.join("swapped.parquet");
        fs::copy(epsilon("zstd"), &swapped).unwrap();
        fs::remove_file(&swapped).unwrap();
        symlink(&granted, &swapped).unwrap();
        refused(
            &swapped,
            root.path(),
            "a file swapped for a link after the host's check",
        );
    }

    let mut reader = Reader::start(None);
    let info = reader.ok(open(&granted, root.path(), "parquet"));
    assert_eq!(info["isolated"], json!(true), "{info}");
    assert_eq!(info["rows"], json!(30), "{info}");
}

fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            sources(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

type Listing = BTreeMap<PathBuf, (u64, Option<SystemTime>)>;

fn listing(dir: &Path) -> Listing {
    let mut out = Listing::new();
    for entry in fs::read_dir(dir).unwrap() {
        let entry = entry.unwrap();
        let meta = fs::symlink_metadata(entry.path()).unwrap();
        out.insert(entry.path(), (meta.len(), meta.modified().ok()));
    }
    out
}

fn format_of(path: &Path) -> Option<&'static str> {
    match path.extension()?.to_str()? {
        "parquet" => Some("parquet"),
        "xls" => Some("xls"),
        "xlsb" => Some("xlsb"),
        "ods" => Some("ods"),
        _ => None,
    }
}

#[test]
fn reader_writes_nothing() {
    let mut files = Vec::new();
    sources(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut files,
    );
    assert!(!files.is_empty(), "the reader's sources are found");
    for file in &files {
        let text = fs::read_to_string(file).unwrap();
        for word in [
            "File::create",
            "fs::write",
            "fs::rename",
            "fs::remove",
            "create_dir",
        ] {
            assert!(!text.contains(word), "{} holds {word}", file.display());
        }
        if text.contains("OpenOptions") {
            for word in [
                ".write(true",
                ".append(true",
                ".create(true",
                ".create_new(true",
                ".truncate(true",
            ] {
                assert!(!text.contains(word), "{} opens with {word}", file.display());
            }
        }
    }

    let folders = [fixture_dir("viewers-4b/tables"), fixture_dir("viewers")];
    let before: Vec<Listing> = folders.iter().map(|d| listing(d.as_path())).collect();
    let mut ran = 0;
    for folder in &folders {
        for path in listing(folder).into_keys() {
            let Some(format) = format_of(&path) else {
                continue;
            };
            let mut reader = Reader::start(None);
            if reader.result(open(&path, folder, format)).is_ok() {
                let _ = reader.result(info());
                let _ = reader.result(rows(0, 50));
                let _ = reader.result(sort(Some(0), true));
                let _ = reader.result(find("a"));
            }
            reader.close_stdin();
            exited_with(reader.exit_within(WAIT), 0);
            assert!(reader.home.is_empty(), "{}", path.display());
            ran += 1;
        }
    }
    assert!(ran >= 10, "every table fixture ran ({ran})");
    let after: Vec<Listing> = folders.iter().map(|d| listing(d.as_path())).collect();
    assert_eq!(before, after, "the fixture folders are unchanged");
}
