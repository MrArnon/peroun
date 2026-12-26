use std::fs;
use std::path::{Path, PathBuf};

use peroun_lib::viewer::TextContent;
use peroun_lib::viewer::access::{Granted, ViewerState};
use peroun_lib::viewer::kind::TEXT_LIMIT;
use peroun_lib::viewer::read::{decode_text, default_action, read_bytes, read_text, stamp};
use peroun_lib::{OpenAction, entry_facts, open_action};

fn base() -> (tempfile::TempDir, PathBuf) {
    let tmp = tempfile::tempdir().unwrap();
    let real = fs::canonicalize(tmp.path()).unwrap();
    (tmp, real)
}

fn picked(state: &ViewerState, path: &Path) -> Granted {
    match state.admit_picked(path) {
        Ok((_id, g)) => g,
        Err(e) => panic!("{path:?}: {e}"),
    }
}

fn encoding(t: &TextContent) -> String {
    serde_json::to_value(&t.encoding)
        .unwrap()
        .as_str()
        .unwrap()
        .to_string()
}

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/viewers")
        .join(name)
}

#[test]
fn utf8_and_bom() {
    let plain = decode_text("h\u{e9}llo\n".as_bytes());
    assert_eq!(plain.text, "h\u{e9}llo\n");
    assert_eq!(encoding(&plain), "utf-8");
    assert!(!plain.crlf);
    let mut bom = vec![0xEF, 0xBB, 0xBF];
    bom.extend_from_slice("h\u{e9}llo\n".as_bytes());
    let with_bom = decode_text(&bom);
    assert_eq!(with_bom.text, "h\u{e9}llo\n");
    assert_eq!(encoding(&with_bom), "utf-8-bom");
}

#[test]
fn utf16_with_bom() {
    let mut le = vec![0xFF, 0xFE];
    le.extend(
        "h\u{e9}llo \u{2713}\n"
            .encode_utf16()
            .flat_map(u16::to_le_bytes),
    );
    let t = decode_text(&le);
    assert_eq!(t.text, "h\u{e9}llo \u{2713}\n");
    assert_eq!(encoding(&t), "utf-16le");
    let mut be = vec![0xFE, 0xFF];
    be.extend(
        "h\u{e9}llo \u{2713}\n"
            .encode_utf16()
            .flat_map(u16::to_be_bytes),
    );
    let t = decode_text(&be);
    assert_eq!(t.text, "h\u{e9}llo \u{2713}\n");
    assert_eq!(encoding(&t), "utf-16be");
}

#[test]
fn other_bytes_are_lossy() {
    let t = decode_text(b"caf\xe9 cr\xe8me \x93fake\x94\n");
    assert_eq!(encoding(&t), "lossy");
    assert!(t.text.starts_with("caf\u{FFFD}"), "{:?}", t.text);
    assert!(t.text.contains("cr\u{FFFD}me"), "{:?}", t.text);
}

#[test]
fn crlf_is_normalised_and_reported() {
    let t = decode_text(b"a\r\nb\r\n");
    assert_eq!(t.text, "a\nb\n");
    assert!(t.crlf);
    let t = decode_text(b"a\rb");
    assert_eq!(t.text, "a\rb");
    assert!(!t.crlf);
    let t = decode_text(b"a\nb\n");
    assert!(!t.crlf);
}

#[test]
fn text_over_the_limit_is_too_large() {
    let (_tmp, dir) = base();
    let state = ViewerState::default();
    let over = dir.join("over.txt");
    fs::write(&over, vec![b'a'; TEXT_LIMIT as usize + 1]).unwrap();
    match read_text(&picked(&state, &over)) {
        Ok(_) => panic!("read past the limit"),
        Err(e) => assert_eq!(e, "Too large to show here"),
    }
    let at = dir.join("at.txt");
    fs::write(&at, vec![b'a'; TEXT_LIMIT as usize]).unwrap();
    let t = read_text(&picked(&state, &at)).unwrap();
    assert_eq!(t.text.len() as u64, TEXT_LIMIT);
    let small = dir.join("small.txt");
    fs::write(&small, b"one\r\ntwo\r\n").unwrap();
    let t = read_text(&picked(&state, &small)).unwrap();
    assert_eq!(t.text, "one\ntwo\n");
    assert!(t.crlf);
}

#[test]
fn bytes_are_raw() {
    let (_tmp, dir) = base();
    let state = ViewerState::default();
    for name in ["nu.png", "iota.pdf"] {
        let bytes = fs::read(fixture(name)).unwrap();
        let path = dir.join(name);
        fs::write(&path, &bytes).unwrap();
        assert_eq!(read_bytes(&picked(&state, &path)).unwrap(), bytes, "{name}");
    }
}

#[test]
fn stamps_change_with_the_file() {
    let (_tmp, dir) = base();
    let state = ViewerState::default();
    let path = dir.join("alpha.txt");
    fs::write(&path, "abc").unwrap();
    let granted = picked(&state, &path);
    let first = stamp(&granted).expect("a stamp");
    assert_eq!(first.bytes, 3);
    assert!(first.modified_ms > 0);
    fs::write(&path, "abcdef").unwrap();
    let second = stamp(&granted).expect("a stamp");
    assert_eq!(second.bytes, 6);
    assert!(second.bytes != first.bytes || second.modified_ms != first.modified_ms);
}

#[test]
fn gone_file_has_no_stamp() {
    let (_tmp, dir) = base();
    let state = ViewerState::default();
    let path = dir.join("alpha.txt");
    fs::write(&path, "abc").unwrap();
    let granted = picked(&state, &path);
    assert!(stamp(&granted).is_some());
    fs::remove_file(&path).unwrap();
    assert!(stamp(&granted).is_none());
}

fn link_rule(path: &Path) -> OpenAction {
    open_action(path, entry_facts(path, &fs::metadata(path).unwrap()))
}

#[test]
fn default_app_rule_is_the_link_rule() {
    let (_tmp, dir) = base();
    let pdf = dir.join("alpha.pdf");
    fs::write(&pdf, fs::read(fixture("iota.pdf")).unwrap()).unwrap();
    assert_eq!(default_action(&pdf), OpenAction::Open);
    assert_eq!(default_action(&pdf), link_rule(&pdf));

    #[cfg(unix)]
    let script = {
        use std::os::unix::fs::PermissionsExt;
        let script = dir.join("tool.txt");
        fs::write(&script, "#!/bin/sh\necho fake\n").unwrap();
        fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
        script
    };
    #[cfg(not(unix))]
    let script = {
        let script = dir.join("tool.cmd");
        fs::write(&script, "@echo fake\r\n").unwrap();
        script
    };
    assert_eq!(default_action(&script), OpenAction::Reveal);
    assert_eq!(default_action(&script), link_rule(&script));

    let folder = dir.join("folder.txt");
    fs::create_dir_all(&folder).unwrap();
    assert_eq!(default_action(&folder), OpenAction::Reveal);
    assert_eq!(default_action(&folder), link_rule(&folder));
}
