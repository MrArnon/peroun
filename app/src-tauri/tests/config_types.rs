// Items of the host's config folder are imported by module glob, so where each one lives stays
// free inside it.
#![allow(unused_imports)]

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use std::time::Duration;

use peroun_config::{ItemKind, Level, Problem};
use peroun_lib::config::types::*;
use serde_json::{Value, json};

const SPEC: &str = "../../docs/specs/2026-12-30-agent-configuration.md";

trait Amount {
    fn amount(self) -> u64;
}

macro_rules! whole {
    ($($t:ty),*) => {$(impl Amount for $t {
        fn amount(self) -> u64 {
            u64::try_from(self).expect("a limit is not negative")
        }
    })*};
}
whole!(u16, u32, u64, usize, i32, i64);

impl Amount for Duration {
    fn amount(self) -> u64 {
        assert_eq!(self.subsec_nanos(), 0, "a whole number of seconds");
        self.as_secs()
    }
}

fn n<T: Amount>(v: T) -> u64 {
    v.amount()
}

struct Row {
    limit: String,
    constants: Vec<String>,
    tag: Option<&'static str>,
}

fn spec() -> String {
    fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(SPEC)).expect("the spec reads")
}

fn code_spans(s: &str) -> Vec<String> {
    s.split('`')
        .skip(1)
        .step_by(2)
        .map(str::to_string)
        .collect()
}

fn plain(s: &str) -> String {
    s.split('`').step_by(2).collect::<Vec<_>>().join(" ")
}

fn numbers(s: &str) -> Vec<u64> {
    let chars: Vec<char> = plain(s).chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if !chars[i].is_ascii_digit() {
            i += 1;
            continue;
        }
        let mut digits = String::new();
        while i < chars.len() {
            let c = chars[i];
            let joined = c == ',' && chars.get(i + 1).is_some_and(char::is_ascii_digit);
            if c.is_ascii_digit() {
                digits.push(c);
            } else if !joined {
                break;
            }
            i += 1;
        }
        out.push(digits.parse().unwrap());
    }
    out
}

fn limit_rows(spec: &str) -> Vec<Row> {
    let start = spec
        .find("\n### Limits\n")
        .expect("the spec has a Limits section");
    let rest = &spec[start + 1..];
    let end = rest.find("\n## ").unwrap_or(rest.len());
    let rows: Vec<Row> = rest[..end]
        .lines()
        .filter(|l| l.starts_with("| ") && !l.starts_with("| What") && !l.starts_with("| ---"))
        .map(|line| {
            let cells: Vec<&str> = line
                .trim()
                .trim_matches('|')
                .split('|')
                .map(str::trim)
                .collect();
            assert_eq!(cells.len(), 3, "a Limits row has three cells: {line}");
            let tag = ["(host)", "(sidecar)", "(UI)"]
                .into_iter()
                .find(|t| cells[2].contains(t));
            Row {
                limit: cells[1].to_string(),
                constants: code_spans(cells[2]),
                tag,
            }
        })
        .collect();
    assert!(rows.len() > 20, "the Limits table was found");
    rows
}

fn host_numbers() -> Vec<(&'static str, usize, u64)> {
    vec![
        ("MAX_OFF_HOOKS", 0, n(MAX_OFF_HOOKS)),
        ("MAX_PEROUN_CONFIG_BYTES", 1, n(MAX_PEROUN_CONFIG_BYTES)),
        ("MAX_RUN_SECS", 0, n(MAX_RUN_SECS)),
        ("RUN_KILL_GRACE", 1, n(RUN_KILL_GRACE)),
        ("MAX_RUN_OUTPUT_BYTES", 0, n(MAX_RUN_OUTPUT_BYTES)),
        ("MAX_CONFIG_IDS", 0, n(MAX_CONFIG_IDS)),
        ("MAX_PREVIEWS", 0, n(MAX_PREVIEWS)),
        ("PREVIEW_TTL", 1, n(PREVIEW_TTL)),
        ("BACKUPS_PER_FILE", 0, n(BACKUPS_PER_FILE)),
        ("MAX_BACKUP_BYTES", 1, n(MAX_BACKUP_BYTES)),
        ("MAX_CONFIRM_CHARS", 0, n(MAX_CONFIRM_CHARS)),
        ("MAX_CONFIRM_LINES", 1, n(MAX_CONFIRM_LINES)),
        ("MIN_MASKED_VALUE_CHARS", 0, n(MIN_MASKED_VALUE_CHARS)),
    ]
}

