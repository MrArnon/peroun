use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use peroun_lib::editor::DiffSide;
use peroun_lib::editor::git::git_file_diff_side_with;
use peroun_lib::git_file_diff_with;
use serde_json::Value;

fn git_program() -> PathBuf {
    peroun_git::git_program(&peroun_paths::Env::current().path).expect("git not found")
}

fn git_out(repo: &Path, args: &[&str]) -> Vec<u8> {
    let out = Command::new(git_program())
        .arg("-C")
        .arg(repo)
        .args([
            "-c",
            "user.name=Fake Person",
            "-c",
            "user.email=fake@example.invalid",
            "-c",
            "commit.gpgsign=false",
            "-c",
            "core.autocrlf=false",
        ])
        .args(args)
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}");
    out.stdout
}

fn git(repo: &Path, args: &[&str]) {
    git_out(repo, args);
}

fn plain(path: PathBuf) -> PathBuf {
    let text = path.to_string_lossy().into_owned();
    text.strip_prefix(r"\\?\").map_or(path, PathBuf::from)
}

fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

fn lines(changed: &[(usize, &str)]) -> String {
    (1..=30)
        .map(|n| {
            changed
                .iter()
                .find(|(at, _)| *at == n)
                .map_or_else(|| format!("fake line {n}\n"), |(_, t)| format!("{t}\n"))
        })
        .collect()
}

// A repository whose `notes.txt` has two hunks not staged, lines 3 and 26 changed.
fn repo(base: &Path, name: &str, second: &str) -> PathBuf {
    let repo = base.join(name);
    fs::create_dir_all(&repo).unwrap();
    git(&repo, &["init", "-q", "-b", "main"]);
    fs::write(repo.join("notes.txt"), lines(&[])).unwrap();
    git(&repo, &["add", "notes.txt"]);
    git(&repo, &["commit", "-q", "-m", "first"]);
    fs::write(
        repo.join("notes.txt"),
        lines(&[(3, "fake line three, edited"), (26, second)]),
    )
    .unwrap();
    repo
}

fn ids(answer: Value) -> Vec<String> {
    answer["hunks"]
        .as_array()
        .unwrap_or_else(|| panic!("no hunks: {answer}"))
        .iter()
        .map(|h| {
            h["id"]
                .as_str()
                .unwrap_or_else(|| panic!("a hunk without an id: {h}"))
                .to_string()
        })
        .collect()
}

fn side_ids(repo: &Path, path: &str) -> Vec<String> {
    let known = vec![repo.to_path_buf()];
    let diff = git_file_diff_side_with(
        &text(repo),
        path,
        DiffSide::Unstaged,
        &known,
        &git_program(),
    )
    .expect("the side diff answers");
    ids(serde_json::to_value(diff).unwrap())
}

fn full_ids(repo: &Path, path: &str) -> Vec<String> {
    let known = vec![repo.to_path_buf()];
    let diff =
        git_file_diff_with(&text(repo), path, &known, &git_program()).expect("the diff answers");
    ids(serde_json::to_value(diff).unwrap())
}

const K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

fn sha256_hex(data: &[u8]) -> String {
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let mut msg = data.to_vec();
    let bits = (data.len() as u64).wrapping_mul(8);
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bits.to_be_bytes());
    for block in msg.chunks(64) {
        let mut w = [0u32; 64];
        for (i, word) in block.chunks(4).enumerate() {
            w[i] = u32::from_be_bytes([word[0], word[1], word[2], word[3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let mut v = h;
        for (k, wi) in K.iter().zip(w.iter()) {
            let s1 = v[4].rotate_right(6) ^ v[4].rotate_right(11) ^ v[4].rotate_right(25);
            let ch = (v[4] & v[5]) ^ (!v[4] & v[6]);
            let t1 = v[7]
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(*k)
                .wrapping_add(*wi);
            let s0 = v[0].rotate_right(2) ^ v[0].rotate_right(13) ^ v[0].rotate_right(22);
            let maj = (v[0] & v[1]) ^ (v[0] & v[2]) ^ (v[1] & v[2]);
            let t2 = s0.wrapping_add(maj);
            v = [
                t1.wrapping_add(t2),
                v[0],
                v[1],
                v[2],
                v[3].wrapping_add(t1),
                v[4],
                v[5],
                v[6],
            ];
        }
        for (a, b) in h.iter_mut().zip(v) {
            *a = a.wrapping_add(b);
        }
    }
    h.iter().map(|x| format!("{x:08x}")).collect()
}

#[test]
fn the_test_hash_is_sha256() {
    assert_eq!(
        sha256_hex(b""),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    assert_eq!(
        sha256_hex(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
}

// The spec's id: the first 16 hex of SHA-256 over the file header without its `index` line and
// one hunk's raw lines (its `@@` line, every line after it up to the next hunk, `\` lines
// included), each line with its newline, from git's diff with the flags that pin its prefixes.
fn expected_ids(repo: &Path, path: &str) -> Vec<String> {
    let raw = git_out(
        repo,
        &[
            "-c",
            "diff.noprefix=false",
            "-c",
            "diff.mnemonicPrefix=false",
            "diff",
            "--src-prefix=a/",
            "--dst-prefix=b/",
            "--no-relative",
            "--",
            path,
        ],
    );
    let mut header: Vec<u8> = Vec::new();
    let mut hunks: Vec<Vec<u8>> = Vec::new();
    for line in raw.split_inclusive(|b| *b == b'\n') {
        if line.starts_with(b"@@") {
            hunks.push(line.to_vec());
        } else if let Some(last) = hunks.last_mut() {
            last.extend_from_slice(line);
        } else if !line.starts_with(b"index ") {
            header.extend_from_slice(line);
        }
    }
    hunks
        .iter()
        .map(|h| {
            let mut bytes = header.clone();
            bytes.extend_from_slice(h);
            sha256_hex(&bytes)[..16].to_string()
        })
        .collect()
}

fn is_id(id: &str) -> bool {
    id.len() == 16
        && id
            .chars()
            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
}

#[test]
fn hunks_carry_an_id() {
    let tmp = tempfile::tempdir().unwrap();
    let base = plain(fs::canonicalize(tmp.path()).unwrap());
    let one = repo(&base, "fake-one", "fake line twenty-six, edited");
    let two = repo(&base, "fake-two", "fake line twenty-six, edited");
    let other = repo(&base, "fake-three", "fake line twenty-six, edited again");

    let side = side_ids(&one, "notes.txt");
    assert_eq!(side.len(), 2, "two hunks: {side:?}");
    assert!(side.iter().all(|id| is_id(id)), "{side:?}");
    assert_ne!(side[0], side[1], "different hunks, different ids");
    assert_eq!(side, expected_ids(&one, "notes.txt"), "the spec's bytes");
    assert_eq!(full_ids(&one, "notes.txt"), side, "both answers carry it");

    assert_eq!(side_ids(&two, "notes.txt"), side, "equal hunks, equal ids");
    let changed = side_ids(&other, "notes.txt");
    assert_eq!(
        changed[0], side[0],
        "the hunk that did not change keeps its id"
    );
    assert_ne!(changed[1], side[1], "one changed line changes the id");
    assert_eq!(full_ids(&other, "notes.txt"), changed);

    // Whatever the repository's own diff settings, the id stays the one checked.
    for (key, value) in [
        ("diff.noprefix", "true"),
        ("diff.mnemonicPrefix", "true"),
        ("diff.relative", "true"),
    ] {
        git(&two, &["config", key, value]);
    }
    assert_eq!(side_ids(&two, "notes.txt"), side, "with prefix settings");
    assert_eq!(full_ids(&two, "notes.txt"), side, "with prefix settings");
}
