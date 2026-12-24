use std::path::Path;

use peroun_cli::{Marketplace, SourceKind, parse_marketplace_list, source_kind};

fn fixture(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/cli")
        .join(name);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn market(name: &str, source: &str, kind: SourceKind) -> Marketplace {
    Marketplace {
        name: name.to_string(),
        source: source.to_string(),
        kind,
        plugins: None,
    }
}

#[test]
fn marketplace_fixture_parses() {
    let expected = vec![
        market("demo-market", "/home/demo/market", SourceKind::Directory),
        market(
            "demo-url-market",
            "https://market.example.invalid/marketplace.json",
            SourceKind::Url,
        ),
    ];

    let json = fixture("marketplace-list.json");
    let text = fixture("marketplace-list.txt");
    let from_json = parse_marketplace_list(&json);
    let from_text = parse_marketplace_list(&text);
    assert_eq!(from_json, expected);
    assert_eq!(from_text, expected);
    assert_eq!(from_json, from_text);

    assert_eq!(
        parse_marketplace_list(&text.replace('\n', "\r\n")),
        expected
    );
    assert_eq!(
        parse_marketplace_list(&format!("\n  {}", json.replace('\n', "\r\n"))),
        expected
    );
}

#[test]
fn marketplace_json_source_kinds() {
    let parsed = parse_marketplace_list(
        r#"[
          {"name": "gh-market", "source": "github", "repo": "owner/repo",
           "installLocation": "/home/demo/.config/agent/plugins/marketplaces/gh-market"},
          {"name": "git-market", "source": "git", "url": "https://git.example.invalid/a/b.git"},
          {"name": "file-market", "source": "file", "path": "/opt/m/marketplace.json"},
          {"name": "odd-market", "source": "something-new", "path": "/opt/market"}
        ]"#,
    );
    assert_eq!(
        parsed,
        vec![
            market("gh-market", "owner/repo", SourceKind::GitHub),
            market(
                "git-market",
                "https://git.example.invalid/a/b.git",
                SourceKind::Git
            ),
            market("file-market", "/opt/m/marketplace.json", SourceKind::File),
            market("odd-market", "/opt/market", source_kind("/opt/market")),
        ]
    );
    assert_eq!(parsed[3].kind, SourceKind::Directory);

    let shown = parse_marketplace_list(
        r#"[
          {"name": "all-three", "source": "github", "repo": "owner/repo",
           "url": "https://git.example.invalid/owner/repo.git", "path": "/opt/all-three"},
          {"name": "two", "source": "url", "url": "https://example.invalid/m.json",
           "path": "/opt/two"}
        ]"#,
    );
    assert_eq!(shown.len(), 2, "{shown:?}");
    assert_eq!(shown[0].name, "all-three");
    assert_eq!(shown[0].source, "owner/repo");
    assert_eq!(shown[1].name, "two");
    assert_eq!(shown[1].source, "https://example.invalid/m.json");
    assert!(shown.iter().all(|m| m.plugins.is_none()));
}

#[test]
fn marketplace_source_kinds() {
    let cases = [
        ("owner/repo", SourceKind::GitHub),
        ("owner/repo#v1", SourceKind::GitHub),
        ("my.org/my_repo-2#release-1.0", SourceKind::GitHub),
        ("https://git.example.invalid/a/b.git", SourceKind::Git),
        ("http://git.example.invalid/a/b", SourceKind::Git),
        ("ssh://git@host.example.invalid/a/b.git", SourceKind::Git),
        ("git@host:a/b.git", SourceKind::Git),
        ("https://example.invalid/m.json", SourceKind::Url),
        ("http://example.invalid/market/m.json", SourceKind::Url),
        ("./m", SourceKind::Directory),
        ("../m", SourceKind::Directory),
        ("/opt/m", SourceKind::Directory),
        ("~/m", SourceKind::Directory),
        ("C:\\m", SourceKind::Directory),
        ("C:/m", SourceKind::Directory),
        ("./m/marketplace.json", SourceKind::File),
        ("/opt/m/marketplace.json", SourceKind::File),
        ("~/m.json", SourceKind::File),
        ("C:\\m\\marketplace.json", SourceKind::File),
        ("hello world", SourceKind::Other),
        ("owner/repo/extra", SourceKind::Other),
        ("owner repo/x", SourceKind::Other),
        ("", SourceKind::Other),
    ];
    for (source, want) in cases {
        assert_eq!(source_kind(source), want, "{source:?}");
    }
}

