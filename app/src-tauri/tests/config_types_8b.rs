// Items of the host's config folder are imported by module glob, so where each one lives stays
// free inside it.
#![allow(unused_imports)]

mod config_common;

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use std::time::Duration;

use config_common::*;
use peroun_config::{ItemKind, Level};
use peroun_lib::config::overview::{OverviewDeps, overview_with};
use peroun_lib::config::types::*;
use serde_json::{Value, json};

const SPEC: &str = "../../docs/specs/2027-01-03-agent-configuration-follow-up.md";

const PLAN_8: [&str; 3] = ["MAX_RUN_SECS", "MAX_RUN_OUTPUT_BYTES", "RUN_KILL_GRACE"];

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
whole!(u8, u16, u32, u64, usize, i32, i64);

impl Amount for Duration {
    fn amount(self) -> u64 {
        u64::try_from(self.as_millis()).unwrap()
    }
}

fn n<T: Amount>(v: T) -> u64 {
    v.amount()
}

struct Row {
    limit: String,
    constants: Vec<String>,
    host: bool,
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

// Digits glued to a letter ("P8-S2", "M3") are names, not numbers.
fn numbers(s: &str) -> Vec<u64> {
    let chars: Vec<char> = plain(s).chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let named = i > 0 && chars[i - 1].is_ascii_alphanumeric();
        if !chars[i].is_ascii_digit() || named {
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
    rest[..end]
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
            Row {
                limit: cells[1].to_string(),
                constants: code_spans(cells[2]),
                host: cells[2].contains("(host"),
            }
        })
        .collect()
}

// Each new host constant, the place of its number in its row's Limit cell, and its value.
fn host_numbers() -> Vec<(&'static str, usize, u64)> {
    vec![
        ("MAX_IMPORT_BYTES_TOTAL", 0, n(MAX_IMPORT_BYTES_TOTAL)),
        ("OUTSIDE_POLL_MS", 0, n(OUTSIDE_POLL_MS)),
        ("OUTSIDE_SETTLE_POLLS", 1, n(OUTSIDE_SETTLE_POLLS)),
        ("MAX_WATCHED_FOLDERS", 0, n(MAX_WATCHED_FOLDERS)),
        ("MAX_SAMPLE_HISTORY", 0, n(MAX_SAMPLE_HISTORY)),
        ("MAX_FUNC_CONTEXT_BYTES", 0, n(MAX_FUNC_CONTEXT_BYTES)),
        ("MAX_DELETED_LISTED", 0, n(MAX_DELETED_LISTED)),
        ("MAX_PROFILE_NAME_CHARS", 1, n(MAX_PROFILE_NAME_CHARS)),
    ]
}

