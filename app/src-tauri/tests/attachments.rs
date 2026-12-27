use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use peroun_lib::{
    AttachError, Attachment, AttachmentKind, AttachmentStore, DROP_TTL, DropLog, ImageInfo,
    LiveSession, MAX_HELD_IMAGE_BYTES, MAX_IMAGE_BYTES, MAX_IMAGE_SIDE, MAX_PENDING,
    MAX_PENDING_IMAGE_BYTES, MAX_PER_MESSAGE, Taken, check_open, is_message_id, mention,
    sniff_image,
};

const KEY: &str = "s-1";
const MIB: usize = 1024 * 1024;

fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc ^= u32::from(b);
        for _ in 0..8 {
            crc = if crc & 1 == 1 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

fn png_chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&u32::try_from(data.len()).unwrap().to_be_bytes());
    let start = out.len();
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    let crc = crc32(&out[start..]);
    out.extend_from_slice(&crc.to_be_bytes());
}

fn png(width: u32, height: u32) -> Vec<u8> {
    let mut out = vec![0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A];
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&width.to_be_bytes());
    ihdr.extend_from_slice(&height.to_be_bytes());
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]);
    png_chunk(&mut out, b"IHDR", &ihdr);
    png_chunk(
        &mut out,
        b"IDAT",
        &[0x78, 0x9C, 0x63, 0x60, 0x00, 0x00, 0x00, 0x02, 0x00, 0x01],
    );
    png_chunk(&mut out, b"IEND", &[]);
    out
}

fn padded(mut bytes: Vec<u8>, len: usize) -> Vec<u8> {
    bytes.resize(len, 0);
    bytes
}

fn gif(width: u16, height: u16) -> Vec<u8> {
    let mut out = b"GIF89a".to_vec();
    out.extend_from_slice(&width.to_le_bytes());
    out.extend_from_slice(&height.to_le_bytes());
    out.extend_from_slice(&[0x00, 0x00, 0x00]);
    out.extend_from_slice(&[
        0x2C, 0, 0, 0, 0, 0x01, 0, 0x01, 0, 0x00, 0x02, 0x02, 0x44, 0x01, 0x00,
    ]);
    out.push(0x3B);
    out
}

fn jpeg_segment(out: &mut Vec<u8>, marker: u8, body: &[u8]) {
    out.extend_from_slice(&[0xFF, marker]);
    out.extend_from_slice(&u16::try_from(body.len() + 2).unwrap().to_be_bytes());
    out.extend_from_slice(body);
}

// The DHT segment (marker C4) sits before SOF0 so that only a real frame header gives the size.
fn jpeg(width: u16, height: u16) -> Vec<u8> {
    let mut out = vec![0xFF, 0xD8];
    jpeg_segment(&mut out, 0xE0, b"JFIF\0\x01\x01\0\0\x01\0\x01\0\0");
    let mut dqt = vec![0x00];
    dqt.extend_from_slice(&[1u8; 64]);
    jpeg_segment(&mut out, 0xDB, &dqt);
    let mut dht = vec![0x00, 0, 1];
    dht.extend_from_slice(&[0u8; 14]);
    dht.push(0x00);
    jpeg_segment(&mut out, 0xC4, &dht);
    let mut sof = vec![8];
    sof.extend_from_slice(&height.to_be_bytes());
    sof.extend_from_slice(&width.to_be_bytes());
    sof.extend_from_slice(&[1, 1, 0x11, 0]);
    jpeg_segment(&mut out, 0xC0, &sof);
    out.extend_from_slice(&[0xFF, 0xD9]);
    out
}

fn riff_webp(chunk: &[u8; 4], body: &[u8]) -> Vec<u8> {
    let mut out = b"RIFF".to_vec();
    out.extend_from_slice(&u32::try_from(4 + 8 + body.len()).unwrap().to_le_bytes());
    out.extend_from_slice(b"WEBP");
    out.extend_from_slice(chunk);
    out.extend_from_slice(&u32::try_from(body.len()).unwrap().to_le_bytes());
    out.extend_from_slice(body);
    out
}

