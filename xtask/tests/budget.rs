use std::fs;
use std::path::Path;

use tempfile::TempDir;
use xtask::budget::{Chunk, check, measure};

const INDEX: &str = r#"<!doctype html>
<html><head>
<link rel="stylesheet" href="/assets/index-abc.css">
<script type="module" src="/assets/index-abc.js"></script>
</head><body><div id="root"></div></body></html>
"#;

fn noise(len: usize, seed: u64) -> Vec<u8> {
    let mut state = seed;
    (0..len)
        .map(|_| {
            state = state
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (state >> 33) as u8
        })
        .collect()
}

fn dist(js: &[u8], css: &[u8], lazy: &[u8]) -> TempDir {
    let dir = TempDir::new().unwrap();
    let assets = dir.path().join("assets");
    fs::create_dir_all(&assets).unwrap();
    fs::write(dir.path().join("index.html"), INDEX).unwrap();
    fs::write(assets.join("index-abc.js"), js).unwrap();
    fs::write(assets.join("index-abc.css"), css).unwrap();
    fs::write(assets.join("xterm-x.js"), lazy).unwrap();
    dir
}

fn find<'a>(chunks: &'a [Chunk], name: &str) -> &'a Chunk {
    chunks
        .iter()
        .find(|c| Path::new(&c.path).file_name().is_some_and(|n| n == name))
        .unwrap_or_else(|| panic!("{name} not among {chunks:?}"))
}

#[test]
fn measure_marks_initial_chunks() {
    let dir = dist(&noise(4096, 1), &noise(2048, 2), &noise(8192, 3));
    let chunks = measure(dir.path()).unwrap();
    assert!(find(&chunks, "index-abc.js").initial);
    assert!(find(&chunks, "index-abc.css").initial);
    assert!(!find(&chunks, "xterm-x.js").initial);
    let js = find(&chunks, "index-abc.js").gzip_bytes;
    assert!(
        (4000..=4400).contains(&js),
        "gzip of noise stays near its size: {js}"
    );
    let zeros = dist(&vec![b'a'; 100_000], b"a{}", b"x");
    let packed = measure(zeros.path()).unwrap();
    assert!(find(&packed, "index-abc.js").gzip_bytes < 1000);
}

#[test]
fn check_names_chunk_over_budget() {
    let big_js = noise(200 * 1024, 7);
    let big_css = noise(30 * 1024, 8);
    let dir = dist(&big_js, &big_css, &noise(1024, 9));
    let chunks = measure(dir.path()).unwrap();
    let err = check(&chunks, 170, 20).unwrap_err();
    assert!(err.contains("index-abc.js"), "{err}");
    assert!(err.contains("index-abc.css"), "{err}");
    assert!(!err.contains("xterm-x.js"), "{err}");

    let ok = dist(&noise(100 * 1024, 4), &noise(10 * 1024, 5), &noise(1024, 6));
    let chunks = measure(ok.path()).unwrap();
    check(&chunks, 170, 20).unwrap();
}

#[test]
fn lazy_chunks_not_counted() {
    let dir = dist(
        &noise(10 * 1024, 10),
        &noise(2 * 1024, 11),
        &noise(500 * 1024, 12),
    );
    let chunks = measure(dir.path()).unwrap();
    assert!(find(&chunks, "xterm-x.js").gzip_bytes > 400 * 1024);
    check(&chunks, 170, 20).unwrap();
}