#[test]
fn config_limits_match_the_spec() {
    let rows = limit_rows(&spec());
    let in_table: BTreeSet<String> = rows
        .iter()
        .filter(|r| r.host)
        .flat_map(|r| r.constants.iter())
        .filter(|c| !c.contains("::") && !PLAN_8.contains(&c.as_str()))
        .cloned()
        .collect();
    let checked: BTreeSet<String> = host_numbers()
        .iter()
        .map(|(c, _, _)| c.to_string())
        .collect();
    assert_eq!(
        in_table, checked,
        "every new host limit of the spec's table is checked here"
    );
    for (name, place, value) in host_numbers() {
        let row = rows
            .iter()
            .find(|r| r.constants.iter().any(|c| c == name))
            .unwrap_or_else(|| panic!("{name} is in the table"));
        assert_eq!(
            Some(&value),
            numbers(&row.limit).get(place),
            "{name} against {:?}",
            row.limit
        );
    }
    assert_eq!(n(MAX_IMPORT_BYTES_TOTAL), 16_777_216);
    assert_eq!(n(OUTSIDE_POLL_MS), 5_000);
    assert_eq!(n(OUTSIDE_SETTLE_POLLS), 2);
    assert_eq!(n(MAX_WATCHED_FOLDERS), 64);
    assert_eq!(n(MAX_SAMPLE_HISTORY), 2_000);
    assert_eq!(n(MAX_FUNC_CONTEXT_BYTES), 80);
    assert_eq!(n(MAX_DELETED_LISTED), 1_000);
    assert_eq!(n(MAX_PROFILE_NAME_CHARS), 64);

    let text_row = rows
        .iter()
        .find(|r| {
            r.constants
                .iter()
                .any(|c| c == "peroun_edit::text::TEXT_LIMIT")
        })
        .expect("the imported file row");
    assert_eq!(
        Some(&n(peroun_edit::text::TEXT_LIMIT)),
        numbers(&text_row.limit).first()
    );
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

fn item(plugin: Option<&str>, parent: Option<&str>, spec: Option<&str>) -> ConfigItem {
    ConfigItem {
        id: "plg-1".into(),
        level: Level::User,
        kind: ItemKind::SkillFile,
        name: "fake-plugin:fake-skill".into(),
        path: "/fake/dot-claude/plugins/fake/skills/fake-skill/run.sh".into(),
        description: None,
        problem: None,
        read_only: Some("Fake read-only line".into()),
        shadowed_by: None,
        plugin: plugin.map(Into::into),
        parent: parent.map(Into::into),
        import_spec: spec.map(Into::into),
    }
}

fn backup() -> Backup {
    Backup {
        id: "b-fake-1".into(),
        ms: 1_000,
        bytes: 12,
    }
}

fn overview_of(w: &World) -> Value {
    let never = |_: &Path| Err("fake: never asked".to_string());
    let deps = OverviewDeps {
        env: &w.env,
        known: &w.known,
        ids: &w.state.ids,
        off: &w.state.off,
        live: &[],
        profiles: &[],
        scratch: &w.base,
        provenance: &never,
        rulings: None,
    };
    let folder = s(&w.project);
    to(overview_with(&deps, Some(&folder)).unwrap())
}

#[test]
fn new_config_types_serialise_in_camel_case() {
    assert_eq!(to(ItemKind::SkillFile), json!("skillFile"));
    assert_eq!(to(ItemKind::Keybindings), json!("keybindings"));

    let plain = to(item(None, None, None));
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
    assert_eq!(keys(&plain), set(&want), "{plain}");
    assert_eq!(plain["kind"], "skillFile");
    for name in ["plugin", "parent", "importSpec"] {
        assert!(plain[name].is_null(), "{name} is sent as null: {plain}");
    }
    let full = to(item(
        Some("fake-plugin@fake-market"),
        Some("cfg-2"),
        Some("@docs/fake.md"),
    ));
    assert_eq!(full["plugin"], "fake-plugin@fake-market");
    assert_eq!(full["parent"], "cfg-2");
    assert_eq!(full["importSpec"], "@docs/fake.md");

    let items = to(PluginItems {
        items: vec![item(Some("fake-plugin@fake-market"), None, None)],
        hooks: vec![],
        status: None,
    });
    assert_eq!(keys(&items), set(&["items", "hooks", "status"]), "{items}");
    assert!(items["status"].is_null());

    let deleted = to(DeletedFile {
        id: "del-fake-1".into(),
        level: Level::Project,
        kind: ItemKind::Agent,
        label: "Fake agent".into(),
        path: "/fake/work/.claude/agents/fake.md".into(),
        backups: vec![backup()],
    });
    let want = ["id", "level", "kind", "label", "path", "backups"];
    assert_eq!(keys(&deleted), set(&want), "{deleted}");
    assert_eq!(deleted["level"], "project");
    assert_eq!(deleted["kind"], "agent");
    assert_eq!(
        deleted["backups"],
        json!([{ "id": "b-fake-1", "ms": 1_000, "bytes": 12 }])
    );

    assert_eq!(
        to(SampleSession {
            key: "k-fake-1".into(),
            label: "Fake session".into()
        }),
        json!({ "key": "k-fake-1", "label": "Fake session" })
    );
    assert_eq!(
        to(SessionSample {
            sample: "{}".into(),
            note: None
        }),
        json!({ "sample": "{}", "note": null })
    );
    assert_eq!(
        to(SessionSample {
            sample: "{}".into(),
            note: Some("Fake note".into())
        })["note"],
        "Fake note"
    );

    for (level, name) in [
        (OtherLevel::System, "system"),
        (OtherLevel::User, "user"),
        (OtherLevel::Project, "project"),
    ] {
        assert_eq!(to(level), json!(name));
    }
    let file = || OtherFile {
        id: "oth-1".into(),
        level: OtherLevel::User,
        label: "config.toml".into(),
        path: "/fake/home/.fake-agent/config.toml".into(),
        exists: true,
        bytes: Some(12),
        problem: None,
    };
    let f = to(file());
    let want = ["id", "level", "label", "path", "exists", "bytes", "problem"];
    assert_eq!(keys(&f), set(&want), "{f}");
    assert_eq!(f["bytes"], 12);
    assert!(f["problem"].is_null());
    let missing = to(OtherFile {
        exists: false,
        bytes: None,
        ..file()
    });
    assert!(missing["bytes"].is_null(), "{missing}");

    let agent = to(OtherAgent {
        id: "codex-acp".into(),
        installed: true,
        files: vec![file()],
        note: None,
    });
    assert_eq!(
        keys(&agent),
        set(&["id", "installed", "files", "note"]),
        "{agent}"
    );
    assert!(agent["note"].is_null());
    let agents = to(OtherAgents { agents: vec![] });
    assert_eq!(agents, json!({ "agents": [] }));
    assert_eq!(
        to(OtherText {
            text: "fake \u{2022}\u{2022}\u{2022}".into(),
            masked: 1,
            cut: false
        }),
        json!({ "text": "fake \u{2022}\u{2022}\u{2022}", "masked": 1, "cut": false })
    );

    assert_eq!(
        to(ConfigSaved::Saved {
            item_id: "cfg-3".into(),
            warning: None
        }),
        json!({ "kind": "saved", "itemId": "cfg-3", "warning": null })
    );
    assert_eq!(
        to(ConfigSaved::Saved {
            item_id: "cfg-3".into(),
            warning: Some("Fake warning".into())
        }),
        json!({ "kind": "saved", "itemId": "cfg-3", "warning": "Fake warning" })
    );

    // Plan 8's code paths send the new fields as null.
    let w = World::new();
    put_json(
        &w.settings_of("project"),
        &json!({ "hooks": { "PreToolUse": hook_group("echo fake-hook") } }),
    );
    put(&w.project.join("CLAUDE.md"), "Fake notes.\n");
    let overview = overview_of(&w);
    let hooks = overview["hooks"].as_array().unwrap();
    assert_eq!(hooks.len(), 1, "{overview}");
    assert!(keys(&hooks[0]).contains("plugin"), "{}", hooks[0]);
    assert!(hooks[0]["plugin"].is_null(), "{}", hooks[0]);
    let items: Vec<&Value> = overview["levels"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|l| l["items"].as_array().unwrap().iter())
        .collect();
    assert!(!items.is_empty(), "{overview}");
    for item in items {
        for name in ["plugin", "parent", "importSpec"] {
            assert!(keys(item).contains(name), "{item}");
            assert!(item[name].is_null(), "{item}");
        }
    }
}