fn webp_lossy(width: u16, height: u16) -> Vec<u8> {
    let mut body = vec![0x10, 0x02, 0x00, 0x9D, 0x01, 0x2A];
    body.extend_from_slice(&width.to_le_bytes());
    body.extend_from_slice(&height.to_le_bytes());
    body.extend_from_slice(&[0u8; 8]);
    riff_webp(b"VP8 ", &body)
}

fn webp_lossless(width: u32, height: u32) -> Vec<u8> {
    let bits = (width - 1) | ((height - 1) << 14);
    let mut body = vec![0x2F];
    body.extend_from_slice(&bits.to_le_bytes());
    body.extend_from_slice(&[0u8; 7]);
    riff_webp(b"VP8L", &body)
}

fn text_bytes() -> Vec<u8> {
    b"plain words, nothing more\n".to_vec()
}

fn svg_bytes() -> Vec<u8> {
    br#"<svg xmlns="http://www.w3.org/2000/svg" width="1" height="1"></svg>"#.to_vec()
}

fn write(dir: &Path, name: &str, bytes: &[u8]) -> PathBuf {
    let path = dir.join(name);
    fs::write(&path, bytes).unwrap();
    path
}

fn info(media_type: &'static str, width: u32, height: u32) -> Option<ImageInfo> {
    Some(ImageInfo {
        media_type,
        width,
        height,
    })
}

#[test]
fn sniffs_each_type_with_its_size() {
    assert_eq!(sniff_image(&png(1, 1)), info("image/png", 1, 1));
    assert_eq!(sniff_image(&gif(3, 2)), info("image/gif", 3, 2));
    assert_eq!(sniff_image(&jpeg(4, 5)), info("image/jpeg", 4, 5));
    assert_eq!(sniff_image(&webp_lossy(6, 7)), info("image/webp", 6, 7));
    assert_eq!(sniff_image(&webp_lossless(6, 7)), info("image/webp", 6, 7));
    assert_eq!(
        sniff_image(&png(9000, 10)[..33]),
        info("image/png", 9000, 10)
    );
    assert_eq!(sniff_image(&png(1, 1)[..8]), None);
    assert_eq!(sniff_image(&text_bytes()), None);
}

#[test]
fn names_never_decide_the_type() {
    let store = AttachmentStore::default();
    let dir = tempfile::tempdir().unwrap();

    let pasted = store.add_image(KEY, png(1, 1), "alpha.txt").unwrap();
    assert_eq!(pasted.kind, AttachmentKind::Image);
    assert_eq!(pasted.media_type.as_deref(), Some("image/png"));
    assert_eq!((pasted.width, pasted.height), (Some(1), Some(1)));
    assert_eq!(pasted.bytes, png(1, 1).len() as u64);

    let dropped = store
        .add_path(KEY, &write(dir.path(), "alpha.txt", &png(1, 1)))
        .unwrap();
    assert_eq!(dropped.kind, AttachmentKind::Image);
    assert_eq!(dropped.media_type.as_deref(), Some("image/png"));

    let beta = store
        .add_path(KEY, &write(dir.path(), "beta.png", &text_bytes()))
        .unwrap();
    assert_eq!(beta.kind, AttachmentKind::File);
    assert_eq!(beta.preview_data_url, None);

    let err = store.add_image(KEY, text_bytes(), "beta.png").unwrap_err();
    assert_eq!(err, AttachError::NotImage);
    assert_eq!(err.message(), "PNG, JPEG, GIF or WebP only.");
}

#[test]
fn svg_is_not_an_image() {
    let store = AttachmentStore::default();
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(
        store.add_image(KEY, svg_bytes(), "gamma.svg").unwrap_err(),
        AttachError::NotImage
    );
    let dropped = store
        .add_path(KEY, &write(dir.path(), "gamma.svg", &svg_bytes()))
        .unwrap();
    assert_eq!(dropped.kind, AttachmentKind::File);
    assert_eq!(dropped.preview_data_url, None);
}

