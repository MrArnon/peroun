use std::fs;
use std::path::{Path, PathBuf};

const HOME_VARS: [&str; 14] = [
    "HOME",
    "USERPROFILE",
    "CLAUDE_CONFIG_DIR",
    "CODEX_HOME",
    "COPILOT_HOME",
    "VIBE_HOME",
    "OPENCODE_CONFIG",
    "GEMINI_CLI_HOME",
    "GEMINI_CLI_SYSTEM_SETTINGS_PATH",
    "GEMINI_CLI_SYSTEM_DEFAULTS_PATH",
    "QWEN_HOME",
    "QWEN_CODE_SYSTEM_SETTINGS_PATH",
    "QWEN_CODE_SYSTEM_DEFAULTS_PATH",
    "KIMI_CODE_HOME",
];

// The other agents' variables, which the follow-up's tests read from no process either.
const OTHER_AGENT_VARS: [&str; 11] = [
    "CODEX_HOME",
    "COPILOT_HOME",
    "VIBE_HOME",
    "OPENCODE_CONFIG",
    "GEMINI_CLI_HOME",
    "GEMINI_CLI_SYSTEM_SETTINGS_PATH",
    "GEMINI_CLI_SYSTEM_DEFAULTS_PATH",
    "QWEN_HOME",
    "QWEN_CODE_SYSTEM_SETTINGS_PATH",
    "QWEN_CODE_SYSTEM_DEFAULTS_PATH",
    "KIMI_CODE_HOME",
];

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn under(dir: &Path, keep: &dyn Fn(&Path) -> bool, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            under(&path, keep, out);
        } else if keep(&path) {
            out.push(path);
        }
    }
}

fn name_of(p: &Path) -> String {
    p.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

// The plan's test paths below `root`.
fn plan_test_files(root: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    under(
        &root.join("crates/peroun-config/tests"),
        &|_| true,
        &mut out,
    );
    let rust = |p: &Path| {
        let n = name_of(p);
        n.starts_with("config_") && n.ends_with(".rs")
    };
    if let Ok(entries) = fs::read_dir(root.join("app/src-tauri/tests")) {
        for path in entries.flatten().map(|e| e.path()) {
            if path.is_dir() && name_of(&path).starts_with("config_") {
                let rs = |p: &Path| p.extension().is_some_and(|e| e == "rs");
                under(&path, &rs, &mut out);
            } else if path.is_file() && rust(&path) {
                out.push(path);
            }
        }
    }
    let cli = |p: &Path| {
        let n = name_of(p);
        n.starts_with("plugin_install") && n.ends_with(".rs")
    };
    under(&root.join("crates/peroun-cli/tests"), &cli, &mut out);
    under(
        &root.join("app/ui/tests/interfaces-8b"),
        &|_| true,
        &mut out,
    );
    let sidecar = |p: &Path| {
        let n = name_of(p);
        n.starts_with("config-") && n.ends_with(".test.ts")
    };
    if let Ok(entries) = fs::read_dir(root.join("sidecar/tests")) {
        out.extend(
            entries
                .flatten()
                .map(|e| e.path())
                .filter(|p| p.is_file() && sidecar(p)),
        );
    }
    if let Ok(entries) = fs::read_dir(root.join("app/ui/tests")) {
        for dir in entries.flatten().map(|e| e.path()) {
            if dir.is_dir() && name_of(&dir).starts_with("config-") {
                under(&dir, &|_| true, &mut out);
            }
        }
    }
    out.sort();
    out
}

fn after<'a>(text: &'a str, needle: &str) -> Vec<&'a str> {
    text.match_indices(needle)
        .map(|(i, _)| text[i + needle.len()..].trim_start())
        .collect()
}

fn names_home_var(rest: &str) -> bool {
    HOME_VARS.iter().any(|v| {
        [format!("\"{v}\""), format!("'{v}'"), format!("`{v}`")]
            .iter()
            .any(|q| rest.starts_with(q.as_str()))
    })
}

fn process_env_home(rest: &str) -> bool {
    if let Some(index) = rest.strip_prefix("?.[").or_else(|| rest.strip_prefix('[')) {
        return names_home_var(index.trim_start());
    }
    let Some(rest) = rest.strip_prefix("?.").or_else(|| rest.strip_prefix('.')) else {
        return false;
    };
    HOME_VARS.iter().any(|v| {
        rest.strip_prefix(v)
            .is_some_and(|tail| !tail.starts_with(|c: char| c.is_alphanumeric() || c == '_'))
    })
}

