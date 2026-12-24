use std::time::Duration;

use peroun_cli::command::{Access, CliCommand, InvalidInput, Name, PluginId, Scope, Source};
use serde_json::json;

const KEYCHAIN_ONLY: &str = "secret values must go through the keychain";

fn strs(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| s.to_string()).collect()
}

fn id(s: &str) -> PluginId {
    PluginId::parse(s).unwrap()
}

fn name(s: &str) -> Name {
    Name::parse(s).unwrap()
}

fn source(s: &str) -> Source {
    Source::parse(s).unwrap()
}

fn add_json() -> CliCommand {
    CliCommand::mcp_add_json(
        name("srv"),
        &json!({"type": "http", "url": "https://x.invalid"}),
        Scope::User,
    )
    .unwrap()
}

fn every_command() -> Vec<CliCommand> {
    vec![
        CliCommand::PluginList { available: false },
        CliCommand::PluginList { available: true },
        CliCommand::PluginDetails { id: id("a@m") },
        CliCommand::PluginInstall {
            id: id("a@m"),
            scope: Scope::User,
        },
        CliCommand::PluginUninstall {
            id: id("a@m"),
            scope: Scope::User,
        },
        CliCommand::PluginEnable {
            id: id("a@m"),
            scope: None,
        },
        CliCommand::PluginDisable {
            id: id("a@m"),
            scope: Some(Scope::Local),
        },
        CliCommand::PluginUpdate {
            id: id("a@m"),
            scope: None,
        },
        CliCommand::MarketplaceList,
        CliCommand::MarketplaceAdd {
            source: source("owner/repo"),
        },
        CliCommand::MarketplaceRemove { name: name("m") },
        CliCommand::MarketplaceUpdate { name: None },
        CliCommand::MarketplaceUpdate {
            name: Some(name("m")),
        },
        CliCommand::McpList,
        CliCommand::McpGet { name: name("srv") },
        add_json(),
        CliCommand::McpRemove {
            name: name("srv"),
            scope: Scope::Project,
        },
    ]
}

fn json_flags(args: &[String]) -> usize {
    args.iter().filter(|a| *a == "--json").count()
}

fn assert_no_brand(text: &str) {
    let lower = text.to_lowercase();
    for brand in ["claude", "anthropic"] {
        assert!(!lower.contains(brand), "brand name in {text:?}");
    }
}

#[test]
fn plugin_list_args() {
    assert_eq!(
        CliCommand::PluginList { available: false }.args(),
        strs(&["plugin", "list", "--json"])
    );
    assert_eq!(
        CliCommand::PluginList { available: true }.args(),
        strs(&["plugin", "list", "--json", "--available"])
    );
}

#[test]
fn install_args_carry_scope() {
    let cmd = CliCommand::PluginInstall {
        id: id("a@m"),
        scope: Scope::Project,
    };
    assert_eq!(
        cmd.args(),
        strs(&["plugin", "install", "a@m", "--json", "--scope", "project"])
    );

    assert_eq!(Scope::User.as_arg(), "user");
    assert_eq!(Scope::Project.as_arg(), "project");
    assert_eq!(Scope::Local.as_arg(), "local");
    assert_eq!(serde_json::to_string(&Scope::Local).unwrap(), "\"local\"");
    assert_eq!(
        serde_json::from_str::<Scope>("\"project\"").unwrap(),
        Scope::Project
    );
}

#[test]
fn enable_without_scope_has_no_scope_flag() {
    let enable = CliCommand::PluginEnable {
        id: id("a@m"),
        scope: None,
    };
    assert_eq!(enable.args(), strs(&["plugin", "enable", "a@m", "--json"]));

    let local = CliCommand::PluginEnable {
        id: id("a@m"),
        scope: Some(Scope::Local),
    };
    assert_eq!(
        local.args(),
        strs(&["plugin", "enable", "a@m", "--json", "--scope", "local"])
    );
    assert!(
        local
            .args()
            .ends_with(&strs(&["--json", "--scope", "local"]))
    );

    let update = CliCommand::PluginUpdate {
        id: id("a@m"),
        scope: None,
    };
    assert_eq!(update.args(), strs(&["plugin", "update", "a@m", "--json"]));
    assert!(!update.args().contains(&"--scope".to_string()));

    let update_local = CliCommand::PluginUpdate {
        id: id("a@m"),
        scope: Some(Scope::Local),
    };
    assert_eq!(
        update_local.args(),
        strs(&["plugin", "update", "a@m", "--json", "--scope", "local"])
    );
}

