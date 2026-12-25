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

#[test]
fn debug_hides_cli_output() {
    let out = peroun_cli::run::Output {
        code: Some(0),
        stdout: b"Environment:\n  API_KEY=fake-pass-long\n".to_vec(),
        stderr: "https://u:fake-pass-long@x.invalid failed".to_string(),
        stderr_truncated: false,
    };
    let shown = format!("{out:?} {:?}", Ok::<_, RunError>(out.clone()));
    for fragment in ["fake", "pass", "long", "API_KEY", "x.invalid"] {
        assert!(!shown.contains(fragment), "{shown}");
    }
    assert!(shown.contains("bytes"), "{shown}");
}

#[test]
fn debug_hides_source_userinfo() {
    let source =
        peroun_cli::command::Source::parse("https://u:fake-pass-long@x.invalid/m.json").unwrap();
    let cmd = CliCommand::MarketplaceAdd { source };
    let spec = spec_for(&cmd, &PathBuf::from("agent"), &std::env::temp_dir());
    let shown = format!("{cmd:?} {spec:?}");
    assert!(!shown.contains("fake-pass"), "{shown}");
    assert!(shown.contains("x.invalid/m.json"), "{shown}");

    for url in [
        "https://u:pa#ss@x.invalid/m.json",
        "https://u:p?w@x.invalid/m.json",
        "https://u:p@w@x.invalid",
    ] {
        let source = peroun_cli::command::Source::parse(url).unwrap();
        let shown = format!("{source:?}");
        assert!(
            !shown.contains("pa#ss") && !shown.contains("p?w") && !shown.contains("p@w"),
            "{shown}"
        );
        assert!(shown.contains("***@x.invalid"), "{shown}");
    }

    for plain in ["owner/repo#v1", "./a@b", "https://x.invalid/a@b"] {
        let source = peroun_cli::command::Source::parse(plain).unwrap();
        assert!(format!("{source:?}").contains(plain), "{plain}");
    }
}

#[test]
fn source_refuses_line_separators() {
    for s in ["x\u{2028}y", "x\u{2029}y"] {
        assert!(peroun_cli::command::Source::parse(s).is_err(), "{s:?}");
    }
}

#[test]
fn debug_hides_secret_shaped_arguments_and_sources() {
    let url = "https://x.invalid/repo.git?private_token=fake-secret-1";
    let source = peroun_cli::command::Source::parse(url).unwrap();
    let market = peroun_cli::Marketplace {
        name: "m".into(),
        source: url.into(),
        kind: peroun_cli::SourceKind::Git,
        plugins: None,
    };
    let mut spec = spec_for(
        &CliCommand::McpList,
        &PathBuf::from("agent"),
        &std::env::temp_dir(),
    );
    spec.args = ["--token", "fake-secret-2", "sk-fake-secret-3", url]
        .map(String::from)
        .to_vec();
    let shown = format!("{source:?} {market:?} {spec:?}");
    assert!(!shown.contains("fake-secret"), "{shown}");
    assert!(shown.contains("x.invalid/repo.git"), "{shown}");
    assert!(shown.contains("--token"), "{shown}");
}

#[test]
fn first_error_line_is_redacted() {
    let out = peroun_cli::run::Output {
        code: Some(1),
        stdout: Vec::new(),
        stderr: "\nerror: bad --token fake-secret-4 for https://u:fake-secret-5@x.invalid/\n"
            .to_string(),
        stderr_truncated: false,
    };
    let line = out.first_error_line().unwrap();
    assert!(!line.contains("fake-secret"), "{line}");
    assert!(line.starts_with("error: bad --token"), "{line}");
}
