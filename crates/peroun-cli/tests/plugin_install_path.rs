use std::path::Path;

use peroun_cli::{Plugin, PluginList, parse_plugin_list};
use serde_json::{Value, json};

const CACHE: &str = "/home/demo/.config/agent/plugins/cache/demo-market";

fn fixture() -> Vec<u8> {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/cli/plugin-list-installed.json");
    std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn list(value: &Value) -> PluginList {
    parse_plugin_list(&serde_json::to_vec(value).unwrap()).expect("parses")
}

fn row(install_path: Value) -> Value {
    json!([{
        "id": "fake-plugin@fake-market",
        "version": "1.0.0",
        "scope": "user",
        "enabled": true,
        "installPath": install_path
    }])
}

fn only(value: &Value) -> Plugin {
    let parsed = list(value);
    assert_eq!(parsed.installed.len(), 1, "{parsed:?}");
    parsed.installed.into_iter().next().unwrap()
}

#[test]
fn plugin_list_carries_install_path() {
    let parsed = parse_plugin_list(&fixture()).expect("parses");
    let want = [
        (
            "demo-broken@demo-market",
            Some("0.0.1"),
            Some("demo-broken/0.0.1"),
        ),
        (
            "demo-extra@demo-market",
            Some("0.3.1"),
            Some("demo-extra/0.3.1"),
        ),
        (
            "demo-tools@demo-market",
            Some("1.2.0"),
            Some("demo-tools/1.2.0"),
        ),
        (
            "demo-tools@demo-market",
            Some("1.4.0"),
            Some("demo-tools/1.4.0"),
        ),
        ("demo-helper@builtin", None, None),
        ("demo-quiet@builtin", None, None),
    ];
    for (id, version, tail) in want {
        let found: Vec<&Plugin> = parsed
            .installed
            .iter()
            .filter(|p| p.id == id && p.version.as_deref() == version)
            .collect();
        assert_eq!(found.len(), 1, "{id} {version:?}: {:?}", parsed.installed);
        let expected = tail.map(|t| format!("{CACHE}/{t}"));
        assert_eq!(found[0].install_path, expected, "{id} {version:?}");
    }

    for bad in [
        "/fake/plugins/a\u{7}b",
        "/fake/plugins/a\nb",
        "/fake/plugins/\u{1b}[0m",
        "\u{0}",
    ] {
        assert_eq!(only(&row(json!(bad))).install_path, None, "{bad:?}");
    }
    for not_text in [
        json!(42),
        json!(null),
        json!(["/fake/plugins/x"]),
        json!({ "p": 1 }),
    ] {
        assert_eq!(
            only(&row(not_text.clone())).install_path,
            None,
            "{not_text}"
        );
    }
    let mut missing = row(json!("x"));
    missing[0].as_object_mut().unwrap().remove("installPath");
    assert_eq!(only(&missing).install_path, None);

    let at_cap = format!("/{}", "p".repeat(4_095));
    assert_eq!(at_cap.chars().count(), 4_096);
    assert_eq!(only(&row(json!(at_cap))).install_path, Some(at_cap.clone()));
    let past_cap = format!("{at_cap}q");
    assert_eq!(only(&row(json!(past_cap))).install_path, None);
    let wide = "\u{e9}".repeat(4_096);
    assert_eq!(
        only(&row(json!(wide))).install_path,
        Some(wide.clone()),
        "characters, not bytes"
    );

    let path = format!("{CACHE}/demo-tools/1.2.0");
    for plugin in &parsed.installed {
        let v = serde_json::to_value(plugin).unwrap();
        let keys: Vec<&String> = v.as_object().unwrap().keys().collect();
        assert!(
            !keys
                .iter()
                .any(|k| k.as_str() == "installPath" || k.as_str() == "install_path"),
            "{v}"
        );
        assert!(!v.to_string().contains("plugins/cache"), "{v}");
    }
    let tools = parsed
        .installed
        .iter()
        .find(|p| p.install_path.as_deref() == Some(path.as_str()))
        .unwrap();
    let shown = format!("{tools:?}");
    assert!(!shown.contains(&path), "{shown}");
    assert!(!shown.contains("plugins/cache"), "{shown}");
    assert!(
        shown.contains(&path.chars().count().to_string()),
        "the length is shown: {shown}"
    );
    let listed = format!("{parsed:?}");
    assert!(!listed.contains("plugins/cache"), "{listed}");
}