#[test]
fn limits_on_paste() {
    assert_eq!(MAX_IMAGE_BYTES, 5 * MIB);
    assert_eq!(MAX_IMAGE_SIDE, 8000);
    let store = AttachmentStore::default();

    let over = padded(png(1, 1), MAX_IMAGE_BYTES + 1);
    let err = store.add_image(KEY, over, "big.png").unwrap_err();
    assert_eq!(err, AttachError::TooLarge);
    assert_eq!(err.message(), "Images up to 5 MB.");

    let at_limit = padded(png(1, 1), MAX_IMAGE_BYTES);
    assert_eq!(
        store.add_image(KEY, at_limit, "edge.png").unwrap().kind,
        AttachmentKind::Image
    );

    let err = store.add_image(KEY, png(9000, 10), "wide.png").unwrap_err();
    assert_eq!(err, AttachError::TooBig);
    assert_eq!(err.message(), "Images up to 8000 pixels a side.");
}

#[test]
fn oversized_drop_becomes_a_file() {
    let store = AttachmentStore::default();
    let dir = tempfile::tempdir().unwrap();
    let heavy = write(dir.path(), "heavy.png", &padded(png(1, 1), 6 * MIB));
    let wide = write(dir.path(), "wide.png", &png(9000, 10));
    for path in [heavy, wide] {
        let att = store.add_path(KEY, &path).unwrap();
        assert_eq!(att.kind, AttachmentKind::File, "{path:?}");
        assert_eq!(att.preview_data_url, None, "{path:?}");
    }
}

#[test]
fn pending_limits() {
    assert_eq!(MAX_PENDING, 40);
    assert_eq!(MAX_PENDING_IMAGE_BYTES, 40 * MIB);
    let store = AttachmentStore::default();
    let dir = tempfile::tempdir().unwrap();
    for n in 0..MAX_PENDING {
        let path = write(dir.path(), &format!("note-{n}.txt"), &text_bytes());
        store.add_path("s-count", &path).unwrap();
    }
    let last = write(dir.path(), "note-last.txt", &text_bytes());
    let err = store.add_path("s-count", &last).unwrap_err();
    assert_eq!(err, AttachError::SessionFull);
    assert_eq!(
        err.message(),
        "Too many attachments are waiting in this session."
    );
    assert_eq!(
        store
            .add_image("s-count", png(1, 1), "one.png")
            .unwrap_err(),
        AttachError::SessionFull
    );
    store.add_path("s-other", &last).unwrap();

    let full = padded(png(1, 1), MAX_IMAGE_BYTES);
    for n in 0..MAX_PENDING_IMAGE_BYTES / MAX_IMAGE_BYTES {
        store
            .add_image("s-bytes", full.clone(), &format!("full-{n}.png"))
            .unwrap();
    }
    assert_eq!(
        store
            .add_image("s-bytes", png(1, 1), "tiny.png")
            .unwrap_err(),
        AttachError::SessionFull
    );
    store.add_path("s-bytes", &last).unwrap();
}

#[test]
fn bad_names_are_refused() {
    let store = AttachmentStore::default();
    let dir = tempfile::tempdir().unwrap();
    // Windows refuses control characters in file names, so only the bidi case can exist there.
    let names: &[&str] = if cfg!(windows) {
        &["evil\u{202e}txt.exe"]
    } else {
        &[
            "line\nbreak.txt",
            "\u{1b}[31mred.txt",
            "evil\u{202e}txt.exe",
        ]
    };
    for name in names {
        let path = write(dir.path(), name, &text_bytes());
        let err = store.add_path(KEY, &path).unwrap_err();
        assert_eq!(err, AttachError::BadName, "{name:?}");
        assert_eq!(err.message(), "This file name cannot be attached.");
    }
}

