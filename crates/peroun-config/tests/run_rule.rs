use peroun_config::Level;
use peroun_config::hooks::{
    Hook, HookShell, TEXT_RUN_ARGS, TEXT_RUN_NO_COMMAND, TEXT_RUN_ONLY_COMMAND,
    TEXT_RUN_UNKNOWN_EVENT, TEXT_RUN_UNKNOWN_SHELL, hooks_of,
};
use serde_json::{Value, json};

fn hook_in(event: &str, hook: Value) -> Hook {
    let value = json!({ "hooks": { event: [{ "matcher": "Bash", "hooks": [hook] }] } });
    let mut hooks = hooks_of(Level::User, None, &value);
    assert_eq!(hooks.len(), 1, "{value}");
    hooks.remove(0)
}

fn hook(hook: Value) -> Hook {
    hook_in("PreToolUse", hook)
}

fn command_with(member: &str, value: Value) -> Value {
    let mut hook = json!({ "type": "command", "command": "echo fake" });
    hook[member] = value;
    hook
}

fn assert_shared(hook: &Hook) {
    assert_eq!(hook.run_refusal(), hook.run_shell().err());
    assert_eq!(hook.runnable(), hook.run_refusal().is_none());
}

#[test]
fn run_shell_by_member() {
    let cases = [
        (
            json!({ "type": "command", "command": "echo fake" }),
            HookShell::Default,
        ),
        (command_with("shell", json!("bash")), HookShell::Bash),
        (
            command_with("shell", json!("powershell")),
            HookShell::PowerShell,
        ),
    ];
    for (value, want) in cases {
        let hook = hook(value.clone());
        assert_eq!(hook.run_shell(), Ok(want), "{value}");
        assert_eq!(hook.run_refusal(), None, "{value}");
        assert!(hook.runnable(), "{value}");
    }
    for event in ["Stop", "SessionStart", "PostToolUse"] {
        let hook = hook_in(event, command_with("shell", json!("powershell")));
        assert_eq!(hook.run_shell(), Ok(HookShell::PowerShell), "{event}");
    }
}

#[test]
fn run_refusal_is_run_shell_err() {
    let unknown = "FakeEvent";
    let cases = [
        (
            hook(json!({ "type": "prompt", "prompt": "Say fake." })),
            TEXT_RUN_ONLY_COMMAND,
        ),
        (hook(json!({ "type": "command" })), TEXT_RUN_NO_COMMAND),
        (
            hook_in(
                unknown,
                json!({ "type": "command", "command": "echo fake" }),
            ),
            TEXT_RUN_UNKNOWN_EVENT,
        ),
        (hook(command_with("args", json!(["fake"]))), TEXT_RUN_ARGS),
        (
            hook(command_with("shell", json!("zsh"))),
            TEXT_RUN_UNKNOWN_SHELL,
        ),
        (
            hook(command_with("shell", json!(1))),
            TEXT_RUN_UNKNOWN_SHELL,
        ),
        (
            hook(json!({ "type": "prompt", "args": ["fake"], "shell": "zsh" })),
            TEXT_RUN_ONLY_COMMAND,
        ),
        (
            hook_in(unknown, json!({ "type": "prompt", "command": "echo fake" })),
            TEXT_RUN_ONLY_COMMAND,
        ),
        (
            hook_in(unknown, json!({ "type": "command", "args": ["fake"] })),
            TEXT_RUN_NO_COMMAND,
        ),
        (
            hook(json!({ "type": "command", "args": ["fake"], "shell": "zsh" })),
            TEXT_RUN_NO_COMMAND,
        ),
        (
            hook_in(unknown, command_with("args", json!(["fake"]))),
            TEXT_RUN_UNKNOWN_EVENT,
        ),
        (
            hook_in(unknown, command_with("shell", json!("zsh"))),
            TEXT_RUN_UNKNOWN_EVENT,
        ),
        (
            hook(json!({ "type": "command", "command": "echo", "args": ["fake"], "shell": "zsh" })),
            TEXT_RUN_ARGS,
        ),
    ];
    for (hook, line) in &cases {
        assert_eq!(hook.run_shell(), Err(*line), "{}", hook.json);
        assert_eq!(hook.run_refusal(), Some(*line), "{}", hook.json);
        assert!(!hook.runnable(), "{}", hook.json);
        assert_shared(hook);
    }
    assert_eq!(
        TEXT_RUN_UNKNOWN_EVENT,
        "Peroun does not know this hook's event"
    );
    let lines = [
        TEXT_RUN_ONLY_COMMAND,
        TEXT_RUN_NO_COMMAND,
        TEXT_RUN_UNKNOWN_EVENT,
        TEXT_RUN_ARGS,
        TEXT_RUN_UNKNOWN_SHELL,
    ];
    for (i, a) in lines.iter().enumerate() {
        assert!(!a.is_empty());
        for b in &lines[i + 1..] {
            assert_ne!(a, b);
        }
    }
}

#[test]
fn unknown_shells_are_refused_with_the_line() {
    for shell in ["zsh", "", "BASH", "PowerShell", "pwsh", "bash ", "sh"] {
        let hook = hook(command_with("shell", json!(shell)));
        assert_eq!(hook.run_shell(), Err(TEXT_RUN_UNKNOWN_SHELL), "{shell:?}");
        assert_shared(&hook);
    }
    for shell in [json!(true), json!(["bash"]), json!({ "name": "bash" })] {
        let hook = hook(command_with("shell", shell.clone()));
        assert_eq!(hook.run_shell(), Err(TEXT_RUN_UNKNOWN_SHELL), "{shell}");
    }
}
