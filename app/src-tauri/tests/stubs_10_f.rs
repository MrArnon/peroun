use std::fs;
use std::path::Path;

use peroun_lib::agents::signin::TerminalOpened;

fn repo(rel: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(rel);
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

// From `fn <name>(` to the end of its body, a `}` at the start of a line.
fn body<'a>(text: &'a str, name: &str) -> &'a str {
    let at = text
        .find(&format!("fn {name}("))
        .unwrap_or_else(|| panic!("{name} is defined"));
    let rest = &text[at..];
    let end = rest.find("\n}").map_or(rest.len(), |i| i + 2);
    &rest[..end]
}

#[test]
fn sign_in_commands_answer_not_available() {
    let signin = repo("app/src-tauri/src/agents/signin.rs");
    for command in [
        "agents_auth_status",
        "agents_sign_in",
        "agents_sign_in_terminal",
        "agents_sign_out",
        "agent_sign_in_terminal",
    ] {
        let text = body(&signin, command);
        assert!(
            text.contains("NOT_AVAILABLE") || text.contains("Not available yet"),
            "{command} answers not available: {text}"
        );
    }
}

#[test]
fn terminal_opened_is_camel_case() {
    let opened = TerminalOpened {
        pty_id: "pty-fake-1".to_string(),
        title: "Sign in: fake-agent".to_string(),
    };
    assert_eq!(
        serde_json::to_value(&opened).unwrap(),
        serde_json::json!({ "ptyId": "pty-fake-1", "title": "Sign in: fake-agent" })
    );
}
