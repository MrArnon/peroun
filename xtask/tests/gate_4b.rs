use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;
use xtask::bundle::app_tree_has_no_parquet as tree_check;
use xtask::check::{check_markers, nextest_invocations};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn read(rel: &str) -> String {
    fs::read_to_string(root().join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

const CLEAN_TREE: &str = "\
peroun v0.12.0 (/fake/app/src-tauri)
├── peroun-reader-protocol v0.12.0 (/fake/crates/peroun-reader-protocol)
│   ├── base64 feature \"default\"
│   │   └── base64 v0.22.1
│   └── peroun-tables feature \"default\"
│       └── peroun-tables v0.12.0 (/fake/crates/peroun-tables)
│           └── calamine feature \"dates\"
│               └── calamine v0.41.0
├── peroun-tables feature \"default\" (*)
└── serde feature \"derive\"
    └── serde v1.0.228
";

#[test]
fn app_tree_has_no_parquet() {
    assert_eq!(tree_check(CLEAN_TREE), Ok(()));
    let tainted = [
        "│   └── peroun-reader v0.12.0 (/fake/crates/peroun-reader)\n",
        "│       ├── parquet v57.3.3\n",
        "│       ├── parquet feature \"snap\"\n",
        "├── peroun-tables feature \"parquet\"\n",
        "├── peroun-tables feature \"reader\"\n",
    ];
    for line in tainted {
        let tree = format!("{CLEAN_TREE}{line}");
        assert!(tree_check(&tree).is_err(), "{line}");
    }

    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let out = Command::new(cargo)
        .args(["tree", "-p", "peroun", "-e", "features", "--locked"])
        .current_dir(root())
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let tree = String::from_utf8(out.stdout).unwrap();
    assert!(
        tree.contains("peroun-reader-protocol v"),
        "the app uses the protocol crate"
    );
    assert_eq!(tree_check(&tree), Ok(()), "{tree}");

    let release: Value =
        serde_json::from_str(&read("app/src-tauri/tauri.release.conf.json")).unwrap();
    let bins: Vec<&str> = release["bundle"]["externalBin"]
        .as_array()
        .expect("externalBin is a list")
        .iter()
        .filter_map(Value::as_str)
        .collect();
    assert!(
        bins.contains(&"../../target/bundle-prep/peroun-reader"),
        "{bins:?}"
    );
    let dev: Value = serde_json::from_str(&read("app/src-tauri/tauri.conf.json")).unwrap();
    assert!(
        dev["bundle"].get("externalBin").is_none(),
        "only the release names the reader"
    );
}

fn texts(runs: &[Vec<String>], at: usize) -> &[String] {
    runs.get(at).map(Vec::as_slice).unwrap_or_default()
}

fn has_pair(args: &[String], a: &str, b: &str) -> bool {
    args.windows(2).any(|w| w[0] == a && w[1] == b)
}

#[test]
fn gate_runs_parquet_off_and_parquet_tests() {
    let runs: Vec<Vec<String>> = nextest_invocations()
        .iter()
        .map(|run| run.iter().map(|a| a.to_string()).collect())
        .collect();
    assert_eq!(runs.len(), 2, "{runs:?}");
    let (first, second) = (texts(&runs, 0), texts(&runs, 1));
    for args in [first, second] {
        assert!(has_pair(args, "nextest", "run"), "{args:?}");
        assert!(args.iter().any(|a| a == "--locked"), "{args:?}");
    }
    assert!(first.iter().any(|a| a == "--workspace"), "{first:?}");
    assert!(has_pair(first, "--exclude", "peroun-reader"), "{first:?}");
    assert!(!second.iter().any(|a| a == "--workspace"), "{second:?}");
    assert!(has_pair(second, "-p", "peroun-reader"), "{second:?}");
    assert!(has_pair(second, "-p", "peroun-tables"), "{second:?}");

    let first_list = "peroun-tables::parquet_off:\n    parquet_reading_is_off\n\
        peroun-config::limits:\n    fake_limit_holds\n";
    let second_list = "peroun-tables::parquet:\n    parquet_schema_and_rows\n\
        peroun-reader::stubs_a:\n    fake_stub_answers\n";
    assert_eq!(check_markers(first_list, second_list), Ok(()));
    let no_off = "peroun-tables::parquet_bombs:\n    fake_bomb\nperoun-tables::csv:\n    fake\n";
    assert!(
        check_markers(no_off, second_list).is_err(),
        "the first lacks parquet_off"
    );
    let no_parquet = "peroun-tables::csv:\n    fake_csv\nperoun-reader::stubs_a:\n    fake\n";
    assert!(
        check_markers(first_list, no_parquet).is_err(),
        "the second lacks a parquet test"
    );
    assert!(check_markers("", "").is_err());

    let check = read("xtask/src/check.rs") + &read("xtask/src/llvm_cov.rs");
    for needle in [
        "nextest_invocations",
        "check_markers",
        "\"list\"",
        "--no-report",
        "summary-only",
        "PEROUN_READER",
        "PEROUN_FAKE_QUERY_TOOL",
        "fake-query-tool",
    ] {
        assert!(check.contains(needle), "check.rs names {needle}");
    }
}

const RUST_TESTS: [&str; 9] = [
    "app/src-tauri/tests",
    "crates/peroun-reader/tests",
    "crates/peroun-reader-protocol/tests",
    "crates/peroun-tables/tests",
    "crates/peroun-docs/tests",
    "crates/peroun-git/tests",
    "crates/peroun-winproc/tests",
    "crates/peroun-test-tools/fakes",
    "app/ui/tests/interfaces-4b",
];

// The follow-up's own test files: the folders that are wholly its, and its named files elsewhere.
fn follow_up_file(rel: &str) -> bool {
    let name = rel.rsplit('/').next().unwrap_or(rel);
    let stem = name.split('.').next().unwrap_or(name);
    rel.starts_with("crates/peroun-reader/")
        || rel.starts_with("crates/peroun-reader-protocol/")
        || rel.starts_with("crates/peroun-test-tools/")
        || rel.starts_with("app/ui/tests/interfaces-4b/")
        || [
            "interfaces_4b",
            "stubs_4b_b",
            "stubs_4b_c",
            "stubs_4b_k",
            "stubs_4b_l",
            "stubs_b",
            "stubs_d",
            "viewer_isolated",
            "viewer_filter",
            "viewer_query",
            "follow_up_end_to_end",
            "filter",
            "memory_table",
            "prescan",
            "isolated",
            "parquet_handle",
            "job_memory",
            "hunks",
            "layout",
            "widgets",
            "ansi",
        ]
        .contains(&stem)
}

fn files_under(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            files_under(&path, out);
        } else if path
            .extension()
            .is_some_and(|e| ["rs", "ts", "tsx", "mjs"].contains(&e.to_str().unwrap_or("")))
        {
            out.push(path);
        }
    }
}

