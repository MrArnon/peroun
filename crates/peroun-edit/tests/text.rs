use std::fs;
use std::path::{Path, PathBuf};

use peroun_edit::text::{
    EditError, Encoding, LineEnds, Loaded, TEXT_LIMIT, WriteEnds, encode, hash_hex, load,
};

const LINES: [&str; 3] = [
    "fake-sample alpha",
    "beta = 2 \u{d7} gamma",
    "\u{3b4}\u{3ad}\u{3bb}\u{3c4}\u{3b1} \u{1f600} end",
];

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/editor/text")
        .join(name)
}

fn loaded(path: &Path) -> Loaded {
    match load(path, TEXT_LIMIT) {
        Ok(l) => l,
        Err(e) => panic!("{} did not load: {e:?}", path.display()),
    }
}

fn joined_lf() -> String {
    format!("{}\n", LINES.join("\n"))
}

fn encoded(text: &str, encoding: Encoding) -> Vec<u8> {
    match encoding {
        Encoding::Utf8 => text.as_bytes().to_vec(),
        Encoding::Utf8Bom => [&[0xef, 0xbb, 0xbf][..], text.as_bytes()].concat(),
        Encoding::Utf16Le => {
            let mut out = vec![0xff, 0xfe];
            text.encode_utf16()
                .for_each(|u| out.extend(u.to_le_bytes()));
            out
        }
        Encoding::Utf16Be => {
            let mut out = vec![0xfe, 0xff];
            text.encode_utf16()
                .for_each(|u| out.extend(u.to_be_bytes()));
            out
        }
    }
}

fn write(dir: &Path, name: &str, bytes: &[u8]) -> PathBuf {
    let path = dir.join(name);
    fs::write(&path, bytes).unwrap();
    path
}

#[test]
fn utf16_damage_is_lossy() {
    let tmp = tempfile::tempdir().unwrap();
    let unpaired = write(
        tmp.path(),
        "unpaired.txt",
        &[0xff, 0xfe, 0x61, 0x00, 0x00, 0xd8, 0x62, 0x00],
    );
    let odd = write(tmp.path(), "odd.txt", &[0xff, 0xfe, 0x61, 0x00, 0x62]);
    for path in [unpaired, odd] {
        let l = loaded(&path);
        assert!(l.lossy, "{} not lossy", path.display());
        assert!(l.text.contains('\u{fffd}'), "{:?}", l.text);
        assert!(l.text.starts_with('a'), "{:?}", l.text);
    }
}

#[test]
fn decodes_as_the_viewer_does() {
    for (name, encoding) in [
        ("utf8-lf.txt", Encoding::Utf8),
        ("utf8-bom-lf.txt", Encoding::Utf8Bom),
        ("utf16le-lf.txt", Encoding::Utf16Le),
        ("utf16be-lf.txt", Encoding::Utf16Be),
    ] {
        let l = loaded(&fixture(name));
        assert_eq!(l.encoding, encoding, "{name}");
        assert_eq!(l.text, joined_lf(), "{name}");
        assert!(!l.lossy, "{name}");
        assert_eq!(l.line_ends, LineEnds::Lf, "{name}");
    }
    let bad = loaded(&fixture("invalid-utf8.txt"));
    assert!(bad.lossy);
    assert!(bad.text.contains('\u{fffd}'), "{:?}", bad.text);
    assert!(
        bad.text.starts_with("fake-sample before\n"),
        "{:?}",
        bad.text
    );
    assert!(bad.text.ends_with("\nafter\n"), "{:?}", bad.text);
}

#[test]
fn line_ends_are_found() {
    let tmp = tempfile::tempdir().unwrap();
    let one = write(tmp.path(), "one.txt", b"fake-sample one line");
    let cases = [
        (fixture("utf8-lf.txt"), LineEnds::Lf, joined_lf()),
        (fixture("utf8-crlf.txt"), LineEnds::Crlf, joined_lf()),
        (fixture("utf8-mixed.txt"), LineEnds::Mixed, joined_lf()),
        (fixture("utf8-cr.txt"), LineEnds::Mixed, joined_lf()),
        (fixture("utf16le-crlf.txt"), LineEnds::Crlf, joined_lf()),
        (fixture("utf16be-cr.txt"), LineEnds::Mixed, joined_lf()),
        (fixture("utf8-no-final.txt"), LineEnds::Lf, LINES.join("\n")),
        (one, LineEnds::None, "fake-sample one line".to_string()),
    ];
    for (path, ends, text) in cases {
        let l = loaded(&path);
        assert_eq!(l.line_ends, ends, "{}", path.display());
        assert_eq!(l.text, text, "{}", path.display());
        assert!(!l.text.contains('\r'), "{}", path.display());
    }
}

