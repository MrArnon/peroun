use std::path::PathBuf;

use peroun_cli::command::{CliCommand, Name, Scope};
use peroun_cli::run::{RunError, run, spec_for};
use serde_json::json;

fn add_json() -> CliCommand {
    CliCommand::mcp_add_json(
        Name::parse("srv").unwrap(),
        &json!({"type": "http", "url": "https://x.invalid/?q=fake-pass-long"}),
        Scope::User,
    )
    .unwrap()
}

#[test]
fn debug_hides_the_server_json() {
    let cmd = add_json();
    let shown = format!("{cmd:?}");
    assert!(shown.contains("srv"), "{shown}");
    assert!(!shown.contains("fake-pass"), "{shown}");
    assert!(!shown.contains("x.invalid"), "{shown}");
}

#[test]
fn debug_hides_stdin_and_env_values() {
    let mut spec = spec_for(&add_json(), &PathBuf::from("agent"), &std::env::temp_dir());
    spec.env_set
        .push(("SOME_TOKEN".to_string(), "sk-test-0000".to_string()));
    let shown = format!("{spec:?}");
    assert!(shown.contains("SOME_TOKEN"), "{shown}");
    assert!(!shown.contains("sk-test"), "{shown}");
    assert!(!shown.contains("fake-pass"), "{shown}");
    assert!(shown.contains("bytes"), "{shown}");
}

#[test]
fn missing_working_folder_is_a_spawn_error() {
    let mut spec = spec_for(
        &CliCommand::McpList,
        &PathBuf::from(env!("CARGO_BIN_EXE_cli_fake")),
        &std::env::temp_dir().join("peroun-cli-no-such-folder"),
    );
    spec.env_set
        .push(("CLI_FAKE".to_string(), "echo".to_string()));
    assert_eq!(run(&spec), Err(RunError::Spawn));
}

#[test]
fn unknown_fake_mode_fails() {
    let mut spec = spec_for(
        &CliCommand::McpList,
        &PathBuf::from(env!("CARGO_BIN_EXE_cli_fake")),
        &std::env::temp_dir(),
    );
    spec.env_set
        .push(("CLI_FAKE".to_string(), "nothing".to_string()));
    let out = run(&spec).unwrap();
    assert_eq!(out.code, Some(2));
    assert!(!out.success());
}