fn call_args(rest: &str) -> &str {
    let mut depth = 1usize;
    for (i, c) in rest.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    return &rest[..i];
                }
            }
            _ => {}
        }
    }
    rest
}

fn findings(text: &str) -> Vec<&'static str> {
    let mut found = Vec::new();
    if text.contains("Env::current(") {
        found.push("Env::current()");
    }
    if text.contains("env::home_dir") {
        found.push("std::env::home_dir");
    }
    if text.contains("dirs::") {
        found.push("dirs::");
    }
    if text.contains("homedir(") {
        found.push("os.homedir()");
    }
    let rust_reads = ["env::var(", "env::var_os("]
        .iter()
        .flat_map(|n| after(text, n))
        .any(names_home_var);
    if rust_reads {
        found.push("env::var of a home variable");
    }
    if after(text, "process.env").into_iter().any(process_env_home) {
        found.push("process.env of a home variable");
    }
    if text.contains("~/.claude") {
        found.push("~/.claude");
    }
    let unresolved = text
        .match_indices("resolveConfig(")
        .any(|(i, n)| !call_args(&text[i + n.len()..]).contains("resolve:"));
    if unresolved {
        found.push("resolveConfig( without resolve:");
    }
    found
}

fn scan(root: &Path, skip: Option<&Path>) -> Vec<(PathBuf, &'static str)> {
    let mut out = Vec::new();
    for path in plan_test_files(root) {
        if skip.is_some_and(|s| path.ends_with(s)) {
            continue;
        }
        let Ok(text) = fs::read_to_string(&path) else {
            continue;
        };
        for kind in findings(&text) {
            out.push((path.clone(), kind));
        }
    }
    out
}