#[test]
fn encode_round_trips_byte_for_byte() {
    let tmp = tempfile::tempdir().unwrap();
    let encodings = [
        Encoding::Utf8,
        Encoding::Utf8Bom,
        Encoding::Utf16Le,
        Encoding::Utf16Be,
    ];
    let mut n = 0;
    for encoding in encodings {
        for (ends, sep, found) in [
            (WriteEnds::Lf, "\n", LineEnds::Lf),
            (WriteEnds::Crlf, "\r\n", LineEnds::Crlf),
        ] {
            for final_end in [true, false] {
                let mut text = LINES.join(sep);
                if final_end {
                    text.push_str(sep);
                }
                let bytes = encoded(&text, encoding);
                n += 1;
                let path = write(tmp.path(), &format!("case-{n}.txt"), &bytes);
                let l = loaded(&path);
                let what = format!("{encoding:?} {ends:?} final={final_end}");
                assert_eq!(l.encoding, encoding, "{what}");
                assert_eq!(l.line_ends, found, "{what}");
                assert_eq!(encode(&l.text, l.encoding, ends), bytes, "{what}");
            }
        }
    }
    for name in ["utf8-crlf.txt", "utf16le-lf.txt", "utf8-bom-no-final.txt"] {
        let path = fixture(name);
        let l = loaded(&path);
        let ends = if l.line_ends == LineEnds::Crlf {
            WriteEnds::Crlf
        } else {
            WriteEnds::Lf
        };
        assert_eq!(
            encode(&l.text, l.encoding, ends),
            fs::read(&path).unwrap(),
            "{name}"
        );
    }
}

#[test]
fn hash_is_sha256_hex() {
    assert_eq!(
        hash_hex(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    for name in ["utf8-crlf.txt", "utf16be-mixed.txt", "invalid-utf8.txt"] {
        let path = fixture(name);
        let bytes = fs::read(&path).unwrap();
        let l = loaded(&path);
        assert_eq!(l.stamp.hash, hash_hex(&bytes), "{name}");
        assert_eq!(l.stamp.hash.len(), 64, "{name}");
        assert!(
            l.stamp
                .hash
                .chars()
                .all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c)),
            "{name}"
        );
        assert_eq!(l.stamp.bytes, bytes.len() as u64, "{name}");
        assert!(l.stamp.modified_ms > 0, "{name}");
    }
}

#[test]
fn too_large_and_special_files() {
    let tmp = tempfile::tempdir().unwrap();
    let limit = 32;
    let at = write(tmp.path(), "at.txt", &[b'x'; 32]);
    let past = write(tmp.path(), "past.txt", &[b'x'; 33]);
    assert_eq!(load(&at, limit).map(|l| l.stamp.bytes), Ok(32));
    assert_eq!(load(&past, limit), Err(EditError::TooLarge));

    let folder = tmp.path().join("folder");
    fs::create_dir(&folder).unwrap();
    assert_eq!(load(&folder, TEXT_LIMIT), Err(EditError::Unreadable));

    #[cfg(unix)]
    {
        use std::sync::mpsc;
        use std::time::Duration;

        let fifo = tmp.path().join("pipe");
        let made = std::process::Command::new("mkfifo")
            .arg(&fifo)
            .status()
            .unwrap();
        assert!(made.success());
        let (tx, rx) = mpsc::channel();
        let path = fifo.clone();
        std::thread::spawn(move || {
            let _ = tx.send(load(&path, TEXT_LIMIT));
        });
        let got = rx
            .recv_timeout(Duration::from_secs(10))
            .expect("loading a FIFO blocked");
        assert_eq!(got, Err(EditError::Unreadable));
    }
}
