use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use peroun_config::hooks::HOOK_EVENTS;
use peroun_config::limits::*;

const SPEC: &str = "../../docs/specs/2026-12-30-agent-configuration.md";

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

fn row_of<'a>(rows: &'a [Row], name: &str) -> &'a Row {
    rows.iter()
        .find(|r| r.constants.iter().any(|c| c == name))
        .unwrap_or_else(|| panic!("{name} is in the spec's Limits table"))
}

// Each constant and, per table row that names it, the place of its number in the row's Limit
// cell (code spans left out).
fn crate_numbers() -> Vec<(&'static str, Vec<usize>, u64)> {
    vec![
        ("MAX_SETTINGS_BYTES", vec![0], MAX_SETTINGS_BYTES as u64),
        ("MAX_JSON_DEPTH", vec![0], MAX_JSON_DEPTH as u64),
        (
            "MAX_FRONT_MATTER_BYTES",
            vec![0],
            MAX_FRONT_MATTER_BYTES as u64,
        ),
        (
            "MAX_FRONT_MATTER_FIELDS",
            vec![0],
            MAX_FRONT_MATTER_FIELDS as u64,
        ),
        (
            "MAX_DESCRIPTION_CHARS",
            vec![0],
            MAX_DESCRIPTION_CHARS as u64,
        ),
        ("MAX_ITEMS_PER_KIND", vec![0], MAX_ITEMS_PER_KIND as u64),
        ("MAX_SCAN_ENTRIES", vec![0], MAX_SCAN_ENTRIES as u64),
        ("MAX_LIST_DEPTH", vec![0], MAX_LIST_DEPTH as u64),
        ("MAX_NEW_DEPTH", vec![1], MAX_NEW_DEPTH as u64),
        ("MAX_MEMORY_FILES", vec![0], MAX_MEMORY_FILES as u64),
        ("MAX_RULES", vec![0], MAX_RULES as u64),
        ("MAX_RULE_CHARS", vec![2], MAX_RULE_CHARS as u64),
        ("MAX_EXTRA_DIRS", vec![0], MAX_EXTRA_DIRS as u64),
        ("MAX_PATH_CHARS", vec![1], MAX_PATH_CHARS as u64),
        ("MAX_ENV_VARS", vec![0], MAX_ENV_VARS as u64),
        ("MAX_ENV_VALUE_CHARS", vec![1], MAX_ENV_VALUE_CHARS as u64),
        ("MAX_STYLE_NAME_CHARS", vec![1], MAX_STYLE_NAME_CHARS as u64),
        ("MAX_COMMAND_CHARS", vec![1, 2], MAX_COMMAND_CHARS as u64),
        ("MAX_PADDING", vec![3], MAX_PADDING as u64),
        ("MAX_HOOK_GROUPS", vec![0], MAX_HOOK_GROUPS as u64),
        ("MAX_HOOKS_PER_GROUP", vec![1], MAX_HOOKS_PER_GROUP as u64),
        ("MAX_MATCHER_CHARS", vec![0], MAX_MATCHER_CHARS as u64),
        ("MAX_HOOK_TIMEOUT_S", vec![4], MAX_HOOK_TIMEOUT_S as u64),
        ("MAX_SAMPLE_BYTES", vec![0], MAX_SAMPLE_BYTES as u64),
        ("MAX_EDITS", vec![0], MAX_EDITS as u64),
    ]
}

const PATTERNS: [&str; 3] = ["NAME_PATTERN", "ENV_NAME_PATTERN", "MODEL_PATTERN"];

#[test]
fn config_limits_match_the_spec() {
    let rows = limit_rows(&spec());
    let in_table: BTreeSet<String> = rows
        .iter()
        .filter(|r| r.tag.is_none())
        .flat_map(|r| r.constants.iter())
        .filter(|c| !c.contains("::"))
        .cloned()
        .collect();
    let checked: BTreeSet<String> = crate_numbers()
        .iter()
        .map(|(n, _, _)| n.to_string())
        .chain(PATTERNS.iter().map(|p| p.to_string()))
        .collect();
    assert_eq!(
        in_table, checked,
        "every crate limit of the spec's table is checked here"
    );

    for (name, places, value) in crate_numbers() {
        let named: Vec<&Row> = rows
            .iter()
            .filter(|r| r.constants.iter().any(|c| c == name))
            .collect();
        assert_eq!(named.len(), places.len(), "{name}: rows naming it");
        for (row, place) in named.iter().zip(places) {
            let found = numbers(&row.limit);
            assert_eq!(
                Some(&value),
                found.get(place),
                "{name} against {:?}",
                row.limit
            );
        }
    }

    let name_row = row_of(&rows, "NAME_PATTERN");
    assert_eq!(NAME_PATTERN.to_string(), code_spans(&name_row.limit)[0]);
    let env_row = row_of(&rows, "ENV_NAME_PATTERN");
    assert_eq!(ENV_NAME_PATTERN.to_string(), code_spans(&env_row.limit)[0]);
    let model_row = row_of(&rows, "MODEL_PATTERN");
    let class = &code_spans(&model_row.limit)[0];
    let span = numbers(&model_row.limit);
    let model = MODEL_PATTERN.to_string();
    assert!(model.contains(class.as_str()), "{model} uses {class}");
    assert!(
        model.contains(&format!("{{{},{}}}", span[0], span[1])),
        "{model}"
    );
}