fn plant(root: &Path, rel: &str, text: &str) {
    let path = root.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

#[test]
fn config_tests_use_their_own_env() {
    let found = scan(
        &repo(),
        Some(Path::new("crates/peroun-config/tests/env_guard.rs")),
    );
    assert!(
        found.is_empty(),
        "plan tests that read the real home: {found:#?}"
    );

    let planted: [(&str, &str, &str); 12] = [
        (
            "crates/peroun-config/tests/p1.rs",
            "let e = Env::current();",
            "Env::current()",
        ),
        (
            "crates/peroun-config/tests/p2.rs",
            "std::env::home_dir()",
            "std::env::home_dir",
        ),
        (
            "app/src-tauri/tests/config_p3.rs",
            "dirs::home_dir()",
            "dirs::",
        ),
        (
            "sidecar/tests/config-p4.test.ts",
            "os.homedir()",
            "os.homedir()",
        ),
        (
            "app/src-tauri/tests/config_p5.rs",
            "std::env::var(\"HOME\")",
            "env::var of a home variable",
        ),
        (
            "crates/peroun-config/tests/n/p6.rs",
            "env::var_os( \"USERPROFILE\")",
            "env::var of a home variable",
        ),
        (
            "sidecar/tests/config-p7.test.ts",
            "process.env.CLAUDE_CONFIG_DIR",
            "process.env of a home variable",
        ),
        (
            "app/ui/tests/config-p8/a.test.ts",
            "process.env[\"HOME\"]",
            "process.env of a home variable",
        ),
        (
            "app/ui/tests/config-p9/deep/b.test.tsx",
            "process.env?.USERPROFILE",
            "process.env of a home variable",
        ),
        (
            "app/ui/tests/config-p10/c.test.ts",
            "const at = \"~/.claude/settings.json\";",
            "~/.claude",
        ),
        (
            "sidecar/tests/config-p11.test.ts",
            "await resolveConfig(\"/tmp/fake\");",
            "resolveConfig( without resolve:",
        ),
        (
            "sidecar/tests/config-p12.test.ts",
            "resolveConfig(cwd, { platform: \"linux\" }); f({ resolve: x });",
            "resolveConfig( without resolve:",
        ),
    ];
    let tmp = tempfile::tempdir().unwrap();
    for (rel, text, _) in planted {
        plant(tmp.path(), rel, text);
    }
    plant(
        tmp.path(),
        "app/src-tauri/tests/other.rs",
        "Env::current(); std::env::var(\"HOME\")",
    );
    plant(
        tmp.path(),
        "sidecar/tests/other.test.ts",
        "os.homedir(); process.env.HOME",
    );
    plant(
        tmp.path(),
        "app/ui/tests/settings/x.test.ts",
        "\"~/.claude\"",
    );
    plant(
        tmp.path(),
        "sidecar/tests/config-fine.test.ts",
        "resolveConfig(cwd, { resolve: fake, platform: \"linux\" }); process.env.HOMEBREW_PREFIX; \
         std::env::var(\"PATH\"); process.env.PATH",
    );

    let found = scan(tmp.path(), None);
    for (rel, _, kind) in planted {
        let hits: Vec<&'static str> = found
            .iter()
            .filter(|(p, _)| p.ends_with(rel))
            .map(|(_, k)| *k)
            .collect();
        assert_eq!(hits, vec![kind], "{rel}");
    }
    assert_eq!(
        found.len(),
        planted.len(),
        "nothing else is flagged: {found:#?}"
    );

    let places = [
        "crates/peroun-cli/tests/plugin_install_fake.rs",
        "app/ui/tests/interfaces-8b/fake.test.ts",
        "app/src-tauri/tests/config_fake_8b.rs",
        "crates/peroun-config/tests/fake_8b.rs",
        "app/ui/tests/config-fake-8b/deep/fake.test.tsx",
    ];
    let tmp = tempfile::tempdir().unwrap();
    let mut want = Vec::new();
    for (i, var) in OTHER_AGENT_VARS.iter().enumerate() {
        let rel = places[i % places.len()];
        let (text, kind) = if rel.ends_with(".rs") {
            let read = ["std::env::var", "env::var_os"][i % 2];
            (format!("{read}(\"{var}\")"), "env::var of a home variable")
        } else {
            let read = [
                format!("process.env.{var}"),
                format!("process.env[\"{var}\"]"),
            ];
            (read[i % 2].clone(), "process.env of a home variable")
        };
        let rel = rel.replace("fake", &format!("fake{i}"));
        plant(tmp.path(), &rel, &text);
        want.push((rel, kind));
    }
    for var in OTHER_AGENT_VARS {
        assert!(HOME_VARS.contains(&var), "{var}");
    }
    plant(
        tmp.path(),
        "crates/peroun-cli/tests/other.rs",
        "std::env::var(\"CODEX_HOME\")",
    );
    plant(
        tmp.path(),
        "app/ui/tests/interfaces-8b/fine.test.ts",
        "process.env.CODEX_HOMEWORK; process.env.KIMI_CODE_HOME_FAKE; \
         std::env::var(\"QWEN_HOMES\")",
    );
    let found = scan(tmp.path(), None);
    for (rel, kind) in &want {
        let hits: Vec<&'static str> = found
            .iter()
            .filter(|(p, _)| p.ends_with(rel))
            .map(|(_, k)| *k)
            .collect();
        assert_eq!(hits, vec![*kind], "{rel}");
    }
    assert_eq!(
        found.len(),
        want.len(),
        "nothing else is flagged: {found:#?}"
    );
}

#[test]
fn shared_config_harness_folders_are_scanned() {
    let tmp = tempfile::tempdir().unwrap();
    plant(
        tmp.path(),
        "app/src-tauri/tests/config_common/mod.rs",
        "let e = Env::current();",
    );
    plant(
        tmp.path(),
        "app/src-tauri/tests/config_common/deep/x.rs",
        "std::env::var(\"HOME\")",
    );
    plant(
        tmp.path(),
        "app/src-tauri/tests/other_common/mod.rs",
        "let e = Env::current();",
    );
    let mut hits: Vec<(String, &'static str)> = scan(tmp.path(), None)
        .into_iter()
        .map(|(p, k)| (name_of(p.parent().unwrap()) + "/" + &name_of(&p), k))
        .collect();
    hits.sort();
    assert_eq!(
        hits,
        [
            ("config_common/mod.rs".to_string(), "Env::current()"),
            ("deep/x.rs".to_string(), "env::var of a home variable"),
        ]
    );
}
