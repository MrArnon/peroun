use std::path::Path;

use peroun_cli::{
    Component, ComponentKind, ParseError, Plugin, PluginList, PluginScope, parse_plugin_details,
    parse_plugin_list,
};
use serde_json::json;

fn fixture(name: &str) -> Vec<u8> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/cli")
        .join(name);
    std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn fixture_text(name: &str) -> String {
    String::from_utf8(fixture(name)).expect("fixture is UTF-8")
}

fn list(value: &serde_json::Value) -> PluginList {
    parse_plugin_list(&serde_json::to_vec(value).unwrap()).expect("parses")
}

fn only(list: &PluginList) -> &Plugin {
    assert_eq!(list.installed.len(), 1, "{list:?}");
    &list.installed[0]
}

struct Row {
    id: &'static str,
    name: &'static str,
    marketplace: &'static str,
    version: Option<&'static str>,
    scope: PluginScope,
    enabled: bool,
    errors: usize,
    update: Option<&'static str>,
    project_path: Option<&'static str>,
    description: Option<&'static str>,
}

const PROJECT: &str = "/home/demo/work/api-service";

#[test]
fn installed_fixture_parses() {
    let parsed = parse_plugin_list(&fixture("plugin-list-installed.json")).expect("parses");
    let expected = [
        Row {
            id: "demo-broken@demo-market",
            name: "demo-broken",
            marketplace: "demo-market",
            version: Some("0.0.1"),
            scope: PluginScope::Local,
            enabled: true,
            errors: 1,
            update: None,
            project_path: Some(PROJECT),
            description: None,
        },
        Row {
            id: "demo-extra@demo-market",
            name: "demo-extra",
            marketplace: "demo-market",
            version: Some("0.3.1"),
            scope: PluginScope::Project,
            enabled: false,
            errors: 0,
            update: None,
            project_path: Some(PROJECT),
            description: None,
        },
        Row {
            id: "demo-tools@demo-market",
            name: "demo-tools",
            marketplace: "demo-market",
            version: Some("1.2.0"),
            scope: PluginScope::User,
            enabled: true,
            errors: 0,
            update: Some("1.4.0"),
            project_path: None,
            description: None,
        },
        Row {
            id: "demo-tools@demo-market",
            name: "demo-tools",
            marketplace: "demo-market",
            version: Some("1.4.0"),
            scope: PluginScope::Project,
            enabled: true,
            errors: 0,
            update: None,
            project_path: Some(PROJECT),
            description: None,
        },
        Row {
            id: "demo-helper@builtin",
            name: "demo-helper",
            marketplace: "builtin",
            version: None,
            scope: PluginScope::User,
            enabled: true,
            errors: 0,
            update: None,
            project_path: None,
            description: Some("A built-in plugin for tests"),
        },
        Row {
            id: "demo-quiet@builtin",
            name: "demo-quiet",
            marketplace: "builtin",
            version: None,
            scope: PluginScope::User,
            enabled: false,
            errors: 0,
            update: None,
            project_path: None,
            description: Some("A built-in plugin the user turned off"),
        },
    ];

    assert_eq!(parsed.dropped, 0);
    assert!(parsed.available.is_empty());
    assert_eq!(parsed.installed.len(), expected.len(), "{parsed:?}");
    for (i, (got, want)) in parsed.installed.iter().zip(&expected).enumerate() {
        assert_eq!(got.id, want.id, "row {i}");
        assert_eq!(got.name, want.name, "row {i}");
        assert_eq!(got.marketplace, want.marketplace, "row {i}");
        assert_eq!(got.version.as_deref(), want.version, "row {i}");
        assert_eq!(got.scope, want.scope, "row {i}");
        assert_eq!(got.enabled, want.enabled, "row {i}");
        assert_eq!(got.errors.len(), want.errors, "row {i}");
        assert_eq!(got.update.as_deref(), want.update, "row {i}");
        assert_eq!(got.project_path.as_deref(), want.project_path, "row {i}");
        assert_eq!(got.description.as_deref(), want.description, "row {i}");
    }
    assert_eq!(
        parsed.installed[0].errors,
        vec![
            "Path not found: /home/demo/market/plugins/demo-broken/hooks/missing.json (hooks)"
                .to_string()
        ]
    );
}

