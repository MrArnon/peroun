use peroun_cli::{
    ComponentKind, Marketplace, ParseError, PluginScope, SourceKind, parse_marketplace_list,
    parse_plugin_details, parse_plugin_list,
};
use serde_json::json;

const SECRET: &str = "zq7Xv9Kw2Lm4Rt8P";

fn assert_no_fragment(text: &str) {
    let chars: Vec<char> = SECRET.chars().collect();
    for window in chars.windows(4) {
        let fragment: String = window.iter().collect();
        assert!(!text.contains(&fragment), "{fragment} in {text}");
    }
}

#[test]
fn debug_hides_free_text_and_paths() {
    let value = json!({
        "installed": [{
            "id": "demo-a@market-one",
            "scope": "local",
            "summary": format!("about {SECRET}"),
            "errors": [format!("failed with {SECRET}")],
            "projectPath": format!("/home/demo/{SECRET}")
        }],
        "available": [{
            "pluginId": "demo-b@market-one",
            "description": format!("about {SECRET}")
        }]
    });
    let parsed = parse_plugin_list(&serde_json::to_vec(&value).unwrap()).unwrap();
    assert_eq!(parsed.installed[0].errors.len(), 1);
    let debug = format!("{parsed:?}");
    assert!(debug.contains("demo-a@market-one"), "{debug}");
    assert_no_fragment(&debug);

    let markets = parse_marketplace_list(&format!(
        r#"[{{"name": "m", "source": "git", "url": "https://demo:{SECRET}@git.example.invalid/m.git"}}]"#
    ));
    assert_eq!(markets[0].kind, SourceKind::Git);
    let debug = format!("{markets:?}");
    assert!(debug.contains("git.example.invalid"), "{debug}");
    assert_no_fragment(&debug);
}

#[test]
fn update_fallbacks_and_unknown_version() {
    let value = json!([
        {"id": "a@m", "version": "1.0.0", "latestVersion": "1.1.0"},
        {"id": "b@m", "version": "1.0.0", "updateAvailable": "2.0.0"},
        {"id": "c@m", "version": "1.0.0", "updateAvailable": true},
        {"id": "d@m", "version": "unknown", "folderVersion": "unknown"},
        {"id": "e@m", "version": "1.0.0", "folderVersion": "1.0.0", "latestVersion": "1.2.0"},
        {"id": "f@m", "version": " ", "errors": ["", 3, " real "]},
        {"name": "g", "marketplaceName": "m", "scope": "MANAGED"}
    ]);
    let parsed = parse_plugin_list(&serde_json::to_vec(&value).unwrap()).unwrap();
    let updates: Vec<Option<&str>> = parsed
        .installed
        .iter()
        .map(|p| p.update.as_deref())
        .collect();
    assert_eq!(
        updates,
        [Some("1.1.0"), Some("2.0.0"), None, None, None, None, None]
    );
    assert_eq!(parsed.installed[3].version, None);
    assert_eq!(parsed.installed[5].version, None);
    assert_eq!(parsed.installed[5].errors, ["real"]);
    assert_eq!(parsed.installed[6].id, "g@m");
    assert_eq!(parsed.installed[6].scope, PluginScope::Managed);
}

#[test]
fn object_without_lists_is_empty_and_error_displays() {
    let parsed = parse_plugin_list(br#"{"installed": 3, "other": []}"#).unwrap();
    assert!(parsed.installed.is_empty() && parsed.available.is_empty());
    assert_eq!(parsed.dropped, 0);
    assert_eq!(ParseError("not JSON").to_string(), "not JSON");
    let err: &dyn std::error::Error = &ParseError("unexpected shape");
    assert_eq!(err.to_string(), "unexpected shape");
}

#[test]
fn details_lone_cr_and_split_tilde() {
    let text = "Component inventory\r  Agents (1)  helper\r  Widgets (1)  gizmo\r\r\
        Always-on: ~ 12\r  component  always-on  on-invoke\r  helper  ~ 42  ~1\r  gizmo  7  ~1\r";
    let details = parse_plugin_details(text);
    assert_eq!(details.always_on, Some(12));
    let got: Vec<_> = details
        .components
        .iter()
        .map(|c| (c.kind, c.name.as_str(), c.tokens))
        .collect();
    assert_eq!(
        got,
        [
            (ComponentKind::Agent, "helper", Some(42)),
            (ComponentKind::Other, "gizmo", Some(7)),
        ]
    );
}

#[test]
fn details_unreadable_rows_are_skipped() {
    let names = |text: &str| -> Vec<(ComponentKind, String)> {
        parse_plugin_details(text)
            .components
            .into_iter()
            .map(|c| (c.kind, c.name))
            .collect()
    };
    let text = "Component inventory\n  Skills (x)  a\n  Skills (2  a\n  (1)  c\n  Skills (1)  b\n";
    assert_eq!(names(text), [(ComponentKind::Skill, "b".to_string())]);
    let text = "Component inventory\n  ~weird (1)  a\n";
    assert_eq!(names(text), [(ComponentKind::Other, "a".to_string())]);
    let text = "Component inventory\n  Skills (1)  a\nNext heading\n  Agents (1)  b\n";
    assert_eq!(names(text), [(ComponentKind::Skill, "a".to_string())]);
}

#[test]
fn marketplace_text_kinds_and_bad_json() {
    let text = "Configured marketplaces:\n\
        \x20 \u{276f} a\n\
        \x20   Source: Directory (/opt/a)\n\
        \x20 \u{276f} b\n\
        \x20   Source: Something (owner/repo)\n\
        \x20 \u{276f} c\n\
        \x20   Source: Folder without parentheses\n\
        \x20 \u{276f} d\n\
        \x20   Source: Folder (/home/demo/My (old) market)\n";
    let want = |name: &str, source: &str, kind| Marketplace {
        name: name.to_string(),
        source: source.to_string(),
        kind,
        plugins: None,
    };
    assert_eq!(
        parse_marketplace_list(text),
        [
            want("a", "/opt/a", SourceKind::Directory),
            want("b", "owner/repo", SourceKind::GitHub),
            want("d", "/home/demo/My (old) market", SourceKind::Directory),
        ]
    );
    assert!(parse_marketplace_list("[not json").is_empty());
    assert!(
        parse_marketplace_list(r#"[{"name": "-x"}, 3, {"name": "ok"}]"#)
            .iter()
            .map(|m| (m.name.as_str(), m.source.as_str(), m.kind))
            .eq([("ok", "", SourceKind::Other)])
    );
}
