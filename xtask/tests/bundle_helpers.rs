use std::collections::HashSet;
use std::fs;
use std::path::Path;

use serde_json::Value;
use xtask::bundle::{HELPERS, stage_sidecar};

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

#[test]
fn staged_sidecar_manifest_has_the_sidecar_version() {
    let root = tempfile::tempdir().unwrap();
    let write = |rel: &str, text: &str| {
        let path = root.path().join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    };
    write("sidecar/dist/main.js", "");
    write(
        "sidecar/package.json",
        r#"{ "name": "peroun-sidecar", "version": "9.8.7" }"#,
    );
    write(
        "node_modules/@anthropic-ai/claude-agent-sdk/package.json",
        "{}",
    );
    let out = root.path().join("stage");
    stage_sidecar(root.path(), &out).unwrap();
    let staged: Value =
        serde_json::from_str(&fs::read_to_string(out.join("package.json")).unwrap()).unwrap();
    assert_eq!(staged["name"], "peroun-sidecar");
    assert_eq!(staged["version"], "9.8.7");

    write("sidecar/package.json", r#"{ "name": "peroun-sidecar" }"#);
    assert!(stage_sidecar(root.path(), &out).is_err());
}