#[test]
fn marketplace_garbage_lines_skipped() {
    let text = "Some banner from a newer version of the tool\n\
        Configured marketplaces:\n\
        \n\
        \x20   Source: Folder (/home/demo/orphan)\n\
        \n\
        \x20 \u{276f} good-one\n\
        \x20   Source: Folder (/home/demo/a)\n\
        \n\
        an unexpected line in the middle\n\
        \n\
        \x20 \u{276f} -bad\n\
        \x20   Source: Folder (/home/demo/bad)\n\
        \n\
        \x20 \u{276f} builtin-directory\n\
        \x20   Source: Built in (Demo Directory)\n\
        \n\
        \x20 \u{276f} good-two\n\
        \x20   Source: GitHub (owner/repo)\n\
        \n\
        \x20 \u{276f} good-three\n\
        \x20   Source: Git (https://git.example.invalid/a/b.git)\n\
        \n\
        \x20 \u{276f} good-four\n\
        \x20   Source: File (/home/demo/m/marketplace.json)\n\
        \n";
    assert_eq!(
        parse_marketplace_list(text),
        vec![
            market("good-one", "/home/demo/a", SourceKind::Directory),
            market("good-two", "owner/repo", SourceKind::GitHub),
            market(
                "good-three",
                "https://git.example.invalid/a/b.git",
                SourceKind::Git
            ),
            market(
                "good-four",
                "/home/demo/m/marketplace.json",
                SourceKind::File
            ),
        ]
    );
    assert!(parse_marketplace_list("").is_empty());
    assert!(parse_marketplace_list("Configured marketplaces:\n\n").is_empty());
}

struct Noise(u64);

impl Noise {
    fn step(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }

    fn below(&mut self, n: usize) -> usize {
        (self.step() % n as u64) as usize
    }
}

const PIECES: &[&str] = &[
    "[",
    "]",
    "{",
    "}",
    "\"",
    ":",
    ",",
    "null",
    "1e999",
    "\"name\":",
    "\"source\":",
    "\"path\":",
    "\"url\":",
    "\"repo\":",
    "\"directory\"",
    "\"github\"",
    "\"demo\"",
    "\"-bad\"",
    "[[[[[[[[[[[[[[[[",
    "\n",
    "\r\n",
    "\r",
    "\t",
    "  ",
    "Configured marketplaces:\n",
    "  \u{276f} ",
    "  \u{276f} demo\n",
    "    Source: ",
    "Folder (",
    "URL (",
    "GitHub (",
    "Built in (",
    "(",
    ")",
    "((",
    "))",
    "https://",
    "git@",
    "ssh://",
    "./",
    "~",
    "C:\\",
    "C:",
    "#",
    "/",
    ".json",
    "\u{1b}[",
    "\u{202e}",
    "é",
    "\u{0}",
];

fn noise_inputs(seed: u64, fixtures: &[String]) -> Vec<String> {
    let mut rng = Noise(seed);
    (0..1000)
        .map(|i| {
            let mut out = Vec::new();
            match i % 4 {
                0 => {
                    for _ in 0..rng.below(400) {
                        out.push(rng.step() as u8);
                    }
                }
                1 => {
                    for _ in 0..rng.below(80) {
                        if rng.below(5) == 0 {
                            out.push(rng.step() as u8);
                        } else {
                            out.extend_from_slice(PIECES[rng.below(PIECES.len())].as_bytes());
                        }
                    }
                }
                2 => {
                    let source = fixtures[rng.below(fixtures.len())].as_bytes();
                    out.extend_from_slice(&source[..rng.below(source.len() + 1)]);
                }
                _ => {
                    out = fixtures[rng.below(fixtures.len())].as_bytes().to_vec();
                    for _ in 0..1 + rng.below(12) {
                        let at = rng.below(out.len() + 1);
                        let piece = PIECES[rng.below(PIECES.len())].as_bytes();
                        let cut = (at + rng.below(4)).min(out.len());
                        let _removed: Vec<u8> =
                            out.splice(at..cut, piece.iter().copied()).collect();
                    }
                }
            }
            String::from_utf8_lossy(&out).into_owned()
        })
        .collect()
}

#[test]
fn never_panics_on_noise() {
    let fixtures = [
        fixture("marketplace-list.json"),
        fixture("marketplace-list.txt"),
    ];
    let inputs = noise_inputs(0x5851_f42d_4c95_7f2d, &fixtures);
    assert_eq!(inputs.len(), 1000);
    assert_eq!(inputs, noise_inputs(0x5851_f42d_4c95_7f2d, &fixtures));

    for input in &inputs {
        for m in parse_marketplace_list(input) {
            assert!(m.source.len() <= 2051, "{}", m.source.len());
            assert!(!m.source.contains('\n') && !m.source.contains('\u{1b}'));
            assert_eq!(m.plugins, None);
        }
        let _ = source_kind(input);
        for line in input.lines() {
            let _ = source_kind(line);
        }
    }
}