#[test]
fn paths_need_a_native_drop() {
    let dir = tempfile::tempdir().unwrap();
    let file = |name: &str| write(dir.path(), name, &text_bytes());
    let (one, two, late, never) = (
        file("one.txt"),
        file("two.txt"),
        file("late.txt"),
        file("x.txt"),
    );
    let log = DropLog::default();
    let now = Instant::now();
    log.record(vec![one.clone(), two.clone()], now);

    let err = log.claim(std::slice::from_ref(&never), now).unwrap_err();
    assert_eq!(err, AttachError::NotDropped);
    assert_eq!(err.message(), "Drop the files again.");

    log.claim(std::slice::from_ref(&one), now).unwrap();
    assert_eq!(
        log.claim(std::slice::from_ref(&one), now),
        Err(AttachError::NotDropped)
    );

    assert_eq!(DROP_TTL, Duration::from_secs(60));
    log.record(vec![late.clone()], now);
    let later = now + Duration::from_secs(61);
    assert_eq!(
        log.claim(std::slice::from_ref(&late), later),
        Err(AttachError::NotDropped)
    );

    assert_eq!(
        log.claim(&[two.clone(), never], now),
        Err(AttachError::NotDropped)
    );
    log.claim(&[two], now).unwrap();
}

#[test]
fn take_is_all_or_nothing() {
    let store = AttachmentStore::default();
    let dir = tempfile::tempdir().unwrap();
    let good_path = write(dir.path(), "good.txt", &text_bytes());
    let good = store.add_path(KEY, &good_path).unwrap();

    let ids = [good.id.clone(), "a-404404".to_string()];
    let err = store.take(KEY, &ids).unwrap_err();
    assert_eq!(err, AttachError::Unknown);
    assert_eq!(err.message(), "An attachment is no longer available.");
    assert_eq!(
        store.take("s-other", std::slice::from_ref(&good.id)),
        Err(AttachError::Unknown)
    );

    let taken = store.take(KEY, std::slice::from_ref(&good.id)).unwrap();
    assert_eq!(taken.len(), 1);
    match &taken[0] {
        Taken::Path { kind, path } => {
            assert_eq!(*kind, AttachmentKind::File);
            assert!(path.is_absolute() && path.ends_with("good.txt"), "{path:?}");
            #[cfg(unix)]
            assert_eq!(path, &fs::canonicalize(&good_path).unwrap());
        }
        other => panic!("expected a path, got {other:?}"),
    }
    assert_eq!(
        store.take(KEY, std::slice::from_ref(&good.id)),
        Err(AttachError::Unknown)
    );

    let ids: Vec<String> = (0..=MAX_PER_MESSAGE)
        .map(|n| {
            let path = write(dir.path(), &format!("many-{n}.txt"), &text_bytes());
            store.add_path(KEY, &path).unwrap().id
        })
        .collect();
    let err = store.take(KEY, &ids).unwrap_err();
    assert_eq!(err, AttachError::TooMany);
    assert_eq!(err.message(), "Up to 10 attachments a message.");
    assert_eq!(
        store.take(KEY, &ids[..MAX_PER_MESSAGE]).unwrap().len(),
        MAX_PER_MESSAGE
    );
}

fn quoted(path: &Path) -> String {
    let text = path.display().to_string();
    if text.chars().any(char::is_whitespace) {
        format!("@\"{text}\"")
    } else {
        format!("@{text}")
    }
}

#[test]
fn mentions_are_relative_inside_the_folder() {
    let root = tempfile::tempdir().unwrap();
    let cwd = fs::canonicalize(root.path()).unwrap();
    fs::create_dir_all(cwd.join("src").join("deep")).unwrap();
    fs::create_dir_all(cwd.join("dir with space")).unwrap();
    let beta = write(&cwd.join("src"), "beta.ts", &text_bytes());
    let eta = write(&cwd.join("src").join("deep"), "eta.ts", &text_bytes());
    let gamma = write(&cwd.join("dir with space"), "gamma.txt", &text_bytes());
    let elsewhere = tempfile::tempdir().unwrap();
    let outside = write(
        &fs::canonicalize(elsewhere.path()).unwrap(),
        "delta.txt",
        &text_bytes(),
    );

    assert_eq!(mention(&cwd, AttachmentKind::File, &beta), "@src/beta.ts");
    assert_eq!(
        mention(&cwd, AttachmentKind::File, &eta),
        "@src/deep/eta.ts"
    );
    assert_eq!(
        mention(&cwd, AttachmentKind::Folder, &cwd.join("src")),
        "@src/"
    );
    assert_eq!(
        mention(&cwd, AttachmentKind::File, &gamma),
        "@\"dir with space/gamma.txt\""
    );
    assert_eq!(
        mention(&cwd, AttachmentKind::File, &outside),
        quoted(&outside)
    );
}

