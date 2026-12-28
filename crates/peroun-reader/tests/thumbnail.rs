use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc;
use std::time::Duration;

use base64::Engine as _;
use peroun_reader::thumbnail::answer;
use peroun_reader_protocol::limits::{PREVIEW_MAX_BYTES, PREVIEW_SIDE};

const NO_PREVIEW: &str = "The system has no preview for this file";
const PNG_SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];

static NEXT: AtomicU32 = AtomicU32::new(0);

struct Scratch(PathBuf);

impl Scratch {
    fn new(tag: &str) -> Scratch {
        let n = NEXT.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!(
            "peroun-thumbnail-test-{}-{n}-{tag}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Scratch(real(&dir))
    }

    fn path(&self) -> &Path {
        &self.0
    }

    fn file(&self, name: &str, bytes: &[u8]) -> PathBuf {
        let path = self.0.join(name);
        fs::write(&path, bytes).unwrap();
        path
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

// The canonical path as a host grant holds it, without the verbatim prefix on Windows.
fn real(path: &Path) -> PathBuf {
    let canonical = fs::canonicalize(path).unwrap();
    if cfg!(windows) {
        let text = canonical.to_string_lossy().into_owned();
        if let Some(rest) = text.strip_prefix(r"\\?\")
            && rest.as_bytes().get(1) == Some(&b':')
        {
            return PathBuf::from(rest);
        }
    }
    canonical
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc ^= u32::from(b);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

fn adler32(data: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for &byte in data {
        a = (a + u32::from(byte)) % 65_521;
        b = (b + a) % 65_521;
    }
    (b << 16) | a
}

fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    let mut body = kind.to_vec();
    body.extend_from_slice(data);
    out.extend_from_slice(&body);
    out.extend_from_slice(&crc32(&body).to_be_bytes());
}

// A grey 8-bit PNG with stored (uncompressed) deflate blocks.
fn synthetic_png(width: u32, height: u32) -> Vec<u8> {
    let mut raw = Vec::with_capacity(((width + 1) * height) as usize);
    for y in 0..height {
        raw.push(0);
        for x in 0..width {
            raw.push(((x ^ y) & 0xff) as u8);
        }
    }
    let mut zlib = vec![0x78, 0x01];
    let blocks: Vec<&[u8]> = raw.chunks(65_535).collect();
    for (i, block) in blocks.iter().enumerate() {
        zlib.push(u8::from(i + 1 == blocks.len()));
        let len = block.len() as u16;
        zlib.extend_from_slice(&len.to_le_bytes());
        zlib.extend_from_slice(&(!len).to_le_bytes());
        zlib.extend_from_slice(block);
    }
    zlib.extend_from_slice(&adler32(&raw).to_be_bytes());

    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&width.to_be_bytes());
    ihdr.extend_from_slice(&height.to_be_bytes());
    ihdr.extend_from_slice(&[8, 0, 0, 0, 0]);

    let mut out = PNG_SIGNATURE.to_vec();
    chunk(&mut out, b"IHDR", &ihdr);
    chunk(&mut out, b"IDAT", &zlib);
    chunk(&mut out, b"IEND", &[]);
    out
}

#[cfg_attr(not(windows), allow(dead_code))]
fn png_size(bytes: &[u8]) -> (u32, u32) {
    assert!(
        bytes.len() > 24,
        "too short for a PNG: {} bytes",
        bytes.len()
    );
    assert_eq!(bytes[..8], PNG_SIGNATURE, "not a PNG");
    assert_eq!(&bytes[12..16], b"IHDR", "the first chunk is not IHDR");
    let width = u32::from_be_bytes(bytes[16..20].try_into().unwrap());
    let height = u32::from_be_bytes(bytes[20..24].try_into().unwrap());
    (width, height)
}

#[cfg_attr(not(windows), allow(dead_code))]
fn assert_fits(bytes: &[u8], what: &str) {
    let (width, height) = png_size(bytes);
    assert!(width > 0 && height > 0, "{what}: an empty image");
    assert!(
        width.max(height) <= 1024,
        "{what}: {width}x{height} is over 1,024 px on its longer side"
    );
}

// One `thumbnail` request to the built reader; its `ok` PNG or its `err` line.
fn reader_thumbnail(
    path: &Path,
    root: &Path,
    side: u32,
    limits: Option<&str>,
) -> Result<Vec<u8>, String> {
    let mut command = Command::new(env!("CARGO_BIN_EXE_peroun-reader"));
    command
        .arg("--serve")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    match limits {
        Some(value) => command.env("PEROUN_READER_LIMITS", value),
        None => command.env_remove("PEROUN_READER_LIMITS"),
    };
    let mut child = command.spawn().unwrap();
    let request = serde_json::json!({
        "id": 7, "op": "thumbnail", "path": path, "root": root, "side": side,
    });
    let mut stdin = child.stdin.take().unwrap();
    writeln!(stdin, "{request}").unwrap();
    drop(stdin);

    let stdout = child.stdout.take().unwrap();
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut line = String::new();
        let _ = BufReader::new(stdout).read_line(&mut line);
        let _ = tx.send(line);
    });
    let line = match rx.recv_timeout(Duration::from_secs(60)) {
        Ok(line) => line,
        Err(_) => {
            let _ = child.kill();
            panic!("the reader gave no answer within 60 s");
        }
    };
    let _ = child.wait();

    let answer: serde_json::Value =
        serde_json::from_str(line.trim_end()).unwrap_or_else(|e| panic!("{e}: {line:?}"));
    assert_eq!(answer["id"], 7, "{answer}");
    if let Some(err) = answer.get("err") {
        return Err(err.as_str().expect("err is a line").to_string());
    }
    let png = answer["ok"]["png"].as_str().expect("ok holds png");
    Ok(base64::engine::general_purpose::STANDARD
        .decode(png)
        .unwrap())
}

#[cfg(windows)]
#[test]
fn windows_preview_runs_in_the_reader() {
    let dir = Scratch::new("runs");
    let png = dir.file("alpha.png", &synthetic_png(1600, 800));

    let shown = reader_thumbnail(&png, dir.path(), PREVIEW_SIDE, None)
        .unwrap_or_else(|e| panic!("the reader drew no PNG preview: {e}"));
    assert_fits(&shown, "the reader's PNG preview");
    let direct = answer(&png, dir.path(), PREVIEW_SIDE, PREVIEW_MAX_BYTES)
        .unwrap_or_else(|e| panic!("thumbnail::answer drew no PNG preview: {e}"));
    assert_fits(&direct, "thumbnail::answer's PNG preview");

    let text = dir.file(
        "notes.txt",
        b"fake text for the system preview\r\nsecond line\r\n",
    );
    match reader_thumbnail(&text, dir.path(), PREVIEW_SIDE, None) {
        Ok(bytes) => {
            assert_fits(&bytes, "the text file's preview");
            let (width, height) = png_size(&bytes);
            println!("text file: a PNG preview of {width}x{height}");
        }
        Err(line) => {
            assert_eq!(line, NO_PREVIEW);
            println!("text file: the no-preview line");
        }
    }
}

#[cfg(windows)]
#[test]
fn cloud_files_get_no_preview() {
    use std::os::windows::fs::{MetadataExt, OpenOptionsExt};

    const OFFLINE: u32 = 0x1000;
    let dir = Scratch::new("cloud");
    let path = dir.path().join("cloud.png");
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .attributes(OFFLINE)
        .open(&path)
        .unwrap();
    file.write_all(&synthetic_png(64, 64)).unwrap();
    drop(file);
    let offline = |p: &Path| fs::metadata(p).unwrap().file_attributes() & OFFLINE != 0;
    if !offline(&path) {
        let _ = Command::new("attrib").arg("+O").arg(&path).status();
    }
    if !offline(&path) {
        println!("skipped: this runner does not keep FILE_ATTRIBUTE_OFFLINE on a file");
        return;
    }

    assert_eq!(
        answer(&path, dir.path(), PREVIEW_SIDE, PREVIEW_MAX_BYTES),
        Err(NO_PREVIEW.to_string())
    );
    assert_eq!(
        reader_thumbnail(&path, dir.path(), PREVIEW_SIDE, None),
        Err(NO_PREVIEW.to_string())
    );
    assert!(offline(&path), "the preview changed the file's attributes");
}

#[test]
fn preview_bounds_hold() {
    assert_eq!(PREVIEW_SIDE, 1024);
    assert_eq!(PREVIEW_MAX_BYTES, 16 * 1024 * 1024);

    #[cfg(windows)]
    {
        let dir = Scratch::new("bounds");
        let png = dir.file("wide.png", &synthetic_png(1600, 800));

        let capped = answer(&png, dir.path(), 4 * PREVIEW_SIDE, PREVIEW_MAX_BYTES)
            .unwrap_or_else(|e| panic!("no preview with a large side: {e}"));
        assert_fits(&capped, "thumbnail::answer with side 4,096");
        let capped = reader_thumbnail(&png, dir.path(), 4 * PREVIEW_SIDE, None)
            .unwrap_or_else(|e| panic!("the reader drew no preview with a large side: {e}"));
        assert_fits(&capped, "the reader with side 4,096");

        assert!(
            answer(&png, dir.path(), PREVIEW_SIDE, 16).is_err(),
            "a PNG over max_bytes was answered"
        );
        let refused = reader_thumbnail(
            &png,
            dir.path(),
            PREVIEW_SIDE,
            Some(r#"{"previewBytes": 16}"#),
        );
        assert!(refused.is_err(), "a PNG over previewBytes was answered");
    }
}

#[test]
fn no_handler_says_so() {
    #[cfg(not(windows))]
    {
        let dir = Scratch::new("elsewhere");
        let png = dir.file("alpha.png", &synthetic_png(32, 16));
        let text = dir.file("notes.txt", b"fake text\n");
        for path in [&png, &text] {
            assert_eq!(
                answer(path, dir.path(), PREVIEW_SIDE, PREVIEW_MAX_BYTES),
                Err(NO_PREVIEW.to_string()),
                "{}",
                path.display()
            );
            assert_eq!(
                reader_thumbnail(path, dir.path(), PREVIEW_SIDE, None),
                Err(NO_PREVIEW.to_string()),
                "{}",
                path.display()
            );
        }
    }

    #[cfg(windows)]
    {
        let dir = Scratch::new("no-handler");
        let blank = dir.file("blank.fake-peroun-type", b"");
        match answer(&blank, dir.path(), PREVIEW_SIDE, PREVIEW_MAX_BYTES) {
            Ok(bytes) => {
                assert_fits(&bytes, "an empty file of an unknown type");
                println!("unknown type: the shell drew a generic image");
            }
            Err(line) => assert_eq!(line, NO_PREVIEW),
        }
    }
}
