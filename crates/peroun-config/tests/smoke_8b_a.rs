use peroun_config::Level;
use peroun_config::hooks::{
    Hook, HookShell, TEXT_RUN_UNKNOWN_EVENT, TEXT_RUN_UNKNOWN_SHELL, hooks_of,
};
use serde_json::{Value, json};

fn hook_of(event: &str, hook: Value) -> Hook {
    let value = json!({ "hooks": { event: [{ "matcher": "Bash", "hooks": [hook] }] } });
    let mut hooks = hooks_of(Level::User, None, &value);
    assert_eq!(hooks.len(), 1, "{value}");
    hooks.remove(0)
}

fn command(extra: Value) -> Value {
    let mut hook = json!({ "type": "command", "command": "echo fake-hook" });
    for (k, v) in extra.as_object().unwrap() {
        hook[k] = v.clone();
    }
    hook
}

fn agrees(hook: &Hook) {
    assert_eq!(hook.run_refusal(), hook.run_shell().err());
    assert_eq!(hook.runnable(), hook.run_shell().is_ok());
}

#[test]
fn lane_a_stubs() {
    assert!(!TEXT_RUN_UNKNOWN_SHELL.is_empty());
    assert!(!TEXT_RUN_UNKNOWN_EVENT.is_empty());

    for extra in [json!({}), json!({ "shell": "bash" })] {
        let hook = hook_of("PreToolUse", command(extra.clone()));
        assert_eq!(hook.run_shell(), Ok(HookShell::Default), "{extra}");
        agrees(&hook);
    }

    let refused = [
        (
            "PreToolUse",
            json!({ "type": "http", "url": "https://fake.test/hook" }),
        ),
        ("PreToolUse", json!({ "type": "command" })),
        ("FakeUnknownEvent", command(json!({}))),
        ("PreToolUse", command(json!({ "args": ["fake"] }))),
        ("PreToolUse", command(json!({ "shell": "powershell" }))),
        ("PreToolUse", command(json!({ "shell": "fake-shell" }))),
    ];
    for (event, hook) in refused {
        let found = hook_of(event, hook.clone());
        let line = found.run_shell().err();
        assert!(line.is_some_and(|l| !l.is_empty()), "{event} {hook}");
        agrees(&found);
    }

    let powershell = hook_of("Stop", command(json!({ "shell": "powershell" })));
    let other = hook_of("Stop", command(json!({ "shell": "fake-shell" })));
    assert_eq!(
        powershell.run_shell(),
        other.run_shell(),
        "until lane A every shell but bash has Plan 8's line"
    );
}
