use std::fs;
use std::path::{Path, PathBuf};

use xtask::agent_tests::check;

const AGENT_LIBRARY: &str = concat!("@anthropic-ai/", "claude-agent-sdk");

fn write(root: &Path, rel: &str, text: &str) {
    let full = root.join(rel);
    fs::create_dir_all(full.parent().unwrap()).unwrap();
    fs::write(full, text).unwrap();
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

const ISOLATED_RS: &str = r#"use peroun_lib::SidecarSpec;
use peroun_test_tools::agent_env::isolated_agent_env;

#[test]
fn starts_an_isolated_agent() {
    let root = std::env::temp_dir().join("fake-isolated");
    let env = isolated_agent_env(&root);
    let _ = (env, std::any::type_name::<SidecarSpec>());
}
"#;

const BARE_RS: &str = r#"#[test]
fn starts_an_agent_with_the_real_home() {
    let env = peroun_paths::Env::current();
    let _ = peroun_paths::find_claude(&env);
}
"#;

const QUERY_ONLY_RS: &str = r#"#[test]
fn a_query_is_not_an_agent() {
    let rows = fake_db().query("select 1");
    assert!(rows.is_empty());
}
"#;

const CRATE_BARE_RS: &str = r#"#[test]
fn names_the_executable_option() {
    let option = "pathToClaudeCodeExecutable";
    assert!(!option.is_empty());
}
"#;

fn mocked_ts() -> String {
    format!(
        "import {{ vi, test }} from \"vitest\";\n\
         vi.mock(\"{AGENT_LIBRARY}\", () => ({{ query: vi.fn() }}));\n\
         import {{ query }} from \"{AGENT_LIBRARY}\";\n\
         test(\"mocked\", () => {{ query({{ prompt: \"fake\" }}); }});\n"
    )
}

fn bare_ts() -> String {
    format!(
        "import {{ test }} from \"vitest\";\n\
         import {{ query }} from \"{AGENT_LIBRARY}\";\n\
         test(\"real\", () => {{ query({{ prompt: \"fake\" }}); }});\n"
    )
}

fn isolated_ts() -> String {
    format!(
        "import {{ test }} from \"vitest\";\n\
         import {{ query }} from \"{AGENT_LIBRARY}\";\n\
         import {{ isolatedAgentEnv }} from \"./helpers/isolated-env\";\n\
         test(\"isolated\", () => {{ query({{ prompt: \"fake\", options: {{ env: isolatedAgentEnv() }} }}); }});\n"
    )
}

const QUERY_ONLY_TS: &str = "import { test } from \"vitest\";\n\
     const query = (s: string) => s;\n\
     test(\"plain\", () => { query(\"fake\"); });\n";

fn synthetic_tree() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    write(root, "app/src-tauri/tests/isolated_probe.rs", ISOLATED_RS);
    write(root, "app/src-tauri/tests/bare_probe.rs", BARE_RS);
    write(root, "app/src-tauri/tests/query_only.rs", QUERY_ONLY_RS);
    write(
        root,
        "crates/peroun-fake/tests/crate_bare.rs",
        CRATE_BARE_RS,
    );
    write(root, "crates/peroun-fake/tests/plain.rs", QUERY_ONLY_RS);
    write(root, "sidecar/tests/mocked-library.test.ts", &mocked_ts());
    write(root, "sidecar/tests/bare-library.test.ts", &bare_ts());
    write(
        root,
        "sidecar/tests/isolated-library.test.ts",
        &isolated_ts(),
    );
    write(root, "sidecar/tests/query-only.test.ts", QUERY_ONLY_TS);
    dir
}

fn names_the_rule(message: &str) -> bool {
    message.contains("isolated_agent_env") || message.contains("isolatedAgentEnv")
}

#[test]
fn agent_tests_are_isolated() {
    let tree = synthetic_tree();
    let message = check(tree.path()).expect_err("a bare agent test passed the check");

    for named in ["bare_probe.rs", "crate_bare.rs", "bare-library.test.ts"] {
        assert!(message.contains(named), "{named} is not named: {message}");
    }
    for clean in [
        "isolated_probe.rs",
        "query_only.rs",
        "plain.rs",
        "mocked-library.test.ts",
        "isolated-library.test.ts",
        "query-only.test.ts",
    ] {
        assert!(!message.contains(clean), "{clean} is named: {message}");
    }
    assert!(names_the_rule(&message), "the rule is not named: {message}");

    for bare in [
        "app/src-tauri/tests/bare_probe.rs",
        "crates/peroun-fake/tests/crate_bare.rs",
        "sidecar/tests/bare-library.test.ts",
    ] {
        fs::remove_file(tree.path().join(bare)).unwrap();
    }
    assert_eq!(check(tree.path()), Ok(()));
}

#[test]
fn real_model_tests_need_the_key_variable() {
    let path = repo_root().join("app/src-tauri/tests/e2e_agent.rs");
    let source = fs::read_to_string(&path).unwrap();

    for needed in [
        "isolated_agent_env",
        "with_env",
        "PEROUN_E2E_API_KEY",
        "apiKeySource",
        "configDirectory",
    ] {
        assert!(
            source.contains(needed),
            "e2e_agent.rs does not use {needed}"
        );
    }
    assert!(
        source.contains("eprintln!") || source.contains("println!"),
        "a skipped test prints no line"
    );

    let tree = tempfile::tempdir().unwrap();
    write(tree.path(), "app/src-tauri/tests/e2e_agent.rs", &source);
    assert_eq!(check(tree.path()), Ok(()), "e2e_agent.rs fails the check");
}
