use std::fs;
use std::io::Write;

use simargl_index::{ReadResult, read_new_lines};

fn lines(items: &[&[u8]]) -> Vec<Vec<u8>> {
    items.iter().map(|l| l.to_vec()).collect()
}

#[test]
fn reads_complete_lines() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("log.jsonl");
    fs::write(&path, b"alpha\nbeta\r\n\ngamma\n").unwrap();

    let result = read_new_lines(&path, 0).unwrap();

    assert_eq!(
        result,
        ReadResult {
            lines: lines(&[b"alpha", b"beta\r", b"", b"gamma"]),
            new_offset: 19,
            reset: false,
        }
    );
}

#[test]
fn partial_last_line_not_consumed() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("log.jsonl");
    fs::write(&path, b"one\ntwo").unwrap();

    let result = read_new_lines(&path, 0).unwrap();

    assert_eq!(result.lines, lines(&[b"one"]));
    assert_eq!(result.new_offset, 4);
    assert!(!result.reset);

    let only_partial = dir.path().join("partial.jsonl");
    fs::write(&only_partial, b"no newline yet").unwrap();
    let result = read_new_lines(&only_partial, 0).unwrap();
    assert!(result.lines.is_empty());
    assert_eq!(result.new_offset, 0);
    assert!(!result.reset);
}

#[test]
fn second_read_returns_only_appended() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("log.jsonl");
    fs::write(&path, b"first\nsecond\n").unwrap();

    let first = read_new_lines(&path, 0).unwrap();
    assert_eq!(first.lines, lines(&[b"first", b"second"]));
    assert_eq!(first.new_offset, 13);

    let mut file = fs::OpenOptions::new().append(true).open(&path).unwrap();
    file.write_all(b"third\nfou").unwrap();
    drop(file);

    let second = read_new_lines(&path, first.new_offset).unwrap();
    assert_eq!(
        second,
        ReadResult {
            lines: lines(&[b"third"]),
            new_offset: 19,
            reset: false,
        }
    );

    let mut file = fs::OpenOptions::new().append(true).open(&path).unwrap();
    file.write_all(b"rth\n").unwrap();
    drop(file);

    let third = read_new_lines(&path, second.new_offset).unwrap();
    assert_eq!(third.lines, lines(&[b"fourth"]));
    assert_eq!(third.new_offset, 26);

    let idle = read_new_lines(&path, third.new_offset).unwrap();
    assert!(idle.lines.is_empty());
    assert_eq!(idle.new_offset, 26);
    assert!(!idle.reset);
}

#[test]
fn truncated_file_resets() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("log.jsonl");
    fs::write(&path, b"a long first generation of content\nmore\n").unwrap();
    let before = read_new_lines(&path, 0).unwrap();
    assert_eq!(before.new_offset, 40);

    fs::write(&path, b"new1\nnew2\n").unwrap();

    let result = read_new_lines(&path, before.new_offset).unwrap();

    assert_eq!(
        result,
        ReadResult {
            lines: lines(&[b"new1", b"new2"]),
            new_offset: 10,
            reset: true,
        }
    );

    fs::write(&path, b"tiny").unwrap();
    let result = read_new_lines(&path, 10).unwrap();
    assert!(result.reset);
    assert!(result.lines.is_empty());
    assert_eq!(result.new_offset, 0);
}

#[test]
fn twenty_mb_single_line() {
    const SIZE: usize = 20 * 1024 * 1024;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("big.jsonl");
    let mut content: Vec<u8> = (0..SIZE).map(|i| b'a' + (i % 26) as u8).collect();
    let expected = content.clone();
    content.push(b'\n');
    fs::write(&path, &content).unwrap();

    let result = read_new_lines(&path, 0).unwrap();

    assert_eq!(result.lines.len(), 1);
    assert_eq!(result.lines[0].len(), SIZE);
    assert!(result.lines[0] == expected);
    assert_eq!(result.new_offset, SIZE as u64 + 1);
    assert!(!result.reset);
}

#[test]
fn empty_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("empty.jsonl");
    fs::write(&path, b"").unwrap();

    let result = read_new_lines(&path, 0).unwrap();

    assert_eq!(
        result,
        ReadResult {
            lines: Vec::new(),
            new_offset: 0,
            reset: false,
        }
    );
}
