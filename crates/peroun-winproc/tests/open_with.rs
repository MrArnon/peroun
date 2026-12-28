#![cfg(windows)]

use std::path::Path;

use peroun_winproc::open_with::open_with_info;

const OAIF_ALLOW_REGISTRATION: u32 = 0x1;
const OAIF_EXEC: u32 = 0x4;

fn text(wide: &[u16]) -> String {
    let end = wide.iter().rposition(|&u| u != 0).map_or(0, |i| i + 1);
    assert!(
        wide[end..].len() <= 1,
        "at most one terminating zero: {wide:?}"
    );
    String::from_utf16(&wide[..end]).unwrap()
}

#[test]
fn open_with_dialog_gets_the_parent_and_plain_path() {
    for (given, plain) in [
        (
            r"\\?\C:\fake-peroun\notes with spaces.txt",
            r"C:\fake-peroun\notes with spaces.txt",
        ),
        (
            r"\\?\UNC\fake-server\fake-share\notes.txt",
            r"\\fake-server\fake-share\notes.txt",
        ),
        (r"C:\fake-peroun\plain.txt", r"C:\fake-peroun\plain.txt"),
    ] {
        let (parent, path, flags) = open_with_info(0x1234, Path::new(given));
        assert_eq!(parent, 0x1234, "{given}");
        assert_eq!(text(&path), plain, "{given}");
        assert_eq!(flags, OAIF_EXEC | OAIF_ALLOW_REGISTRATION, "{given}");
    }
}