#[cfg(unix)]
#[test]
fn a_quote_in_a_path_cannot_break_out_of_its_mention() {
    let store = AttachmentStore::default();
    let root = tempfile::tempdir().unwrap();
    let cwd = fs::canonicalize(root.path()).unwrap();
    let nested = cwd.join("a\" @~").join(".ssh");
    fs::create_dir_all(&nested).unwrap();
    let file = write(&nested, "id_rsa \"b", &text_bytes());
    assert!(file.ends_with("a\" @~/.ssh/id_rsa \"b"));
    assert_eq!(store.add_path(KEY, &file), Err(AttachError::BadName));
    assert_eq!(
        store.add_path(KEY, &cwd.join("a\" @~")),
        Err(AttachError::BadName)
    );
    let quoted = write(&cwd, "say \"hi\".txt", &text_bytes());
    assert_eq!(store.add_path(KEY, &quoted), Err(AttachError::BadName));
}

#[cfg(unix)]
#[test]
fn a_name_that_is_not_utf8_is_refused() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;
    let store = AttachmentStore::default();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(OsStr::from_bytes(b"caf\xe9.txt"));
    // Some file systems refuse such a name, so only a created file is checked by name.
    let _ = fs::write(&path, text_bytes());
    assert_eq!(store.add_path(KEY, &path), Err(AttachError::BadName));
}

#[test]
fn a_relative_mention_never_starts_like_home_a_mention_or_an_option() {
    let store = AttachmentStore::default();
    let root = tempfile::tempdir().unwrap();
    let cwd = fs::canonicalize(root.path()).unwrap();
    let home_like = cwd.join("~").join(".ssh");
    fs::create_dir_all(&home_like).unwrap();
    let key = write(&home_like, "id_rsa", &text_bytes());
    let at = write(&cwd, "@notes.md", &text_bytes());
    let dash = write(&cwd, "-rf.txt", &text_bytes());
    let plain = write(&cwd, "a~b.txt", &text_bytes());

    let added = store.add_path(KEY, &key).unwrap();
    let taken = store.take(KEY, std::slice::from_ref(&added.id)).unwrap();
    let Taken::Path { kind, path } = &taken[0] else {
        panic!("expected a path, got {taken:?}");
    };
    assert_eq!(mention(&cwd, *kind, path), "@./~/.ssh/id_rsa");
    assert_eq!(
        mention(&cwd, AttachmentKind::Folder, &cwd.join("~")),
        "@./~/"
    );
    assert_eq!(mention(&cwd, AttachmentKind::File, &at), "@./@notes.md");
    assert_eq!(mention(&cwd, AttachmentKind::File, &dash), "@./-rf.txt");
    assert_eq!(mention(&cwd, AttachmentKind::File, &plain), "@a~b.txt");
}

#[cfg(unix)]
#[test]
fn a_pipe_attaches_as_a_file_without_being_opened() {
    let dir = tempfile::tempdir().unwrap();
    let pipe = dir.path().join("shot.png");
    let made = std::process::Command::new("mkfifo")
        .arg(&pipe)
        .status()
        .unwrap();
    assert!(made.success());
    let (tx, rx) = std::sync::mpsc::channel();
    let asked = pipe.clone();
    std::thread::spawn(move || {
        let store = AttachmentStore::default();
        let _ = tx.send(store.add_path(KEY, &asked));
    });
    let added = rx
        .recv_timeout(Duration::from_secs(5))
        .expect("adding a pipe must not wait for a writer")
        .unwrap();
    assert_eq!(added.kind, AttachmentKind::File);
    assert_eq!(added.preview_data_url, None);
    assert_eq!(added.bytes, 0);
}

#[test]
fn waiting_images_hold_their_bytes_only() {
    let store = AttachmentStore::default();
    let bytes = padded(png(4, 4), MIB);
    let added = store.add_image(KEY, bytes, "shot.png").unwrap();
    assert!(added.preview_data_url.as_ref().unwrap().len() > MIB);
    assert_eq!(store.held_bytes(), MIB);
    let ids = [added.id];
    let held = store.hold(KEY, &ids).unwrap();
    assert_eq!(store.held_bytes(), 0);
    store.put_back(KEY, held);
    assert_eq!(store.held_bytes(), MIB);
}

