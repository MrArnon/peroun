use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use peroun_config::ItemKind;
use peroun_config::applies::{Applies, Category, applies, changed};
use peroun_config::limits::*;
use serde_json::{Value, json};

const SPEC: &str = "../../docs/specs/2027-01-03-agent-configuration-follow-up.md";

// Plan 8's constants the follow-up table names again; Plan 8's own test checks them.
const PLAN_8: [&str; 9] = [
    "MAX_SETTINGS_BYTES",
    "MAX_ITEMS_PER_KIND",
    "MAX_PATH_CHARS",
    "MAX_SAMPLE_BYTES",
    "MAX_ENV_VALUE_CHARS",
    "MAX_JSON_DEPTH",
    "MAX_RUN_SECS",
    "MAX_RUN_OUTPUT_BYTES",
    "RUN_KILL_GRACE",
];

struct Row {
    limit: String,
    constants: Vec<String>,
    host: bool,
    ui: bool,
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

// Numbers of a Limit cell, thousands separators joined; digits glued to a letter ("P8-S2", "E4")
// are names, not numbers.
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
            Row {
                limit: cells[1].to_string(),
                constants: code_spans(cells[2]),
                host: cells[2].contains("(host"),
                ui: cells[2].contains("(UI)"),
            }
        })
        .collect();
    assert!(rows.len() > 15, "the Limits table was found");
    rows
}

// Each new crate constant, the place of its number in its row's Limit cell, and its value.
fn crate_numbers() -> Vec<(&'static str, usize, u64)> {
    vec![
        ("MAX_PLUGINS", 0, MAX_PLUGINS as u64),
        ("MAX_SKILL_FILES", 0, MAX_SKILL_FILES as u64),
        ("MAX_SKILL_DEPTH", 1, MAX_SKILL_DEPTH as u64),
        ("MAX_IMPORT_DEPTH", 0, MAX_IMPORT_DEPTH as u64),
        ("MAX_IMPORTS", 1, MAX_IMPORTS as u64),
        ("MAX_OTHER_FILES", 0, MAX_OTHER_FILES as u64),
        ("MAX_OTHER_FILE_BYTES", 0, MAX_OTHER_FILE_BYTES as u64),
        ("MAX_WATCHED_FILES", 0, MAX_WATCHED_FILES as u64),
    ]
}