#[test]
fn follow_up_tests_use_their_own_home() {
    // Built from pieces, so this file does not match itself.
    let join = |parts: &[&str]| parts.concat();
    let banned = [
        join(&["home", "_dir("]),
        join(&["var(\"", "HOME\")"]),
        join(&["var_os(\"", "HOME\")"]),
        join(&["var(\"", "USERPROFILE\")"]),
        join(&["os.", "homedir"]),
        join(&["process.env.", "HOME"]),
        join(&["/Users", "/"]),
        join(&["C:\\\\", "Users"]),
        join(&["CARGO_BIN_EXE_", "peroun\""]),
        join(&["target/debug/", "peroun\""]),
        join(&["target/release/", "peroun\""]),
        join(&["Command::new(\"", "duckdb\")"]),
    ];
    let real_tool = join(&["PEROUN_", "QUERY_TOOL\""]);
    let mut files = Vec::new();
    for dir in RUST_TESTS {
        files_under(&root().join(dir), &mut files);
    }
    let mut seen = 0;
    for path in files {
        let rel = path
            .strip_prefix(root())
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        if !follow_up_file(&rel) || rel == "xtask/tests/gate_4b.rs" {
            continue;
        }
        seen += 1;
        let text = fs::read_to_string(&path).unwrap();
        for pattern in &banned {
            assert!(!text.contains(pattern.as_str()), "{rel} holds {pattern}");
        }
        if text.contains(real_tool.as_str()) {
            assert!(
                text.contains("#[ignore"),
                "{rel} runs the real query tool outside an ignored test"
            );
        }
    }
    assert!(seen >= 10, "{seen} follow-up test files found");

    let check = read("xtask/src/check.rs");
    assert!(
        check.contains("test_home"),
        "the gate gives every test run its own home"
    );
}
