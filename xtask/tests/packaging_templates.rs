use std::fs;
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn repo(rel: &str) -> String {
    let path = root().join(rel);
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn json(rel: &str) -> serde_json::Value {
    serde_json::from_str(&repo(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

#[test]
fn the_cask_depends_on_node_before_sonoma() {
    let cask = repo("packaging/homebrew/peroun.rb.tmpl");
    let lines: Vec<&str> = cask.lines().map(str::trim).collect();
    let macos = lines
        .iter()
        .position(|l| *l == "depends_on macos: :sonoma")
        .expect("no `depends_on macos: :sonoma` line");
    assert!(macos > 0);
    assert_eq!(lines[macos - 1], r#"depends_on formula: "node""#);
    assert!(!cask.contains(r#"">= :sonoma""#), "{cask}");
    assert_eq!(
        lines
            .iter()
            .filter(|l| l.starts_with("depends_on "))
            .count(),
        2,
        "{cask}"
    );
}

#[test]
fn scoop_depends_on_nodejs_lts() {
    let manifest = json("packaging/scoop/peroun.json.tmpl");
    let depends = &manifest["depends"];
    let names: Vec<&str> = match depends {
        serde_json::Value::String(one) => vec![one.as_str()],
        serde_json::Value::Array(list) => list.iter().filter_map(|v| v.as_str()).collect(),
        other => panic!("`depends` is {other}"),
    };
    assert_eq!(names, ["main/nodejs-lts"]);
    assert!(manifest.get("suggest").is_none(), "{manifest}");
}

#[test]
fn winget_lists_node_after_the_webview2_runtime() {
    let installer = repo("packaging/winget/Peroun.Peroun.installer.yaml.tmpl");
    let deps: Vec<&str> = installer
        .lines()
        .skip_while(|l| l.trim() != "PackageDependencies:")
        .skip(1)
        .take_while(|l| l.starts_with("    ") || l.trim().is_empty())
        .filter_map(|l| l.trim().strip_prefix("- PackageIdentifier:"))
        .map(str::trim)
        .collect();
    assert_eq!(
        deps,
        ["Microsoft.EdgeWebView2Runtime", "OpenJS.NodeJS.LTS"],
        "{installer}"
    );
}

#[test]
fn linux_packages_recommend_node_22() {
    let conf = json("app/src-tauri/tauri.conf.json");
    let linux = &conf["bundle"]["linux"];
    assert_eq!(
        linux["deb"]["recommends"],
        serde_json::json!(["nodejs (>= 22)"])
    );
    assert_eq!(
        linux["rpm"]["recommends"],
        serde_json::json!(["nodejs >= 22"])
    );
    assert_eq!(linux["deb"]["section"], "devel");
    assert!(linux["deb"].get("depends").is_none(), "{linux}");
    assert!(linux["rpm"].get("depends").is_none(), "{linux}");
}

#[test]
fn the_notes_keep_node_22_or_later() {
    for rel in [
        "packaging/homebrew/peroun.rb.tmpl",
        "packaging/scoop/peroun.json.tmpl",
    ] {
        assert!(repo(rel).contains("Node.js 22 or later"), "{rel}");
    }
}