#[test]
fn config_limits_match_the_spec() {
    let rows = limit_rows(&spec());
    let in_table: BTreeSet<String> = rows
        .iter()
        .filter(|r| !r.host && !r.ui)
        .flat_map(|r| r.constants.iter())
        .filter(|c| !c.contains("::") && !PLAN_8.contains(&c.as_str()))
        .cloned()
        .collect();
    let checked: BTreeSet<String> = crate_numbers()
        .iter()
        .map(|(n, _, _)| n.to_string())
        .collect();
    assert_eq!(
        in_table, checked,
        "every new crate limit of the spec's table is checked here"
    );

    for (name, place, value) in crate_numbers() {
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

    assert_eq!(MAX_PLUGINS, 100);
    assert_eq!(MAX_SKILL_FILES, 200);
    assert_eq!(MAX_SKILL_DEPTH, 4);
    assert_eq!(MAX_IMPORT_DEPTH, 4);
    assert_eq!(MAX_IMPORTS, 100);
    assert_eq!(MAX_OTHER_FILES, 50);
    assert_eq!(MAX_OTHER_FILE_BYTES, 1_048_576);
    assert_eq!(MAX_WATCHED_FILES, 5_000);

    // Plan 8's rows the follow-up names again keep their values.
    let again = [
        ("A plugin's manifest", 0, MAX_SETTINGS_BYTES as u64),
        ("A plugin's items of one kind", 0, MAX_ITEMS_PER_KIND as u64),
        ("Imports followed", 2, MAX_PATH_CHARS as u64),
        ("A session sample", 0, MAX_SAMPLE_BYTES as u64),
        ("A key moved", 1, MAX_ENV_VALUE_CHARS as u64),
        ("`keybindings.json`", 0, MAX_SETTINGS_BYTES as u64),
        ("`keybindings.json`", 1, MAX_JSON_DEPTH as u64),
    ];
    let table = spec();
    for (what, place, value) in again {
        let line = table
            .lines()
            .find(|l| l.starts_with(&format!("| {what}")))
            .unwrap_or_else(|| panic!("the row {what}"));
        let limit = line.trim().trim_matches('|').split('|').nth(1).unwrap();
        assert_eq!(Some(&value), numbers(limit).get(place), "{what}");
    }
}

// The "Never listed" column of the spec's Other agents table.
fn never_listed(spec: &str) -> BTreeSet<String> {
    let start = spec
        .find("\n### Other agents' files")
        .expect("the spec has the Other agents table");
    let rest = &spec[start + 1..];
    let end = rest.find("\n## ").unwrap_or(rest.len());
    let rows: Vec<&str> = rest[..end]
        .lines()
        .filter(|l| l.starts_with("| `"))
        .collect();
    assert_eq!(rows.len(), 7, "seven agents: {rows:#?}");
    rows.iter()
        .flat_map(|l| {
            let last = l.trim().trim_matches('|').split('|').next_back().unwrap();
            code_spans(last)
        })
        .map(|n| n.to_lowercase())
        .collect()
}

#[test]
fn named_lists_hold_the_ruled_entries() {
    let want = never_listed(&spec());
    for name in [
        "auth.json",
        ".env",
        "oauth_creds.json",
        "config.json",
        "mcp-secrets",
        "credentials",
        "device_id",
        "installation_id",
    ] {
        assert!(want.contains(name), "the spec's table names {name}");
    }
    let ours: BTreeSet<String> = SECRET_ONLY_FILES.iter().map(|n| n.to_lowercase()).collect();
    assert_eq!(
        ours, want,
        "SECRET_ONLY_FILES is the table's Never listed column"
    );
    assert!(
        SECRET_ONLY_FILES
            .iter()
            .all(|n| !n.is_empty() && !n.contains('/')),
        "{SECRET_ONLY_FILES:?}"
    );

    let movable: BTreeSet<&str> = MOVABLE_KEYS.iter().copied().collect();
    assert_eq!(
        movable,
        BTreeSet::from(["ANTHROPIC_API_KEY", "ANTHROPIC_AUTH_TOKEN"]),
        "{MOVABLE_KEYS:?}"
    );
    assert_eq!(MOVABLE_KEYS.len(), 2, "each key once: {MOVABLE_KEYS:?}");
}

fn settings_with(key: &str, value: Value) -> Value {
    let mut v = json!({ "model": "fake-model", "env": { "FAKE_VAR": "fake-one" } });
    v[key] = value;
    v
}

#[test]
fn item_kinds_cover_skill_files_and_keybindings() {
    assert_eq!(applies(Category::Keybindings), Applies::Now);
    assert_ne!(ItemKind::SkillFile, ItemKind::Skill);
    assert_ne!(ItemKind::Keybindings, ItemKind::Settings);
    assert_ne!(Category::Keybindings, Category::Other);

    let bindings = json!([{ "context": "Chat", "bindings": { "ctrl+k": "command:fake" } }]);
    let base = json!({ "model": "fake-model", "env": { "FAKE_VAR": "fake-one" } });
    for key in ["bindings", "keybindings", "keyBindings", "keyboard", "keys"] {
        let new = settings_with(key, bindings.clone());
        let found = changed(&base, &new);
        assert!(!found.contains(&Category::Keybindings), "{key}: {found:?}");
        assert!(
            !changed(&new, &base).contains(&Category::Keybindings),
            "{key}"
        );
    }
    let every = json!({
        "permissions": { "allow": ["Read(./fake/**)"] },
        "env": { "FAKE_VAR": "fake-two" },
        "model": "fake-other",
        "statusLine": { "type": "command", "command": "echo fake" },
        "outputStyle": "fake-style",
        "hooks": { "Stop": [] },
        "bindings": bindings,
        "cleanupPeriodDays": 3
    });
    let found = changed(&base, &every);
    assert!(!found.contains(&Category::Keybindings), "{found:?}");
    assert!(found.contains(&Category::Other), "{found:?}");
}
