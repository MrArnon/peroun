#![cfg(windows)]

use std::fs;
use std::io::{ErrorKind, Write};
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::process::Command;

use peroun_winproc::thumbnail::{is_cloud_placeholder, shell_image};

const READONLY: u32 = 0x1;
const HIDDEN: u32 = 0x2;
const ARCHIVE: u32 = 0x20;
const NORMAL: u32 = 0x80;
const SPARSE: u32 = 0x200;
const REPARSE_POINT: u32 = 0x400;
const OFFLINE: u32 = 0x1000;
const RECALL_ON_OPEN: u32 = 0x4_0000;
const PINNED: u32 = 0x8_0000;
const RECALL_ON_DATA_ACCESS: u32 = 0x40_0000;

struct Scratch(PathBuf);

impl Scratch {
    fn new(tag: &str) -> Scratch {
        let dir = std::env::temp_dir().join(format!(
            "peroun-winproc-thumbnail-{}-{tag}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Scratch(dir)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn offline(path: &Path) -> bool {
    fs::metadata(path).unwrap().file_attributes() & OFFLINE != 0
}

#[test]
fn cloud_files_get_no_preview() {
    for cloud in [OFFLINE, RECALL_ON_OPEN, RECALL_ON_DATA_ACCESS] {
        assert!(is_cloud_placeholder(cloud), "{cloud:#x} alone");
        for other in [READONLY, HIDDEN, ARCHIVE, SPARSE, REPARSE_POINT, PINNED] {
            assert!(
                is_cloud_placeholder(cloud | other),
                "{cloud:#x} with {other:#x}"
            );
        }
    }
    assert!(is_cloud_placeholder(
        OFFLINE | RECALL_ON_OPEN | RECALL_ON_DATA_ACCESS
    ));
    assert!(!is_cloud_placeholder(NORMAL));
    assert!(!is_cloud_placeholder(ARCHIVE));
    assert!(!is_cloud_placeholder(READONLY | ARCHIVE));

    let dir = Scratch::new("cloud");
    let path = dir.0.join("cloud.txt");
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .attributes(OFFLINE)
        .open(&path)
        .unwrap();
    file.write_all(b"fake cloud file\r\n").unwrap();
    drop(file);
    if !offline(&path) {
        let _ = Command::new("attrib").arg("+O").arg(&path).status();
    }
    if !offline(&path) {
        println!("skipped: this runner does not keep FILE_ATTRIBUTE_OFFLINE on a file");
        return;
    }
    let err = shell_image(&path, 256).expect_err("a cloud file was drawn");
    assert_eq!(err.kind(), ErrorKind::Unsupported);
    assert!(offline(&path));
}

#[test]
fn no_handler_says_so() {
    let dir = Scratch::new("missing");
    let err = shell_image(&dir.0.join("gone.fake-peroun-type"), 256)
        .expect_err("a missing file was drawn");
    assert_eq!(err.kind(), ErrorKind::Unsupported);
}
