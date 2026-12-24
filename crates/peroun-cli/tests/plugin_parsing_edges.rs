use peroun_cli::command::PluginId;
use peroun_cli::{
    Component, ComponentKind, Marketplace, PluginList, SourceKind, parse_marketplace_list,
    parse_plugin_details, parse_plugin_list,
};
use serde_json::{Value, json};

type Row = (ComponentKind, String, Option<u64>);

fn list(value: &Value) -> PluginList {
    parse_plugin_list(&serde_json::to_vec(value).unwrap()).unwrap()
}

fn rows(text: &str) -> Vec<Row> {
    parse_plugin_details(text)
        .components
        .into_iter()
        .map(|Component { kind, name, tokens }| (kind, name, tokens))
        .collect()
}

fn row(kind: ComponentKind, name: &str, tokens: Option<u64>) -> Row {
    (kind, name.to_string(), tokens)
}

#[test]
fn project_path_keeps_its_spaces() {
    let value = json!([
        {"id": "a@m", "scope": "project", "projectPath": "/home/demo/My  Work"},
        {"id": "b@m", "scope": "local",
         "projectPath": " /home/\u{202e}demo/\u{200b}two  spaces\t\n\x1b[31m "},
        {"id": "c@m", "scope": "local", "projectPath": "\u{200b}\x1b[0m"}
    ]);
    let parsed = list(&value);
    let paths: Vec<Option<&str>> = parsed
        .installed
        .iter()
        .map(|p| p.project_path.as_deref())
        .collect();
    assert_eq!(
        paths,
        [
            Some("/home/demo/My  Work"),
            Some(" /home/demo/two  spaces "),
            None
        ]
    );
}

#[test]
fn id_at_the_plugin_id_maximum_is_kept_whole() {
    let name = "n".repeat(128);
    let market = "m".repeat(128);
    let id = format!("{name}@{market}");
    assert_eq!(id.len(), 257);
    let value = json!({
        "installed": [{"id": id}, {"id": format!("x{id}")}],
        "available": [{"pluginId": id}]
    });
    let parsed = list(&value);
    assert_eq!(parsed.dropped, 1);
    assert_eq!(parsed.installed.len(), 1);
    let plugin = &parsed.installed[0];
    assert_eq!(plugin.id, id);
    assert_eq!(plugin.name, name);
    assert_eq!(plugin.marketplace, market);
    assert!(PluginId::parse(&plugin.id).is_ok());
    assert_eq!(parsed.available[0].id, id);
}

#[test]
fn lists_are_capped_at_ten_thousand() {
    let items: Vec<Value> = (0..10_001)
        .map(|i| json!({"id": format!("p{i}@m")}))
        .collect();
    let parsed = list(&json!({"installed": items, "available": items}));
    assert_eq!(parsed.installed.len(), 10_000);
    assert_eq!(parsed.available.len(), 10_000);
    assert_eq!(parsed.dropped, 2);
    assert_eq!(parsed.installed.last().unwrap().id, "p9999@m");

    let markets: Vec<Value> = (0..10_001)
        .map(|i| json!({"name": format!("m{i}"), "source": "directory", "path": "/opt/m"}))
        .collect();
    assert_eq!(
        parse_marketplace_list(&serde_json::to_string(&markets).unwrap()).len(),
        10_000
    );
    let mut text = String::from("Configured marketplaces:\n");
    for i in 0..10_001 {
        text.push_str(&format!(
            "  \u{276f} m{i}\n    Source: Folder (/opt/m{i})\n"
        ));
    }
    let parsed = parse_marketplace_list(&text);
    assert_eq!(parsed.len(), 10_000);
    assert_eq!(parsed.last().unwrap().name, "m9999");
}

#[test]
fn unknown_kinds_never_end_the_inventory() {
    let text = "Component inventory\n\
        \x20 Skills (1)  greet\n\
        \x20 Output-styles (1)  terse\n\
        \x20 Mode2 (1)  fast\n\
        \x20 Something new: maybe\n\
        \x20 Hooks (1)  SessionStart\n\
        \x20 MCP servers (1)  demo-echo\n";
    assert_eq!(
        rows(text),
        [
            row(ComponentKind::Skill, "greet", None),
            row(ComponentKind::Other, "terse", None),
            row(ComponentKind::Other, "fast", None),
            row(ComponentKind::Hook, "SessionStart", None),
            row(ComponentKind::McpServer, "demo-echo", None),
        ]
    );
}

#[test]
fn cost_header_with_extra_or_missing_words() {
    let inventory = "Component inventory\n  Skills (2)  greet, wave\n  Agents (1)  helper\n\n";
    let extra = format!(
        "{inventory}  component  kind  always-on  on-invoke  notes\n\
        \x20 greet  skill  ~ 900  ~1,500  x\n\
        \x20 wave  skill  < 20  ~5\n\
        \x20 helper  agent  ~7  ~9\n"
    );
    assert_eq!(
        rows(&extra),
        [
            row(ComponentKind::Skill, "greet", Some(900)),
            row(ComponentKind::Skill, "wave", None),
            row(ComponentKind::Agent, "helper", Some(7)),
        ]
    );
    let missing = format!("{inventory}  component  always-on\n  greet  ~900\n  helper  12\n");
    assert_eq!(
        rows(&missing),
        [
            row(ComponentKind::Skill, "greet", Some(900)),
            row(ComponentKind::Skill, "wave", None),
            row(ComponentKind::Agent, "helper", Some(12)),
        ]
    );
    let moved = format!("{inventory}  always-on  on-invoke  component\n  ~900  ~1  greet\n");
    assert_eq!(
        rows(&moved)[0],
        row(ComponentKind::Skill, "greet", Some(900))
    );
    let unknown = format!("{inventory}  component  tokens  on-invoke\n  greet  ~900  ~1\n");
    assert!(rows(&unknown).iter().all(|(_, _, tokens)| tokens.is_none()));
}

#[test]
fn always_on_accepts_a_spaced_tilde() {
    let details = parse_plugin_details("Projected token cost\n  Always-on:   ~ 1,234 tok\n");
    assert_eq!(details.always_on, Some(1234));
}

#[test]
fn text_source_keeps_parentheses_inside_the_path() {
    let text = "Configured marketplaces:\n\
        \x20 \u{276f} a\n\
        \x20   Source: Directory (/a/b (c))\n";
    assert_eq!(
        parse_marketplace_list(text),
        [Marketplace {
            name: "a".to_string(),
            source: "/a/b (c)".to_string(),
            kind: SourceKind::Directory,
            plugins: None,
        }]
    );
}

#[test]
fn json_marketplace_with_an_invalid_name_is_skipped() {
    let json = r#"[{"name": "bad name", "source": "directory", "path": "/opt/x"},
        {"name": 7, "path": "/opt/y"},
        {"name": "good", "source": "directory", "path": "/opt/z"}]"#;
    let names: Vec<String> = parse_marketplace_list(json)
        .into_iter()
        .map(|m| m.name)
        .collect();
    assert_eq!(names, ["good"]);
}