fn holds(list: &[&str], name: &str, want: &[&str]) {
    for w in want {
        assert!(list.contains(w), "{name} holds {w}: {list:?}");
    }
}

fn spec_hook_events(spec: &str) -> Vec<String> {
    let row = spec
        .lines()
        .find(|l| l.starts_with("| Events |"))
        .expect("the Hooks table has its Events row");
    let from = row.find("E5):").expect("the Events row names E5") + 4;
    let to = row[from..].find(';').map_or(row.len(), |i| from + i);
    code_spans(&row[from..to])
}

#[test]
fn code_key_lists_hold_the_ruled_minimum() {
    holds(
        &COMMAND_KEYS[..],
        "COMMAND_KEYS",
        &[
            "hooks.*.command",
            "hooks.*.args",
            "hooks.*.url",
            "hooks.*.server",
            "hooks.*.tool",
            "statusLine.command",
            "subagentStatusLine.command",
            "fileSuggestion.command",
            "apiKeyHelper",
            "awsAuthRefresh",
            "awsCredentialExport",
            "gcpAuthRefresh",
            "otelHeadersHelper",
            "customHeadersHelper",
            "proxyAuthHelper",
            "processWrapper",
            "policyHelper",
            "sshHostCommands",
        ],
    );
    holds(
        &LOADER_ENV[..],
        "LOADER_ENV",
        &[
            "NODE_OPTIONS",
            "NODE_PATH",
            "BASH_ENV",
            "ENV",
            "ZDOTDIR",
            "LD_PRELOAD",
            "LD_LIBRARY_PATH",
            "DYLD_INSERT_LIBRARIES",
            "DYLD_LIBRARY_PATH",
            "PATH",
            "SHELL",
            "CLAUDE_CODE_SHELL",
            "CLAUDE_CODE_SHELL_PREFIX",
            "CLAUDE_CODE_PROCESS_WRAPPER",
            "CLAUDE_CODE_GIT_BASH_PATH",
            "CLAUDE_CODE_USE_POWERSHELL_TOOL",
            "CLAUDE_ENV_FILE",
            "USE_BUILTIN_RIPGREP",
            "CLAUDE_CODE_MANAGED_SETTINGS_PATH",
        ],
    );
    holds(
        &SERVER_KEYS[..],
        "SERVER_KEYS",
        &[
            "enabledPlugins",
            "enableAllProjectMcpServers",
            "enabledMcpjsonServers",
            "extraKnownMarketplaces",
            "additionalMarketplaces",
            "prependPlugins",
            "appendPlugins",
        ],
    );
    holds(
        &MODE_KEYS[..],
        "MODE_KEYS",
        &[
            "permissions.defaultMode",
            "skipDangerousModePermissionPrompt",
            "skipAutoPermissionPrompt",
            "useAutoModeDuringPlan",
            "permissions.webFetchAllowRulesSkipAsk",
        ],
    );
    holds(
        &GUARD_KEYS[..],
        "GUARD_KEYS",
        &[
            "disableAllHooks",
            "permissions.deny",
            "permissions.ask",
            "permissions.disableBypassPermissionsMode",
            "permissions.disableAutoMode",
            "disableAutoMode",
            "permissions.denyInsteadOfPrompting",
            "permissions.blockReadsOutsideWorkingDirectories",
            "permissions.blockWritesOutsideWorkingDirectories",
            "disableSkillShellExecution",
            "sandbox.enabled",
            "allowManagedHooksOnly",
        ],
    );
    holds(
        &CODE_FIELDS[..],
        "CODE_FIELDS",
        &["hooks", "allowed-tools", "permissionMode", "mcpServers"],
    );
    assert_eq!(SHELL_LINE_PREFIX.to_string(), "!");
    assert_eq!(BYPASS_MODE, "bypassPermissions");
    holds(&ASKING_MODES[..], "ASKING_MODES", &["default", "plan"]);
    assert!(!ASKING_MODES.contains(&"acceptEdits"), "{ASKING_MODES:?}");
    assert!(!ASKING_MODES.contains(&BYPASS_MODE), "{ASKING_MODES:?}");
    assert_eq!(MAX_LIST_DEPTH, 8);

    let events = spec_hook_events(&spec());
    assert_eq!(
        events.len(),
        35,
        "the spec's Hooks table names 35 events: {events:?}"
    );
    let ours: Vec<String> = HOOK_EVENTS.iter().map(|e| e.to_string()).collect();
    assert_eq!(ours, events, "HOOK_EVENTS is P8-S1's list, in its order");
}