#[test]
fn mcp_config_never_kept() {
    let parsed = parse_plugin_list(&fixture("plugin-list-installed.json")).expect("parses");
    let debug = format!("{parsed:?}");
    let serialised = serde_json::to_string(&parsed).unwrap();
    for text in [&debug, &serialised] {
        for forbidden in ["fake-token-1234", "fake-token", "mcpServers", "DEMO_TOKEN"] {
            assert!(!text.contains(forbidden), "{forbidden} in {text}");
        }
    }
    assert!(
        serialised.contains(r#""projectPath":"/home/demo/work/api-service""#),
        "{serialised}"
    );
    assert!(serialised.contains(r#""scope":"local""#), "{serialised}");
    assert!(serialised.contains(r#""dropped":0"#), "{serialised}");
}

#[test]
fn available_fixture_parses() {
    let parsed = parse_plugin_list(&fixture("plugin-list-available.json")).expect("parses");
    assert_eq!(parsed.dropped, 0);

    assert_eq!(parsed.installed.len(), 2, "{parsed:?}");
    let tools = &parsed.installed[0];
    assert_eq!(tools.id, "demo-tools@demo-market");
    assert_eq!(tools.scope, PluginScope::User);
    assert_eq!(tools.version.as_deref(), Some("1.2.0"));
    assert!(tools.enabled);
    assert_eq!(tools.update, None);
    let helper = &parsed.installed[1];
    assert_eq!(helper.id, "demo-helper@builtin");
    assert_eq!(helper.scope, PluginScope::User);
    assert_eq!(helper.version, None);
    assert!(helper.enabled);

    let expected = [
        (
            "demo-extra@demo-market",
            "demo-extra",
            "demo-market",
            "0.3.1",
            "Extra command that needs demo-tools",
        ),
        (
            "demo-broken@demo-market",
            "demo-broken",
            "demo-market",
            "0.0.1",
            "Points at a hooks file that does not exist",
        ),
        (
            "demo-cmd@demo-market",
            "demo-cmd",
            "demo-market",
            "2.0.0",
            "Installed by running a marketplace command",
        ),
        (
            "demo-remote@demo-url-market",
            "demo-remote",
            "demo-url-market",
            "0.1.0",
            "Remote plugin",
        ),
    ];
    assert_eq!(parsed.available.len(), expected.len(), "{parsed:?}");
    assert_eq!(parsed.available[0].id, "demo-extra@demo-market");
    assert_eq!(
        parsed.available.last().unwrap().id,
        "demo-remote@demo-url-market"
    );
    for (got, (id, name, marketplace, version, description)) in
        parsed.available.iter().zip(expected)
    {
        assert_eq!(got.id, id);
        assert_eq!(got.name, name, "{id}");
        assert_eq!(got.marketplace, marketplace, "{id}");
        assert_eq!(got.version.as_deref(), Some(version), "{id}");
        assert_eq!(got.description.as_deref(), Some(description), "{id}");
        assert!(!got.installed, "{id}");
        assert_eq!(got.cost, None, "{id}");
    }
}

#[test]
fn unknown_fields_ignored() {
    let installed = json!({
        "id": "demo-a@market-one",
        "version": "1.0.0",
        "scope": "project",
        "enabled": false,
        "errors": ["Hook load failed"],
        "projectPath": "/home/demo/work/a",
        "installPath": "/home/demo/cache/demo-a",
        "folderVersion": "1.1.0"
    });
    let available = json!({
        "pluginId": "demo-b@market-one",
        "name": "demo-b",
        "marketplaceName": "market-one",
        "version": "0.2.0",
        "description": "Second demo",
        "source": "./plugins/demo-b"
    });
    let extras = json!({
        "installPath": "/home/demo/cache/demo-a",
        "futureFlag": true,
        "futureCount": 12,
        "futureList": [1, "two", {"three": 3}],
        "futureObject": {"nested": {"deeper": [null]}},
        "futureNull": null,
        "displayName": "Demo A",
        "category": "testing",
        "errorDetails": [{"type": "path-not-found", "path": "/x"}],
        "mcpServers": {"s": {"command": "/usr/bin/true", "env": {"K": "fake-token-1234"}}}
    });
    assert_eq!(extras.as_object().unwrap().len(), 10);

    let with_extras = |item: &serde_json::Value| {
        let mut item = item.clone();
        for (k, v) in extras.as_object().unwrap() {
            item.as_object_mut().unwrap().insert(k.clone(), v.clone());
        }
        item
    };

    let plain = list(&json!({"installed": [installed], "available": [available]}));
    let extended = list(&json!({
        "installed": [with_extras(&installed)],
        "available": [with_extras(&available)]
    }));
    assert_eq!(plain.installed.len(), 1);
    assert_eq!(plain.available.len(), 1);
    assert_eq!(plain, extended);
    assert!(!format!("{extended:?}").contains("fake-token-1234"));
}

#[test]
fn wrong_types_drop_the_field() {
    let parsed = list(&json!([{
        "id": "demo-a@market-one",
        "version": 3,
        "enabled": "yes",
        "errors": 7,
        "scope": "user",
        "projectPath": 9,
        "summary": ["not", "text"]
    }]));
    assert_eq!(parsed.dropped, 0);
    let plugin = only(&parsed);
    assert_eq!(plugin.id, "demo-a@market-one");
    assert_eq!(plugin.version, None);
    assert!(plugin.enabled);
    assert!(plugin.errors.is_empty());
    assert_eq!(plugin.scope, PluginScope::User);
    assert_eq!(plugin.project_path, None);
    assert_eq!(plugin.description, None);
    assert_eq!(plugin.update, None);
}

#[test]
fn items_without_id_counted() {
    let parsed = list(&json!([1, {}, {"name": "x"}, {"id": "-bad@m"}, {"id": "ok@m"}]));
    assert_eq!(parsed.dropped, 4);
    let plugin = only(&parsed);
    assert_eq!(plugin.id, "ok@m");
    assert_eq!(plugin.name, "ok");
    assert_eq!(plugin.marketplace, "m");
}

#[test]
fn scope_values_mapped() {
    let cases = [
        (Some("user"), PluginScope::User),
        (Some("project"), PluginScope::Project),
        (Some("local"), PluginScope::Local),
        (Some("managed"), PluginScope::Managed),
        (Some("policy"), PluginScope::Managed),
        (Some("enterprise"), PluginScope::Managed),
        (Some("weird"), PluginScope::Other),
        (None, PluginScope::Other),
    ];
    let items: Vec<serde_json::Value> = cases
        .iter()
        .enumerate()
        .map(|(i, (scope, _))| match scope {
            Some(s) => json!({"id": format!("p{i}@m"), "scope": s}),
            None => json!({"id": format!("p{i}@m")}),
        })
        .collect();
    let parsed = list(&serde_json::Value::Array(items));
    assert_eq!(parsed.dropped, 0);
    assert_eq!(parsed.installed.len(), cases.len());
    for (got, (scope, want)) in parsed.installed.iter().zip(cases) {
        assert_eq!(got.scope, want, "{scope:?}");
    }
}

#[test]
fn strings_cleaned_and_bounded() {
    let noisy = format!(
        "\u{1b}[31mred\u{1b}[0m \u{202e}evil\u{200b} \u{1b}]0;title\u{7}{}",
        "a".repeat(5000)
    );
    let errors: Vec<String> = (0..30)
        .map(|i| format!("err {i} \u{1b}[1m{}\nsecond line", "e".repeat(1000)))
        .collect();
    let parsed = list(&json!({
        "installed": [
            {
                "id": "demo-a@market-one",
                "scope": "user",
                "summary": noisy,
                "version": "v".repeat(200),
                "folderVersion": "w".repeat(200),
                "errors": errors,
                "projectPath": format!("/home/demo/{}", "d".repeat(5000))
            },
            {"id": "demo-b@market-one", "scope": "user", "summary": "<script>alert(1)</script>"}
        ],
        "available": [
            {"pluginId": "demo-c@market-one", "name": "demo-c", "marketplaceName": "market-one",
             "description": noisy},
            {"pluginId": "demo-d@market-one", "name": "demo-d", "marketplaceName": "market-one",
             "description": "<script>alert(1)</script>"}
        ]
    }));
    assert_eq!(parsed.installed.len(), 2);
    assert_eq!(parsed.available.len(), 2);

    let check_description = |d: &str| {
        assert!(!d.contains('\u{1b}'), "{d:?}");
        assert!(!d.contains('\u{202e}'), "{d:?}");
        assert!(!d.contains('\u{200b}'), "{d:?}");
        assert!(!d.contains('\u{7}'), "{d:?}");
        assert!(d.len() <= 2003, "{}", d.len());
        assert!(d.starts_with("red evil "), "{d:?}");
    };
    let a = &parsed.installed[0];
    check_description(a.description.as_deref().expect("description kept"));
    check_description(
        parsed.available[0]
            .description
            .as_deref()
            .expect("description kept"),
    );

    let version = a.version.as_deref().expect("version kept");
    assert!(version.len() <= 67, "{}", version.len());
    let update = a.update.as_deref().expect("update kept");
    assert!(update.len() <= 67, "{}", update.len());

    assert_eq!(a.errors.len(), 20);
    assert!(a.errors[0].starts_with("err 0 "), "{:?}", a.errors[0]);
    for e in &a.errors {
        assert!(e.len() <= 503, "{}", e.len());
        assert!(!e.contains('\n') && !e.contains('\u{1b}'), "{e:?}");
    }

    let path = a.project_path.as_deref().expect("project path kept");
    assert!(path.len() <= 4099, "{}", path.len());
    assert!(path.starts_with("/home/demo/ddd"), "{path:?}");

    assert_eq!(
        parsed.installed[1].description.as_deref(),
        Some("<script>alert(1)</script>")
    );
    assert_eq!(
        parsed.available[1].description.as_deref(),
        Some("<script>alert(1)</script>")
    );
}

#[test]
fn top_level_shapes_accepted() {
    let item = json!({"id": "demo-a@market-one", "scope": "user", "enabled": true});
    let available = json!({
        "pluginId": "demo-b@market-one", "name": "demo-b", "marketplaceName": "market-one"
    });

    for shape in [
        json!([item]),
        json!({"installed": [item]}),
        json!({"plugins": [item]}),
    ] {
        let parsed = list(&shape);
        assert_eq!(only(&parsed).id, "demo-a@market-one", "{shape}");
        assert!(parsed.available.is_empty(), "{shape}");
        assert_eq!(parsed.dropped, 0, "{shape}");
    }

    let both = list(&json!({"installed": [item], "available": [available]}));
    assert_eq!(only(&both).id, "demo-a@market-one");
    assert_eq!(both.available.len(), 1);
    assert_eq!(both.available[0].id, "demo-b@market-one");
    assert_eq!(both.available[0].name, "demo-b");
    assert_eq!(both.available[0].marketplace, "market-one");
}

#[test]
fn not_json_is_an_error() {
    assert_eq!(
        parse_plugin_list(b"Error: boom"),
        Err(ParseError("not JSON"))
    );
    assert_eq!(parse_plugin_list(b""), Err(ParseError("not JSON")));
    assert_eq!(
        parse_plugin_list(&[0xff, 0xfe, 0x5b]),
        Err(ParseError("not JSON"))
    );
    assert_eq!(
        parse_plugin_list(b"42"),
        Err(ParseError("unexpected shape"))
    );
    assert_eq!(
        parse_plugin_list(b"\"text\""),
        Err(ParseError("unexpected shape"))
    );
    assert_eq!(
        parse_plugin_list(b"null"),
        Err(ParseError("unexpected shape"))
    );
}

fn component(kind: ComponentKind, name: &str, tokens: Option<u64>) -> Component {
    Component {
        kind,
        name: name.to_string(),
        tokens,
    }
}

#[test]
fn details_fixture_parses() {
    let text = fixture_text("plugin-details.txt");
    let expected = vec![
        component(ComponentKind::Skill, "greet", Some(900)),
        component(ComponentKind::Skill, "wave", Some(320)),
        component(ComponentKind::Agent, "reviewer", None),
        component(ComponentKind::Hook, "SessionStart", None),
        component(ComponentKind::Hook, "PreToolUse", None),
        component(ComponentKind::McpServer, "demo-echo", None),
    ];

    let details = parse_plugin_details(&text);
    assert_eq!(details.always_on, Some(1234));
    assert_eq!(details.components, expected);

    let crlf = parse_plugin_details(&text.replace('\n', "\r\n"));
    assert_eq!(crlf, details);

    let variant = "x 0.1.0\n\
        \n\
        Component inventory\n\
        \x20 skill (1)  solo\n\
        \x20 COMMANDS (2)  deploy, ship\n\
        \x20 agent (1)  helper\n\
        \x20 MCP server (1)  one-server  (note)\n\
        \x20 LSP server (1)  demo-lsp\n\
        \n\
        Projected token cost\n\
        \x20 Always-on:   2_048 tok   added to every session\n\
        \n\
        Per-component (rounded)\n\
        \x20 component  always-on  on-invoke\n\
        \x20 solo            ~110       ~5\n\
        \x20 deploy          < 20       < 20\n\
        \x20 helper          ~7         ~9\n";
    let details = parse_plugin_details(variant);
    assert_eq!(details.always_on, Some(2048));
    assert_eq!(
        details.components,
        vec![
            component(ComponentKind::Skill, "solo", Some(110)),
            component(ComponentKind::Skill, "deploy", None),
            component(ComponentKind::Skill, "ship", None),
            component(ComponentKind::Agent, "helper", Some(7)),
            component(ComponentKind::McpServer, "one-server", None),
            component(ComponentKind::LspServer, "demo-lsp", None),
        ]
    );
}

#[test]
fn details_without_cost() {
    for text in [
        fixture_text("plugin-details-not-installed.txt"),
        String::new(),
    ] {
        let details = parse_plugin_details(&text);
        assert_eq!(details.always_on, None, "{text:?}");
        assert!(details.components.is_empty(), "{text:?}");
    }
}

struct Noise(u64);

impl Noise {
    fn step(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }

    fn below(&mut self, n: usize) -> usize {
        (self.step() % n as u64) as usize
    }
}

const PIECES: &[&str] = &[
    "{",
    "}",
    "[",
    "]",
    "\"",
    ":",
    ",",
    "null",
    "true",
    "1e999",
    "-0",
    "18446744073709551616",
    "\"id\":",
    "\"pluginId\":",
    "\"name\":",
    "\"marketplace\":",
    "\"marketplaceName\":",
    "\"a@b\"",
    "\"-x@y\"",
    "\"@\"",
    "\"scope\":",
    "\"user\"",
    "\"version\":",
    "\"folderVersion\":",
    "\"errors\":",
    "\"summary\":",
    "\"projectPath\":",
    "\"installed\":",
    "\"available\":",
    "\"plugins\":",
    "\"\\u202e\\u001b[31m\"",
    "\"\\ud800\"",
    "[[[[[[[[[[[[[[[[",
    "\n",
    "\r\n",
    "\r",
    "\t",
    "  ",
    "Component inventory\n",
    "  Skills (",
    "  MCP servers (1)  ",
    "  Hooks (2)  a, b  (x",
    ")  ",
    "(",
    ", ",
    "Projected token cost\n",
    "  Always-on:",
    "  Always-on: ~99999999999999999999,999 tok",
    "~",
    "~,",
    "_",
    "< ",
    "  component  always-on  on-invoke\n",
    "  greet   ~18446744073709551616   ~1\n",
    "\u{1b}[",
    "\u{1b}]",
    "\u{202e}",
    "\u{feff}",
    "é",
    "❯",
    "—",
    "\u{0}",
];

fn noise_inputs(seed: u64, fixtures: &[Vec<u8>]) -> Vec<Vec<u8>> {
    let mut rng = Noise(seed);
    (0..1000)
        .map(|i| {
            let mut out = Vec::new();
            match i % 4 {
                0 => {
                    for _ in 0..rng.below(400) {
                        out.push(rng.step() as u8);
                    }
                }
                1 => {
                    for _ in 0..rng.below(80) {
                        if rng.below(5) == 0 {
                            out.push(rng.step() as u8);
                        } else {
                            out.extend_from_slice(PIECES[rng.below(PIECES.len())].as_bytes());
                        }
                    }
                }
                2 => {
                    let source = &fixtures[rng.below(fixtures.len())];
                    out.extend_from_slice(&source[..rng.below(source.len() + 1)]);
                }
                _ => {
                    out = fixtures[rng.below(fixtures.len())].clone();
                    for _ in 0..1 + rng.below(12) {
                        let at = rng.below(out.len() + 1);
                        let piece = PIECES[rng.below(PIECES.len())].as_bytes();
                        let cut = (at + rng.below(4)).min(out.len());
                        let _removed: Vec<u8> =
                            out.splice(at..cut, piece.iter().copied()).collect();
                    }
                }
            }
            out
        })
        .collect()
}

#[test]
fn never_panics_on_noise() {
    let fixtures = [
        fixture("plugin-list-installed.json"),
        fixture("plugin-list-available.json"),
        fixture("plugin-details.txt"),
        fixture("plugin-details-not-installed.txt"),
    ];
    let inputs = noise_inputs(0x9e37_79b9_7f4a_7c15, &fixtures);
    assert_eq!(inputs.len(), 1000);
    assert_eq!(inputs, noise_inputs(0x9e37_79b9_7f4a_7c15, &fixtures));

    for input in &inputs {
        if let Ok(parsed) = parse_plugin_list(input) {
            for p in &parsed.installed {
                assert!(p.id.len() <= 259 && p.name.len() <= 259 && p.marketplace.len() <= 259);
                assert!(p.version.as_ref().is_none_or(|v| v.len() <= 67));
                assert!(p.update.as_ref().is_none_or(|v| v.len() <= 67));
                assert!(
                    p.description
                        .as_ref()
                        .is_none_or(|d| d.len() <= 2003 && !d.contains('\u{1b}'))
                );
                assert!(p.errors.len() <= 20);
                assert!(p.errors.iter().all(|e| e.len() <= 503 && !e.contains('\n')));
                assert!(p.project_path.as_ref().is_none_or(|v| v.len() <= 4099));
            }
            for a in &parsed.available {
                assert!(a.id.len() <= 259 && a.name.len() <= 259 && a.marketplace.len() <= 259);
                assert!(a.version.as_ref().is_none_or(|v| v.len() <= 67));
                assert!(
                    a.description
                        .as_ref()
                        .is_none_or(|d| d.len() <= 2003 && !d.contains('\u{1b}'))
                );
                assert!(!a.installed);
                assert_eq!(a.cost, None);
            }
        }
        let details = parse_plugin_details(&String::from_utf8_lossy(input));
        for c in &details.components {
            assert!(c.name.len() <= 203, "{}", c.name.len());
            assert!(!c.name.contains('\n'));
        }
    }
}
