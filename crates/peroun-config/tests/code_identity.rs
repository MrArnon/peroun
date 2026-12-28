use peroun_config::ItemKind;
use peroun_config::check::{code_keys, markdown_code_keys, new_code};
use serde_json::{Value, json};

fn texts(kind: ItemKind, body: &str) -> Vec<String> {
    let text = format!("---\ndescription: Says sample\n---\n{body}\n");
    markdown_code_keys(kind, &text)
        .into_iter()
        .map(|k| k.text)
        .collect()
}

#[test]
fn shell_runs_anywhere_in_the_body_are_code() {
    for kind in [ItemKind::Command, ItemKind::Skill] {
        let inline = texts(kind, "- Status: !`git status`");
        assert_eq!(inline, ["!`git status`"]);
        let indented = texts(kind, "    !`id`");
        assert_eq!(indented, ["!`id`"]);
        let fenced = texts(
            kind,
            "~~~\n!`echo sample-a`\n~~~\n```\n\t!`echo sample-b`\n```",
        );
        assert_eq!(fenced, ["!`echo sample-a`", "!`echo sample-b`"]);
        let spans = texts(kind, "Run !`echo sample\necho more` now.");
        assert_eq!(spans, ["!`echo sample\necho more`"]);
    }
    for quiet in ["a!`echo sample`", "!``", "! `echo`", "`!`", "!`open"] {
        assert!(
            texts(ItemKind::Command, quiet).is_empty(),
            "{quiet:?}: {:?}",
            texts(ItemKind::Command, quiet)
        );
    }
}

fn pre(hook: Value) -> Value {
    json!({ "hooks": { "PreToolUse": [{ "matcher": "Bash", "hooks": [hook] }] } })
}

fn added(old: Value, new: Value) -> usize {
    new_code(&code_keys(&pre(old)), &code_keys(&pre(new))).len()
}

#[test]
fn every_hook_member_but_the_timeout_is_part_of_its_code() {
    let plain = json!({ "type": "command", "command": "echo sample" });
    let mut timed = plain.clone();
    timed["timeout"] = json!(30);
    assert_eq!(added(plain.clone(), timed.clone()), 0);
    assert_eq!(added(timed, plain.clone()), 0);

    let prompt = json!({ "type": "prompt", "command": "echo sample" });
    assert_eq!(added(prompt, plain.clone()), 1);

    let mut shell = plain.clone();
    shell["shell"] = json!("powershell");
    assert_eq!(added(plain.clone(), shell.clone()), 1);

    let mut gated = plain.clone();
    gated["if"] = json!("Bash(git *)");
    assert_eq!(added(gated, plain.clone()), 1);

    let keys = code_keys(&pre(shell));
    assert_eq!(keys.len(), 1);
    assert_eq!(keys[0].key, "hooks.PreToolUse(Bash)");
    assert_eq!(keys[0].text.lines().next(), Some("echo sample"));
    assert!(keys[0].text.contains("powershell"), "{:?}", keys[0].text);
    assert_eq!(code_keys(&pre(plain))[0].text, "echo sample");
}

#[test]
fn test_runs_need_a_plain_command_line() {
    use peroun_config::Level;
    use peroun_config::hooks::{
        TEXT_RUN_ARGS, TEXT_RUN_NO_COMMAND, TEXT_RUN_ONLY_COMMAND, TEXT_RUN_UNKNOWN_SHELL, hooks_of,
    };
    let refusal = |hook: Value| {
        let hooks = hooks_of(Level::User, None, &pre(hook));
        assert_eq!(hooks.len(), 1);
        assert_eq!(hooks[0].runnable(), hooks[0].run_refusal().is_none());
        hooks[0].run_refusal()
    };
    for runs in [
        json!({ "type": "command", "command": "echo sample" }),
        json!({ "type": "command", "command": "echo sample", "timeout": 5 }),
        json!({ "type": "command", "command": "echo sample", "statusMessage": "Fake" }),
        json!({ "type": "command", "command": "echo sample", "if": "Bash(git *)", "once": true }),
        json!({ "type": "command", "command": "echo sample", "shell": "powershell" }),
    ] {
        assert_eq!(refusal(runs.clone()), None, "{runs}");
    }
    let cases = [
        (
            json!({ "type": "prompt", "prompt": "Say sample." }),
            TEXT_RUN_ONLY_COMMAND,
        ),
        (json!({ "type": "command" }), TEXT_RUN_NO_COMMAND),
        (
            json!({ "type": "command", "command": "echo", "args": ["sample"] }),
            TEXT_RUN_ARGS,
        ),
        (
            json!({ "type": "command", "command": "echo sample", "shell": "zsh" }),
            TEXT_RUN_UNKNOWN_SHELL,
        ),
    ];
    for (hook, text) in cases {
        assert_eq!(refusal(hook.clone()), Some(text), "{hook}");
    }
}

#[test]
fn a_duplicated_secret_key_is_masked() {
    use peroun_config::document::{apply, parse};
    use peroun_config::mask::MASK;
    let url = "https://fake-user:fake-pass@example.invalid/market";
    let text =
        format!("{{\"extraKnownMarketplaces\": {{\"{url}\": 1, \"{url}\": 2}}, \"model\": \"a\"}}");
    let key = parse(&text).unwrap().duplicate_key().unwrap();
    assert_eq!(key, format!("extraKnownMarketplaces.{MASK}"));
    let problem = apply(&text, &[]).unwrap_err();
    for shown in [&problem.path, &problem.message] {
        assert!(!shown.contains("fake-pass"), "{shown}");
        assert!(shown.contains(MASK), "{shown}");
    }
    let plain = parse("{\"a\": {\"b\": 1, \"b\": 2}}").unwrap();
    assert_eq!(plain.duplicate_key().as_deref(), Some("a.b"));
}
