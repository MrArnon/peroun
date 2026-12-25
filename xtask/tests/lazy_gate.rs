use std::fs;
use std::path::Path;

use tempfile::TempDir;
use xtask::budget::{Chunk, check_lazy, lazy_budgets, measure};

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

// Only the initial files, so every lazy file is one the test adds.
fn dist(lazy: &[(&str, Vec<u8>)], initial: Option<&str>) -> TempDir {
    let dir = TempDir::new().unwrap();
    let assets = dir.path().join("assets");
    fs::create_dir_all(&assets).unwrap();
    fs::write(dir.path().join("index.html"), index(initial)).unwrap();
    fs::write(assets.join("index-abc.js"), noise(8 * 1024, 1)).unwrap();
    fs::write(assets.join("index-abc.css"), noise(1024, 2)).unwrap();
    for (name, bytes) in lazy {
        let path = assets.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }
    dir
}

fn find<'a>(chunks: &'a [Chunk], name: &str) -> &'a Chunk {
    chunks
        .iter()
        .find(|c| Path::new(&c.path).file_name().is_some_and(|n| n == name))
        .unwrap_or_else(|| panic!("{name} not among {chunks:?}"))
}

#[test]
fn mjs_chunks_are_measured() {
    let worker = "pdf.worker.min-abc.mjs";
    let small = dist(&[(worker, noise(4 * 1024, 3))], None);
    let chunks = measure(small.path()).unwrap();
    let chunk = find(&chunks, worker);
    assert!(!chunk.initial);
    assert!(chunk.gzip_bytes >= 4 * 1024, "{chunk:?}");
    assert!(check_lazy(&chunks, &[("pdf.worker.min", 8)]).is_ok());

    let big = dist(&[(worker, noise(12 * 1024, 4))], None);
    let chunks = measure(big.path()).unwrap();
    let err = check_lazy(&chunks, &[("pdf.worker.min", 8)]).unwrap_err();
    assert!(err.contains("pdf.worker.min"), "{err}");
    assert!(err.contains("over its 8 KB budget"), "{err}");
    assert!(!err.contains("without a budget"), "{err}");
}

#[test]
fn unbudgeted_lazy_chunks_fail() {
    let lazy = dist(&[("extra-abc.js", noise(1024, 5))], None);
    let chunks = measure(lazy.path()).unwrap();
    let err = check_lazy(&chunks, &[("alpha", 4)]).unwrap_err();
    assert!(err.contains("lazy chunk without a budget"), "{err}");
    assert!(err.contains("extra-abc.js"), "{err}");

    let mjs = dist(&[("extra-abc.mjs", noise(1024, 6))], None);
    let chunks = measure(mjs.path()).unwrap();
    let err = check_lazy(&chunks, &[]).unwrap_err();
    assert!(
        err.contains("extra-abc.mjs: lazy chunk without a budget"),
        "{err}"
    );

    let initial = dist(&[("extra-abc.js", noise(1024, 7))], Some("extra-abc.js"));
    let chunks = measure(initial.path()).unwrap();
    assert!(find(&chunks, "extra-abc.js").initial);
    assert!(check_lazy(&chunks, &[]).is_ok());
}

#[test]
fn exact_names_match_their_budget() {
    let decoder = "pdf-decoders/jbig2_nowasm_fallback.js";
    let budget = [("jbig2_nowasm_fallback", 8)];

    let fits = dist(&[(decoder, noise(4 * 1024, 8))], None);
    let chunks = measure(fits.path()).unwrap();
    assert!(!find(&chunks, "jbig2_nowasm_fallback.js").initial);
    assert!(check_lazy(&chunks, &budget).is_ok());

    let over = dist(&[(decoder, noise(12 * 1024, 9))], None);
    let chunks = measure(over.path()).unwrap();
    let err = check_lazy(&chunks, &budget).unwrap_err();
    assert!(err.contains("jbig2_nowasm_fallback"), "{err}");
    assert!(err.contains("over its 8 KB budget"), "{err}");

    let other = dist(
        &[(
            "pdf-decoders/jbig2_nowasm_fallback_extra.js",
            noise(1024, 10),
        )],
        None,
    );
    let chunks = measure(other.path()).unwrap();
    let err = check_lazy(&chunks, &budget).unwrap_err();
    assert!(
        err.contains("jbig2_nowasm_fallback_extra.js: lazy chunk without a budget"),
        "{err}"
    );
}

#[test]
fn repository_lazy_chunks_all_have_budgets() {
    let ui = Path::new(env!("CARGO_MANIFEST_DIR")).join("../app/ui");
    let built = ui.join("dist");
    if !built.join("index.html").exists() {
        return;
    }
    let chunks = measure(&built).unwrap();
    let budgets = lazy_budgets(&ui.join("lazy-chunks.d")).unwrap();
    let budgets: Vec<(&str, u32)> = budgets.iter().map(|(n, kb)| (n.as_str(), *kb)).collect();
    if let Err(err) = check_lazy(&chunks, &budgets) {
        assert!(!err.contains("without a budget"), "{err}");
    }
}

#[test]
fn unbuilt_budgets_pass() {
    let folder = TempDir::new().unwrap();
    fs::write(folder.path().join("alpha.json"), r#"{ "kb": 4 }"#).unwrap();
    let budgets = lazy_budgets(folder.path()).unwrap();
    let budgets: Vec<(&str, u32)> = budgets.iter().map(|(n, kb)| (n.as_str(), *kb)).collect();
    assert_eq!(budgets, [("alpha", 4)]);

    let none = dist(&[("alphabet-abc.js", noise(1024, 11))], None);
    let chunks = measure(none.path()).unwrap();
    let err = check_lazy(&chunks, &budgets).unwrap_err();
    assert!(!err.contains("alpha not found"), "{err}");
    assert!(
        err.contains("alphabet-abc.js: lazy chunk without a budget"),
        "{err}"
    );

    let empty = dist(&[], None);
    let chunks = measure(empty.path()).unwrap();
    let report = format!(
        "{:?}",
        check_lazy(&chunks, &budgets).expect("a budget whose chunk is not built passes")
    );
    assert!(report.contains("alpha"), "{report}");
    assert!(report.contains("not built"), "{report}");

    let over = dist(&[("alpha-abc.js", noise(12 * 1024, 12))], None);
    let chunks = measure(over.path()).unwrap();
    let err = check_lazy(&chunks, &budgets).unwrap_err();
    assert!(err.contains("alpha"), "{err}");
    assert!(err.contains("over its 4 KB budget"), "{err}");
}