#[test]
fn json_forms_used() {
    let cases = [
        (
            CliCommand::PluginUninstall {
                id: id("a@m"),
                scope: Scope::User,
            },
            strs(&["plugin", "uninstall", "a@m", "--json", "--scope", "user"]),
        ),
        (
            CliCommand::PluginDisable {
                id: id("a@m"),
                scope: None,
            },
            strs(&["plugin", "disable", "a@m", "--json"]),
        ),
        (
            CliCommand::PluginDisable {
                id: id("a@m"),
                scope: Some(Scope::Project),
            },
            strs(&["plugin", "disable", "a@m", "--json", "--scope", "project"]),
        ),
        (
            CliCommand::MarketplaceList,
            strs(&["plugin", "marketplace", "list", "--json"]),
        ),
        (
            CliCommand::MarketplaceAdd {
                source: source("owner/repo#v1"),
            },
            strs(&["plugin", "marketplace", "add", "owner/repo#v1", "--json"]),
        ),
        (
            CliCommand::MarketplaceRemove { name: name("m") },
            strs(&["plugin", "marketplace", "remove", "m", "--json"]),
        ),
    ];
    for (cmd, expected) in cases {
        let args = cmd.args();
        assert_eq!(json_flags(&args), 1, "{cmd:?}");
        assert_eq!(args, expected, "{cmd:?}");
    }

    let plain = [
        (
            CliCommand::PluginDetails { id: id("a@m") },
            strs(&["plugin", "details", "a@m"]),
        ),
        (CliCommand::McpList, strs(&["mcp", "list"])),
        (
            CliCommand::McpGet { name: name("srv") },
            strs(&["mcp", "get", "srv"]),
        ),
        (
            CliCommand::McpRemove {
                name: name("srv"),
                scope: Scope::Local,
            },
            strs(&["mcp", "remove", "--scope", "local", "srv"]),
        ),
    ];
    for (cmd, expected) in plain {
        let args = cmd.args();
        assert_eq!(json_flags(&args), 0, "{cmd:?}");
        assert_eq!(args, expected, "{cmd:?}");
    }
}

#[test]
fn marketplace_update_all_and_one() {
    assert_eq!(
        CliCommand::MarketplaceUpdate { name: None }.args(),
        strs(&["plugin", "marketplace", "update"])
    );
    assert_eq!(
        CliCommand::MarketplaceUpdate {
            name: Some(name("m"))
        }
        .args(),
        strs(&["plugin", "marketplace", "update", "m", "--json"])
    );
}