#[test]
fn config_limits_match_the_spec() {
    let rows = limit_rows(&spec());
    let in_table: BTreeSet<String> = rows
        .iter()
        .filter(|r| r.tag == Some("(host)"))
        .flat_map(|r| r.constants.iter())
        .filter(|c| !c.contains("::"))
        .cloned()
        .collect();
    let checked: BTreeSet<String> = host_numbers()
        .iter()
        .map(|(c, _, _)| c.to_string())
        .collect();
    assert_eq!(
        in_table, checked,
        "every host limit of the spec's table is checked here"
    );

    for (name, place, value) in host_numbers() {
        let row = rows
            .iter()
            .find(|r| r.constants.iter().any(|c| c == name))
            .unwrap_or_else(|| panic!("{name} is in the table"));
        let found = numbers(&row.limit);
        assert_eq!(
            Some(&value),
            found.get(place),
            "{name} against {:?}",
            row.limit
        );
    }

    let mask_row = rows
        .iter()
        .find(|r| r.constants.iter().any(|c| c == "peroun_cli::mcp::MASK"))
        .expect("the masked value row");
    assert_eq!(peroun_cli::mcp::MASK, code_spans(&mask_row.limit)[0]);
    let text_row = rows
        .iter()
        .find(|r| {
            r.constants
                .iter()
                .any(|c| c == "peroun_edit::text::TEXT_LIMIT")
        })
        .expect("the Markdown size row");
    assert_eq!(
        Some(&n(peroun_edit::text::TEXT_LIMIT)),
        numbers(&text_row.limit).first()
    );
}

#[test]
fn code_key_lists_hold_the_ruled_minimum() {
    for name in [
        "SSH_AUTH_SOCK",
        "SSH_AGENT_PID",
        "GPG_AGENT_INFO",
        "_AGENT_SOCK",
    ] {
        assert!(RUN_DROP_VARS.contains(&name), "RUN_DROP_VARS holds {name}");
    }
}

#[test]
fn secret_tests_are_public() {
    use peroun_cli::mcp::{is_secret_name, is_secret_value};
    let jwt = "eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiJmYWtlLXN1YmplY3QifQ.ZmFrZS1zaWduYXR1cmUtZmFrZQ";
    assert!(is_secret_name("API_TOKEN"));
    assert!(is_secret_value(jwt));
    assert!(is_secret_value("https://user:pw@alpha.test"));
    assert!(!is_secret_name("PATH"));
    assert!(!is_secret_value("/tmp/alpha"));
}

fn keys(v: &Value) -> BTreeSet<&str> {
    v.as_object()
        .unwrap_or_else(|| panic!("an object: {v}"))
        .keys()
        .map(String::as_str)
        .collect()
}

fn set<'a>(names: &[&'a str]) -> BTreeSet<&'a str> {
    names.iter().copied().collect()
}

fn to(v: impl serde::Serialize) -> Value {
    serde_json::to_value(v).unwrap()
}

fn problem() -> Problem {
    Problem {
        path: "permissions.allow.0".to_string(),
        message: "Fake problem".to_string(),
    }
}

fn item() -> ConfigItem {
    ConfigItem {
        id: "cfg-1".into(),
        level: Level::CommandLine,
        kind: ItemKind::OutputStyle,
        name: "fake-style".into(),
        path: "/fake/dot-claude/output-styles/fake-style.md".into(),
        description: Some("Fake description".into()),
        problem: None,
        read_only: None,
        shadowed_by: Some(Level::Project),
        plugin: None,
        parent: None,
        import_spec: None,
    }
}

