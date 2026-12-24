use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use peroun_cli::command::{CliCommand, Name, PluginId, Scope};
use peroun_cli::run::{Output, RunError, RunSpec, STDERR_LIMIT, STDOUT_LIMIT, run, spec_for};
use serde_json::{Value, json};

fn fake() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_cli_fake"))
}

fn spec_with(cmd: &CliCommand, mode: &str, cwd: &Path) -> RunSpec {
    let mut spec = spec_for(cmd, &fake(), cwd);
    spec.env_set
        .push(("CLI_FAKE".to_string(), mode.to_string()));
    spec
}

fn fake_spec(mode: &str) -> RunSpec {
    spec_with(&CliCommand::McpList, mode, &std::env::temp_dir())
}

fn report(out: &Output) -> Value {
    let text = String::from_utf8(out.stdout.clone()).unwrap();
    let line = text
        .lines()
        .rev()
        .find(|l| !l.trim().is_empty())
        .unwrap_or_else(|| panic!("no report in {text:?}"));
    serde_json::from_str(line).unwrap()
}

fn scratch(label: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("peroun-cli-{label}-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn assert_no_brand(text: &str) {
    let lower = text.to_lowercase();
    for brand in ["claude", "anthropic"] {
        assert!(!lower.contains(brand), "brand name in {text:?}");
    }
}

#[test]
fn spec_sets_traffic_color_and_term() {
    let program = fake();
    let cwd = std::env::temp_dir();
    let spec = spec_for(&CliCommand::McpList, &program, &cwd);
    assert_eq!(
        spec.env_set,
        vec![
            (
                "CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC".to_string(),
                "1".to_string()
            ),
            ("NO_COLOR".to_string(), "1".to_string()),
            ("TERM".to_string(), "dumb".to_string()),
        ]
    );
    assert_eq!(spec.timeout, Duration::from_secs(60));
    assert_eq!(spec.program, program);
    assert_eq!(spec.cwd, cwd);
    assert_eq!(spec.args, CliCommand::McpList.args());
    assert_eq!(spec.stdout_limit, STDOUT_LIMIT);
    assert_eq!(spec.stdin, None);
    assert_eq!(STDOUT_LIMIT, 32 * 1024 * 1024);
    assert_eq!(STDERR_LIMIT, 64 * 1024);

    let install = CliCommand::PluginInstall {
        id: PluginId::parse("a@m").unwrap(),
        scope: Scope::User,
    };
    let spec = spec_for(&install, &program, &cwd);
    assert_eq!(spec.timeout, Duration::from_secs(300));
    assert_eq!(spec.args, install.args());
}

#[test]
fn spec_removes_nested_markers() {
    let spec = spec_for(&CliCommand::McpList, &fake(), &std::env::temp_dir());
    assert!(spec.env_remove.contains(&"CLAUDECODE".to_string()));
    assert!(
        spec.env_remove
            .contains(&"CLAUDE_CODE_ENTRYPOINT".to_string())
    );
    let markers: Vec<String> = peroun_paths::NESTED_SESSION_VARS
        .iter()
        .map(|s| s.to_string())
        .collect();
    assert_eq!(spec.env_remove, markers);
}

#[test]
fn run_passes_args_cwd_and_env() {
    let cwd = scratch("cwd with space");
    let install = CliCommand::PluginInstall {
        id: PluginId::parse("a@m").unwrap(),
        scope: Scope::Project,
    };
    let mut spec = spec_with(&install, "echo", &cwd);
    spec.env_set
        .push(("CLI_FAKE_MARK".to_string(), "1".to_string()));
    for literal in ["two words", "$HOME", "*", "a;b|c", "\"quoted\"", "%PATH%"] {
        spec.args.push(literal.to_string());
    }

    let out = run(&spec).unwrap();
    assert!(out.success(), "{out:?}");
    assert_eq!(out.code, Some(0));
    let report = report(&out);

    let args: Vec<String> = report["args"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| a.as_str().unwrap().to_string())
        .collect();
    assert_eq!(args, spec.args);

    let child_cwd = PathBuf::from(report["cwd"].as_str().unwrap());
    assert_eq!(
        fs::canonicalize(child_cwd).unwrap(),
        fs::canonicalize(&cwd).unwrap()
    );

    let env = &report["env"];
    assert_eq!(env["CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC"], json!("1"));
    assert_eq!(env["NO_COLOR"], json!("1"));
    assert_eq!(env["TERM"], json!("dumb"));
    assert_eq!(env["CLI_FAKE_MARK"], json!("1"));

    let _ = fs::remove_dir_all(&cwd);
}

#[test]
fn removed_variable_absent_in_child() {
    let kept = run(&fake_spec("echo")).unwrap();
    if std::env::var_os("PATH").is_some() {
        assert!(report(&kept)["env"]["PATH"].is_string());
    }

    let mut spec = fake_spec("echo");
    spec.env_remove = vec!["PATH".to_string()];
    let out = run(&spec).unwrap();
    assert!(out.success(), "{out:?}");
    let report = report(&out);
    assert!(report["env"]["PATH"].is_null(), "{report}");
    assert_eq!(report["env"]["NO_COLOR"], json!("1"));
}

#[test]
fn stdin_is_closed() {
    let mut spec = fake_spec("echo");
    assert_eq!(spec.stdin, None);
    spec.timeout = Duration::from_secs(10);
    let out = run(&spec).unwrap();
    assert!(out.success(), "{out:?}");
    assert_eq!(report(&out)["stdinClosed"], json!(true));
}

#[test]
fn stdin_bytes_are_passed() {
    let mut spec = fake_spec("cat");
    spec.stdin = Some(b"{\"a\":1}".to_vec());
    let out = run(&spec).unwrap();
    assert!(out.success(), "{out:?}");
    assert_eq!(out.stdout, b"{\"a\":1}".to_vec());

    let large: Vec<u8> = (0..2 * 1024 * 1024)
        .map(|i| b'a' + (i % 26) as u8)
        .collect();
    let mut spec = fake_spec("cat");
    spec.stdin = Some(large.clone());
    let out = run(&spec).unwrap();
    assert!(out.success(), "{out:?}");
    assert_eq!(out.stdout.len(), large.len());
    assert!(out.stdout == large);

    let add = CliCommand::mcp_add_json(
        Name::parse("srv").unwrap(),
        &json!({"type": "http", "url": "https://x.invalid"}),
        Scope::User,
    )
    .unwrap();
    let spec = spec_with(&add, "cat", &std::env::temp_dir());
    assert_eq!(spec.stdin, add.stdin());
    assert!(!spec.args.iter().any(|a| a.contains("x.invalid")));
    let out = run(&spec).unwrap();
    assert_eq!(
        out.stdout,
        br#"{"type":"http","url":"https://x.invalid"}"#.to_vec()
    );
}

#[test]
fn nonzero_exit_returns_output() {
    let out = run(&fake_spec("exit:3")).unwrap();
    assert_eq!(out.code, Some(3));
    assert_eq!(out.stderr, "boom\n");
    assert!(!out.stderr_truncated);
    assert!(!out.success());
    assert_eq!(out.first_error_line(), Some("boom".to_string()));
}

#[test]
fn timeout_kills_and_reports() {
    let mut spec = fake_spec("sleep");
    spec.timeout = Duration::from_millis(500);
    let started = Instant::now();
    let result = run(&spec);
    assert_eq!(result, Err(RunError::Timeout(Duration::from_millis(500))));
    assert!(started.elapsed() < Duration::from_secs(5));

    assert_eq!(
        RunError::Timeout(Duration::from_secs(60)).to_string(),
        "Timed out after 60 seconds"
    );
    assert_eq!(
        RunError::Timeout(Duration::from_millis(1500)).to_string(),
        "Timed out after 2 seconds"
    );
}

#[test]
fn stdout_over_limit_is_too_large() {
    let mut spec = fake_spec("flood");
    spec.stdout_limit = 1024 * 1024;
    let started = Instant::now();
    assert_eq!(run(&spec), Err(RunError::TooLarge));
    assert!(started.elapsed() < Duration::from_secs(30));
    assert_eq!(RunError::TooLarge.to_string(), "The output was too large");
}

#[test]
fn stderr_truncated_at_limit() {
    let out = run(&fake_spec("stderr-flood")).unwrap();
    assert_eq!(out.code, Some(0));
    assert!(out.stderr_truncated);
    assert!(
        out.stderr.len() <= STDERR_LIMIT + 3,
        "{} bytes",
        out.stderr.len()
    );
    assert!(!out.stderr.is_empty());
}

#[test]
fn missing_program_is_not_found() {
    let mut spec = fake_spec("echo");
    spec.program = std::env::temp_dir()
        .join("peroun-cli-missing-dir")
        .join("no-such-program");
    let result = run(&spec);
    assert_eq!(result, Err(RunError::NotFound));
    assert_eq!(
        RunError::NotFound.to_string(),
        "The agent's command-line tool was not found"
    );
    assert_eq!(
        RunError::Spawn.to_string(),
        "Could not start the agent's command-line tool"
    );
    for err in [
        RunError::NotFound,
        RunError::Timeout(Duration::from_secs(20)),
        RunError::TooLarge,
        RunError::Spawn,
    ] {
        assert_no_brand(&err.to_string());
    }
}

#[test]
fn stderr_is_cleaned() {
    let out = run(&fake_spec("ansi")).unwrap();
    assert_eq!(out.code, Some(1));
    assert_eq!(out.stderr, "red");
    assert!(!out.stderr.contains('\u{1b}'));
    assert_eq!(out.first_error_line(), Some("red".to_string()));
}

#[test]
fn first_error_line_bounded() {
    let out = Output {
        code: Some(1),
        stdout: Vec::new(),
        stderr: format!("\n\n\n{}\nsecond line\n", "x".repeat(1000)),
        stderr_truncated: false,
    };
    assert_eq!(
        out.first_error_line(),
        Some(format!("{}…", "x".repeat(300)))
    );

    let messy = Output {
        code: Some(1),
        stdout: Vec::new(),
        stderr: "\n\x1b[31merror:\x1b[0m\tbad \u{202e}thing\nnext\n".to_string(),
        stderr_truncated: false,
    };
    assert_eq!(
        messy.first_error_line(),
        Some("error: bad thing".to_string())
    );

    let empty = Output {
        code: Some(1),
        stdout: Vec::new(),
        stderr: String::new(),
        stderr_truncated: false,
    };
    assert_eq!(empty.first_error_line(), None);
    assert!(!empty.success());

    let ok = Output {
        code: Some(0),
        stdout: Vec::new(),
        stderr: String::new(),
        stderr_truncated: false,
    };
    assert!(ok.success());
    let killed = Output { code: None, ..ok };
    assert!(!killed.success());
}