#[test]
fn mcp_add_json_args() {
    let cmd = add_json();
    let args = cmd.args();
    assert_eq!(
        args,
        strs(&["mcp", "add-json", "--scope", "user", "srv", "-"])
    );
    assert_eq!(
        cmd.stdin(),
        Some(br#"{"type":"http","url":"https://x.invalid"}"#.to_vec())
    );
    for arg in &args {
        assert!(!arg.contains("x.invalid"), "JSON leaked into argv: {arg:?}");
        assert!(!arg.contains('{'), "JSON leaked into argv: {arg:?}");
    }

    let project = CliCommand::mcp_add_json(
        name("srv"),
        &json!({"type": "stdio", "command": "node", "args": ["server.js"]}),
        Scope::Project,
    )
    .unwrap();
    assert_eq!(
        project.args(),
        strs(&["mcp", "add-json", "--scope", "project", "srv", "-"])
    );
    let fed: serde_json::Value = serde_json::from_slice(&project.stdin().unwrap()).unwrap();
    assert_eq!(
        fed,
        json!({"type": "stdio", "command": "node", "args": ["server.js"]})
    );
    assert!(!project.args().iter().any(|a| a.contains("server.js")));

    for other in every_command() {
        if matches!(other, CliCommand::McpAddJson(_)) {
            continue;
        }
        assert_eq!(other.stdin(), None, "{other:?}");
    }
}

#[test]
fn mcp_add_json_refuses_env_and_headers() {
    let refused = [
        json!({"type": "stdio", "command": "node", "env": {"API_KEY": "sk-test-0000"}}),
        json!({"type": "stdio", "command": "node", "env": {}}),
        json!({"type": "http", "url": "https://x.invalid", "headers": {"Authorization": "Bearer fake-pass-long"}}),
        json!([{"type": "http", "url": "https://x.invalid"}]),
        json!("https://x.invalid"),
        json!(null),
    ];
    for value in refused {
        let err = CliCommand::mcp_add_json(name("srv"), &value, Scope::User).unwrap_err();
        assert_eq!(err, InvalidInput(KEYCHAIN_ONLY), "{value}");
        let shown = err.to_string();
        assert_eq!(shown, KEYCHAIN_ONLY);
        assert!(!shown.contains("sk-test"));
        assert!(!shown.contains("fake-pass"));
        assert_no_brand(&shown);
    }
}

#[test]
fn plugin_id_validation() {
    let simple = id("a@m");
    assert_eq!(simple.as_str(), "a@m");
    assert_eq!(simple.name(), "a");
    assert_eq!(simple.marketplace(), "m");

    let mixed = id("a.b-c_d@m-1");
    assert_eq!(mixed.as_str(), "a.b-c_d@m-1");
    assert_eq!(mixed.name(), "a.b-c_d");
    assert_eq!(mixed.marketplace(), "m-1");

    let longest = format!("{}@{}", "a".repeat(128), "m".repeat(128));
    assert_eq!(id(&longest).as_str(), longest);

    let long_name = format!("{}@m", "a".repeat(129));
    let long_market = format!("a@{}", "m".repeat(129));
    let refused = [
        "-a@m",
        "a",
        "a@b@c",
        "a@",
        "@m",
        "a b@m",
        "a@m\u{202e}",
        "a@-m",
        "a@m\n",
        "_a@m",
        "",
        long_name.as_str(),
        long_market.as_str(),
    ];
    for s in refused {
        assert_eq!(
            PluginId::parse(s),
            Err(InvalidInput("not a plugin id")),
            "{s:?}"
        );
    }
    assert_eq!(
        InvalidInput("not a plugin id").to_string(),
        "not a plugin id"
    );
}

#[test]
fn name_validation() {
    for s in ["srv", "plugin:x:y", "a.b-c", "A9_z"] {
        assert_eq!(name(s).as_str(), s);
    }
    let longest = "n".repeat(128);
    assert_eq!(name(&longest).as_str(), longest);

    let too_long = "n".repeat(129);
    let refused = [
        "-srv",
        "srv\n",
        "",
        too_long.as_str(),
        "s rv",
        ":srv",
        "srv\u{202e}",
        "srv/x",
        "\nsrv",
    ];
    for s in refused {
        assert_eq!(
            Name::parse(s),
            Err(InvalidInput("not a valid name")),
            "{s:?}"
        );
    }
}

#[test]
fn source_validation() {
    for s in [
        "owner/repo#v1",
        "./my market",
        "https://example.invalid/m.json",
    ] {
        assert_eq!(source(s).as_str(), s);
    }
    let longest = "s".repeat(2048);
    assert_eq!(source(&longest).as_str(), longest);

    let too_long = "s".repeat(2049);
    let refused = [
        "-x",
        " x",
        "x ",
        "x\ny",
        "x\u{202e}",
        too_long.as_str(),
        "",
        "\tx",
        "x\ty",
        "x\ry",
        "x\u{1b}[31my",
        "x\u{7f}",
        "x\u{85}y",
        "x\u{200b}y",
        "x\u{2066}y",
        "x\u{2060}y",
        "\u{feff}x",
    ];
    for s in refused {
        assert_eq!(
            Source::parse(s),
            Err(InvalidInput("not a valid source")),
            "{s:?}"
        );
    }
}

#[test]
fn access_and_timeouts() {
    let secs = Duration::from_secs;
    let cases = [
        (
            CliCommand::PluginList { available: false },
            Access::Read,
            20,
        ),
        (CliCommand::PluginList { available: true }, Access::Read, 20),
        (
            CliCommand::PluginDetails { id: id("a@m") },
            Access::Read,
            20,
        ),
        (CliCommand::MarketplaceList, Access::Read, 20),
        (CliCommand::McpList, Access::Read, 60),
        (CliCommand::McpGet { name: name("srv") }, Access::Read, 20),
        (
            CliCommand::PluginInstall {
                id: id("a@m"),
                scope: Scope::User,
            },
            Access::Write,
            300,
        ),
        (
            CliCommand::PluginUninstall {
                id: id("a@m"),
                scope: Scope::User,
            },
            Access::Write,
            120,
        ),
        (
            CliCommand::PluginEnable {
                id: id("a@m"),
                scope: None,
            },
            Access::Write,
            120,
        ),
        (
            CliCommand::PluginDisable {
                id: id("a@m"),
                scope: Some(Scope::Local),
            },
            Access::Write,
            120,
        ),
        (
            CliCommand::PluginUpdate {
                id: id("a@m"),
                scope: None,
            },
            Access::Write,
            300,
        ),
        (
            CliCommand::PluginUpdate {
                id: id("a@m"),
                scope: Some(Scope::Project),
            },
            Access::Write,
            300,
        ),
        (
            CliCommand::MarketplaceAdd {
                source: source("owner/repo"),
            },
            Access::Write,
            300,
        ),
        (
            CliCommand::MarketplaceRemove { name: name("m") },
            Access::Write,
            120,
        ),
        (
            CliCommand::MarketplaceUpdate { name: None },
            Access::Write,
            300,
        ),
        (
            CliCommand::MarketplaceUpdate {
                name: Some(name("m")),
            },
            Access::Write,
            300,
        ),
        (add_json(), Access::Write, 120),
        (
            CliCommand::McpRemove {
                name: name("srv"),
                scope: Scope::User,
            },
            Access::Write,
            120,
        ),
    ];
    for (cmd, access, timeout) in cases {
        assert_eq!(cmd.access(), access, "{cmd:?}");
        assert_eq!(cmd.timeout(), secs(timeout), "{cmd:?}");
    }
}
