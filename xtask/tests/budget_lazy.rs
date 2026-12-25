use std::fs;

use tempfile::TempDir;
use xtask::budget::{check_lazy, measure};

const BUDGETS: [(&str, u32); 2] = [("ExtensionsView", 30), ("xterm", 70)];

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

fn index(extra_script: Option<&str>) -> String {
    let extra = extra_script
        .map(|src| format!("<script type=\"module\" src=\"/assets/{src}\"></script>\n"))
        .unwrap_or_default();
    format!(
        "<!doctype html>\n<html><head>\n\
         <link rel=\"stylesheet\" href=\"/assets/index-abc.css\">\n\
         <script type=\"module\" src=\"/assets/index-abc.js\"></script>\n\
         {extra}</head><body><div id=\"root\"></div></body></html>\n"
    )
}

fn dist(lazy: &[(&str, Vec<u8>)], initial: Option<&str>) -> TempDir {
    let dir = TempDir::new().unwrap();
    let assets = dir.path().join("assets");
    fs::create_dir_all(&assets).unwrap();
    fs::write(dir.path().join("index.html"), index(initial)).unwrap();
    fs::write(assets.join("index-abc.js"), noise(8 * 1024, 1)).unwrap();
    fs::write(assets.join("index-abc.css"), noise(1024, 2)).unwrap();
    fs::write(assets.join("xterm-x.js"), noise(64 * 1024, 3)).unwrap();
    for (name, bytes) in lazy {
        fs::write(assets.join(name), bytes).unwrap();
    }
    dir
}

#[test]
fn lazy_chunk_budget_enforced() {
    let over = dist(&[("ExtensionsView-a1.js", noise(31 * 1024, 4))], None);
    let chunks = measure(over.path()).unwrap();
    let err = check_lazy(&chunks, &BUDGETS).unwrap_err();
    assert!(err.contains("ExtensionsView"), "{err}");
    assert!(err.contains("over its 30 KB budget"), "{err}");
    assert!(!err.contains("not found"), "{err}");
    assert!(!err.contains("must load lazily"), "{err}");

    let under = dist(&[("ExtensionsView-a1.js", noise(29 * 1024, 5))], None);
    let chunks = measure(under.path()).unwrap();
    assert!(check_lazy(&chunks, &BUDGETS).is_ok());

    let small_text = dist(&[("ExtensionsView-b2.js", vec![b'a'; 200 * 1024])], None);
    let chunks = measure(small_text.path()).unwrap();
    assert!(check_lazy(&chunks, &BUDGETS).is_ok());
}

#[test]
fn missing_lazy_chunk_is_reported_not_built() {
    let none = dist(&[], None);
    let chunks = measure(none.path()).unwrap();
    let report = check_lazy(&chunks, &BUDGETS).unwrap();
    assert!(
        report.iter().any(|l| l == "ExtensionsView: not built"),
        "{report:?}"
    );

    let near_misses = dist(
        &[
            ("ExtensionsView-a1.css", noise(1024, 6)),
            ("ExtensionsViewer-a1.js", noise(1024, 7)),
            ("MyExtensionsView-a1.js", noise(1024, 8)),
        ],
        None,
    );
    let chunks = measure(near_misses.path()).unwrap();
    let err = check_lazy(&chunks, &BUDGETS).unwrap_err();
    assert!(
        err.contains("ExtensionsViewer-a1.js: lazy chunk without a budget"),
        "{err}"
    );
    assert!(
        err.contains("MyExtensionsView-a1.js: lazy chunk without a budget"),
        "{err}"
    );
    assert!(!err.contains("over its"), "{err}");
}

#[test]
fn initial_lazy_chunk_fails() {
    let dir = dist(
        &[("ExtensionsView-a1.js", noise(4 * 1024, 10))],
        Some("ExtensionsView-a1.js"),
    );
    let chunks = measure(dir.path()).unwrap();
    let err = check_lazy(&chunks, &BUDGETS).unwrap_err();
    assert!(err.contains("ExtensionsView must load lazily"), "{err}");
}
