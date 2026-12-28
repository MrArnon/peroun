#![cfg(windows)]

use std::fs;
use std::io::ErrorKind;
use std::path::PathBuf;

use peroun_winproc::thumbnail::shell_image;

struct Scratch(PathBuf);

impl Scratch {
    fn new(tag: &str) -> Scratch {
        let dir =
            std::env::temp_dir().join(format!("peroun-winproc-links-{}-{tag}", std::process::id()));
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

#[test]
fn a_type_without_a_thumbnail_handler_has_no_image() {
    let dir = Scratch::new("no-handler");
    for name in ["fake.fake-peroun-type", "fake-notes.txt"] {
        let path = dir.0.join(name);
        fs::write(&path, b"fake text the system has no thumbnail for\r\n").unwrap();
        let err = shell_image(&path, 256).expect_err("an icon stood in for a thumbnail");
        assert_eq!(err.kind(), ErrorKind::Unsupported, "{name}");
    }
}

#[test]
fn an_internet_shortcut_naming_a_share_is_not_drawn() {
    let dir = Scratch::new("shortcut");
    let path = dir.0.join("fake.url");
    fs::write(
        &path,
        "[InternetShortcut]\r\nURL=https://fake-host.invalid/\r\n\
         IconFile=\\\\fake-host.invalid\\fake-share\\fake.ico\r\nIconIndex=0\r\n",
    )
    .unwrap();
    let err = shell_image(&path, 256).expect_err("a shortcut was drawn");
    assert_eq!(err.kind(), ErrorKind::Unsupported);
}