#[test]
fn waiting_images_have_a_limit_across_sessions() {
    assert_eq!(MAX_HELD_IMAGE_BYTES, 4 * MAX_PENDING_IMAGE_BYTES);
    let store = AttachmentStore::default();
    let full = padded(png(1, 1), MAX_IMAGE_BYTES);
    let per_session = MAX_PENDING_IMAGE_BYTES / MAX_IMAGE_BYTES;
    for session in 0..4 {
        for n in 0..per_session {
            store
                .add_image(&format!("s-{session}"), full.clone(), &format!("{n}.png"))
                .unwrap();
        }
    }
    assert_eq!(
        store.add_image("s-5", png(1, 1), "one.png").unwrap_err(),
        AttachError::SessionFull
    );
}

#[test]
fn attachments_wait_only_for_open_sessions() {
    let live = |key: &str, state: &str| LiveSession {
        key: key.to_string(),
        cwd: "/work".to_string(),
        resume_id: None,
        agent_session_id: None,
        profile_id: None,
        permission_mode: None,
        model: None,
        state: state.to_string(),
        agent_id: None,
    };
    let sessions = [
        live("s-1", "ready"),
        live("s-2", "closed"),
        live("s-3", "starting"),
    ];
    assert_eq!(check_open(&sessions, "s-1"), Ok(()));
    assert_eq!(check_open(&sessions, "s-3"), Ok(()));
    assert_eq!(check_open(&sessions, "s-2"), Err(AttachError::NoSession));
    assert_eq!(check_open(&sessions, "s-404"), Err(AttachError::NoSession));
    assert_eq!(check_open(&[], "s-1"), Err(AttachError::NoSession));
    assert_eq!(AttachError::NoSession.message(), "The session is not open.");
}

#[test]
fn message_ids() {
    let good = "12345678-1234-4abc-8def-1234567890ab";
    assert!(is_message_id(good));
    assert!(!is_message_id("12345678-1234-4ABC-8DEF-1234567890AB"));
    assert!(!is_message_id("12345678-1234-1abc-8def-1234567890ab"));
    assert!(!is_message_id(&format!("{{{good}}}")));
    assert!(!is_message_id(&good[..35]));
    assert!(!is_message_id(""));
}

#[test]
fn preview_is_a_data_url() {
    let store = AttachmentStore::default();
    let bytes = png(1, 1);
    let encoded = STANDARD.encode(&bytes);
    let att: Attachment = store.add_image(KEY, bytes.clone(), "pasted.png").unwrap();
    let url = att
        .preview_data_url
        .clone()
        .expect("an image has a preview");
    let data = url
        .strip_prefix("data:image/png;base64,")
        .unwrap_or_else(|| panic!("unexpected preview: {url}"));
    assert_eq!(STANDARD.decode(data).unwrap(), bytes);

    let dir = tempfile::tempdir().unwrap();
    let file = store
        .add_path(KEY, &write(dir.path(), "plain.txt", &text_bytes()))
        .unwrap();
    assert_eq!(file.preview_data_url, None);
    let folder = store.add_path(KEY, dir.path()).unwrap();
    assert_eq!(folder.kind, AttachmentKind::Folder);
    assert_eq!(folder.preview_data_url, None);

    let raw = format!("{bytes:?}");
    let raw = raw.trim_start_matches('[').trim_end_matches(']');
    let shown = format!("{att:?}");
    assert!(!shown.contains(&encoded), "{shown}");
    assert!(!shown.contains(raw), "{shown}");

    let taken = store.take(KEY, std::slice::from_ref(&att.id)).unwrap();
    assert!(
        matches!(&taken[0], Taken::Image { media_type: "image/png", data, .. } if *data == bytes),
        "{taken:?}"
    );
    let shown = format!("{taken:?}");
    assert!(!shown.contains(&encoded), "{shown}");
    assert!(!shown.contains(raw), "{shown}");
    assert!(!shown.contains("137, 80, 78, 71"), "{shown}");
}
