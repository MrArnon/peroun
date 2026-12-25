use std::path::Path;

fn permissions() -> Vec<String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("capabilities/default.json");
    let text = std::fs::read_to_string(path).expect("read default capability");
    let json: serde_json::Value = serde_json::from_str(&text).expect("valid json");
    json["permissions"]
        .as_array()
        .expect("permissions array")
        .iter()
        .filter_map(|p| match p {
            serde_json::Value::String(s) => Some(s.clone()),
            serde_json::Value::Object(o) => o
                .get("identifier")
                .and_then(|i| i.as_str())
                .map(str::to_owned),
            _ => None,
        })
        .collect()
}

#[test]
fn badge_and_theme_permissions_granted() {
    let perms = permissions();
    for needed in [
        "core:window:allow-set-badge-count",
        "core:window:allow-set-theme",
    ] {
        assert!(
            perms.iter().any(|p| p == needed),
            "missing permission {needed}; have {perms:?}"
        );
    }
}

#[test]
fn webview_has_no_notification_permission() {
    let perms = permissions();
    assert!(!perms.is_empty());
    let found: Vec<&String> = perms
        .iter()
        .filter(|p| p.starts_with("notification:"))
        .collect();
    assert!(found.is_empty(), "notification permissions left: {found:?}");
}
