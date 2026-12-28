use std::fs;
use std::path::Path;

use peroun_reader::thumbnail::{PREVIEW_NONE, answer, shell_resolves};
use peroun_reader_protocol::limits::{PREVIEW_MAX_BYTES, PREVIEW_SIDE};

#[test]
fn shell_links_are_named_by_their_kind() {
    for name in [
        "fake.lnk",
        "fake.URL",
        "Fake.Library-MS",
        "fake.searchConnector-ms",
        r"C:\fake\folder\fake.url",
    ] {
        assert!(shell_resolves(Path::new(name)), "{name}");
    }
    for name in [
        "fake.png",
        "fake.urls",
        "fake-url",
        "fake.lnk.txt",
        "lnk",
        "fake",
    ] {
        assert!(!shell_resolves(Path::new(name)), "{name}");
    }
}

#[test]
fn a_shortcut_naming_a_share_gets_no_preview() {
    let tmp = std::env::temp_dir().join(format!("peroun-reader-links-{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).unwrap();
    let root = fs::canonicalize(&tmp).unwrap();
    let path = root.join("fake.url");
    fs::write(
        &path,
        "[InternetShortcut]\r\nURL=https://fake-host.invalid/\r\n\
         IconFile=\\\\fake-host.invalid\\fake-share\\fake.ico\r\n",
    )
    .unwrap();
    let got = answer(&path, &root, PREVIEW_SIDE, PREVIEW_MAX_BYTES);
    let _ = fs::remove_dir_all(&tmp);
    assert_eq!(got, Err(PREVIEW_NONE.to_string()));
}
