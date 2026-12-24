use std::collections::HashSet;
use std::fs;
use std::path::Path;

use serde_json::Value;
use xtask::bundle::HELPERS;

#[test]
fn bundle_stages_mcp_helper() {
    assert_eq!(HELPERS, ["peroun-key", "peroun-mcp-env"]);

    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("app")
        .join("src-tauri")
        .join("tauri.release.conf.json");
    let conf: Value = serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap();
    let bins: Vec<&str> = conf["bundle"]["externalBin"]
        .as_array()
        .expect("externalBin is a list")
        .iter()
        .map(|v| v.as_str().expect("externalBin entries are strings"))
        .collect();
    let distinct: HashSet<&str> = bins.iter().copied().collect();
    assert_eq!(distinct.len(), bins.len(), "{bins:?}");
    for name in HELPERS {
        let expected = format!("../../target/bundle-prep/{name}");
        assert!(bins.contains(&expected.as_str()), "{expected} in {bins:?}");
    }
}