#[test]
fn config_types_serialise_in_camel_case() {
    let levels = [
        (Level::Managed, "managed"),
        (Level::CommandLine, "commandLine"),
        (Level::Local, "local"),
        (Level::Project, "project"),
        (Level::User, "user"),
    ];
    for (level, name) in levels {
        assert_eq!(to(level), json!(name));
    }
    let kinds = [
        (ItemKind::Settings, "settings"),
        (ItemKind::Instructions, "instructions"),
        (ItemKind::Memory, "memory"),
        (ItemKind::Agent, "agent"),
        (ItemKind::Command, "command"),
        (ItemKind::Skill, "skill"),
        (ItemKind::OutputStyle, "outputStyle"),
    ];
    for (kind, name) in kinds {
        assert_eq!(to(kind), json!(name));
    }

    let v = to(item());
    let want = [
        "id",
        "level",
        "kind",
        "name",
        "path",
        "description",
        "problem",
        "readOnly",
        "shadowedBy",
        "plugin",
        "parent",
        "importSpec",
    ];
    assert_eq!(keys(&v), set(&want), "{v}");
    assert!(v["plugin"].is_null() && v["parent"].is_null() && v["importSpec"].is_null());
    assert_eq!(v["level"], "commandLine");
    assert_eq!(v["kind"], "outputStyle");
    assert_eq!(v["shadowedBy"], "project");
    assert!(v["readOnly"].is_null());

    let info = to(LevelInfo {
        level: Level::User,
        root: Some("/fake/dot-claude".into()),
        read_only: Some("Fake read-only line".into()),
        items: vec![item()],
        truncated: 2,
        unreadable: 1,
    });
    let want = [
        "level",
        "root",
        "readOnly",
        "items",
        "truncated",
        "unreadable",
    ];
    assert_eq!(keys(&info), set(&want), "{info}");
    assert_eq!(info["truncated"], 2);

    assert_eq!(
        to(Masked::Plain {
            value: json!(["Bash(fake:*)"])
        }),
        json!({ "kind": "plain", "value": ["Bash(fake:*)"] })
    );
    assert_eq!(to(Masked::Hidden), json!({ "kind": "hidden" }));
    assert_eq!(
        to(Masked::Partly {
            text: "fake \u{2022}\u{2022}\u{2022}".into()
        }),
        json!({ "kind": "partly", "text": "fake \u{2022}\u{2022}\u{2022}" })
    );

    let row = || SettingRow {
        path: "permissions.defaultMode".into(),
        level: Level::Local,
        value: Masked::Hidden,
        overridden: true,
    };
    let r = to(row());
    assert_eq!(
        keys(&r),
        set(&["path", "level", "value", "overridden"]),
        "{r}"
    );
    let view = to(SettingsView {
        level: Level::Project,
        item_id: Some("cfg-2".into()),
        base_hash: None,
        rows: vec![row()],
        problem: None,
        secret: true,
    });
    let want = ["level", "itemId", "baseHash", "rows", "problem", "secret"];
    assert_eq!(keys(&view), set(&want), "{view}");

    let overview = to(ConfigOverview {
        folder: Some("/fake/work".into()),
        levels: vec![],
        settings: vec![],
        effective: vec![row()],
        hooks: vec![],
        all_hooks_off: vec![Level::User],
        provenance: None,
        status: Some("Fake status".into()),
        command_line: None,
    });
    let want = [
        "folder",
        "levels",
        "settings",
        "effective",
        "hooks",
        "allHooksOff",
        "provenance",
        "status",
        "commandLine",
    ];
    assert_eq!(keys(&overview), set(&want), "{overview}");
    assert_eq!(overview["allHooksOff"], json!(["user"]));

    let reach = || Reach {
        sessions: 2,
        restart: 1,
        categories: vec!["hooks".into()],
    };
    assert_eq!(
        to(reach()),
        json!({ "sessions": 2, "restart": 1, "categories": ["hooks"] })
    );
    assert_eq!(
        to(problem()),
        json!({ "path": "permissions.allow.0", "message": "Fake problem" })
    );

    let diff = peroun_git::FileDiff {
        path: "settings.json".to_string(),
        status: peroun_git::ChangeStatus::Modified,
        binary: false,
        too_large: false,
        hunks: vec![],
    };
    let preview = to(Preview {
        preview_id: Some("p-fake-1".into()),
        label: "Fake label".into(),
        path: "/fake/dot-claude/settings.json".into(),
        diff: diff.into(),
        problems: vec![problem()],
        warnings: vec!["Fake warning".into()],
        commands: vec!["hooks.Stop: echo fake".into()],
        reach: reach(),
    });
    let want = [
        "previewId",
        "label",
        "path",
        "diff",
        "problems",
        "warnings",
        "commands",
        "reach",
    ];
    assert_eq!(keys(&preview), set(&want), "{preview}");
    assert_eq!(
        keys(&preview["diff"]),
        set(&["path", "status", "binary", "tooLarge", "hunks"])
    );

    assert_eq!(
        to(ConfigSaved::Saved {
            item_id: "cfg-3".into(),
            warning: None,
        }),
        json!({ "kind": "saved", "itemId": "cfg-3", "warning": null })
    );
    assert_eq!(to(ConfigSaved::Conflict), json!({ "kind": "conflict" }));
    assert_eq!(to(ConfigSaved::Cancelled), json!({ "kind": "cancelled" }));
    assert_eq!(
        to(ConfigSaved::Invalid {
            problems: vec![problem()]
        }),
        json!({ "kind": "invalid", "problems": [{ "path": "permissions.allow.0", "message": "Fake problem" }] })
    );
    assert_eq!(
        to(Backup {
            id: "b-fake-1".into(),
            ms: 1_000,
            bytes: 12
        }),
        json!({ "id": "b-fake-1", "ms": 1_000, "bytes": 12 })
    );

    let target: ConfigTarget =
        serde_json::from_value(json!({ "level": "commandLine", "folder": null })).unwrap();
    assert_eq!(target.level, Level::CommandLine);
    assert!(target.folder.is_none());
    let target: ConfigTarget =
        serde_json::from_value(json!({ "level": "local", "folder": "/fake/work" })).unwrap();
    assert_eq!(target.level, Level::Local);
    assert!(target.folder.is_some());

    let hook: HookInput = serde_json::from_value(
        json!({ "event": "PreToolUse", "matcher": null, "command": null, "timeout": 30 }),
    )
    .unwrap();
    assert_eq!(hook.event, "PreToolUse");
    assert!(hook.matcher.is_none() && hook.command.is_none());
    assert_eq!(hook.timeout, Some(30));

    let edits = [
        json!({ "op": "set", "path": ["model"], "value": "fake-model" }),
        json!({ "op": "remove", "path": ["model"] }),
        json!({ "op": "insert", "path": ["permissions", "allow"], "index": 0, "value": "Read" }),
        json!({ "op": "removeAt", "path": ["permissions", "allow"], "index": 1 }),
        json!({ "op": "move", "path": ["permissions", "deny"], "from": 0, "to": 2 }),
        json!({ "op": "replaceHidden", "path": ["env", "FAKE_TOKEN"], "value": "fake-new" }),
    ];
    for edit in edits {
        assert!(
            serde_json::from_value::<SettingsEdit>(edit.clone()).is_ok(),
            "{edit}"
        );
    }
    let snake = json!({ "op": "remove_at", "path": ["permissions", "allow"], "index": 1 });
    assert!(serde_json::from_value::<SettingsEdit>(snake).is_err());
}
