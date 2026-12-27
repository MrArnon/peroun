use peroun_config::check::{
    bypass_set, code_keys, guard_keys, lost_guards, markdown_bypass_set, markdown_code_keys,
    new_code, settings,
};
use peroun_config::document::parse;
use peroun_config::limits::{
    COMMAND_KEYS, MAX_COMMAND_CHARS, MAX_ENV_VALUE_CHARS, MAX_ENV_VARS, MAX_EXTRA_DIRS,
    MAX_HOOK_GROUPS, MAX_HOOK_TIMEOUT_S, MAX_HOOKS_PER_GROUP, MAX_MATCHER_CHARS, MAX_PADDING,
    MAX_PATH_CHARS, MAX_RULE_CHARS, MAX_RULES, MAX_STYLE_NAME_CHARS, SERVER_KEYS,
};
use peroun_config::{CodeKey, ItemKind, Problem};
use serde_json::{Value, json};

const WHOLE_FILE: &str = "The agent ignores this whole file: ";

fn read(dir: &str, name: &str) -> String {
    let path = format!(
        "{}/../../fixtures/config/{dir}/{name}",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

fn value_of(text: &str) -> Value {
    match parse(text) {
        Ok(doc) => doc.value().clone(),
        Err(e) => panic!("{}:{} {}", e.line, e.column, e.message),
    }
}

fn n<T: TryInto<usize>>(x: T) -> usize
where
    T::Error: std::fmt::Debug,
{
    x.try_into().unwrap()
}

fn problems(value: &Value) -> Vec<Problem> {
    settings(value).0
}

fn clean(value: &Value) {
    let found: Vec<String> = problems(value).into_iter().map(|p| p.path).collect();
    assert!(found.is_empty(), "{found:?} for {value}");
}

fn flagged(value: &Value, path: &str) {
    let found = problems(value);
    let hit = found.iter().find(|p| p.path == path);
    let paths: Vec<&str> = found.iter().map(|p| p.path.as_str()).collect();
    let hit = hit.unwrap_or_else(|| panic!("no problem at {path}: {paths:?}"));
    assert!(!hit.message.trim().is_empty(), "{path}");
    assert!(!hit.message.contains('\n'), "{path}: {:?}", hit.message);
}

fn flagged_under(value: &Value, prefix: &str) {
    let found = problems(value);
    assert!(
        found.iter().any(|p| p.path.starts_with(prefix)),
        "no problem under {prefix}"
    );
}

fn abs(name: &str) -> String {
    if cfg!(windows) {
        format!("C:\\sample\\{name}")
    } else {
        format!("/tmp/sample/{name}")
    }
}

fn pairs(keys: &[CodeKey]) -> Vec<(String, String)> {
    keys.iter()
        .map(|k| (k.key.clone(), k.text.clone()))
        .collect()
}

fn pair(key: &str, text: &str) -> (String, String) {
    (key.to_string(), text.to_string())
}

fn stop(hooks: Value) -> Value {
    json!({ "hooks": { "Stop": [{ "hooks": hooks }] } })
}

#[test]
fn edited_keys_are_checked() {
    for name in [
        "indent-two.json",
        "code-keys.json",
        "hooks-each-type.json",
        "crlf.json",
    ] {
        clean(&value_of(&read("settings", name)));
    }

    for list in ["allow", "ask", "deny"] {
        clean(&json!({ "permissions": { list: ["Bash(echo sample:*)", "Read(./a/**)"] } }));
        let path = format!("permissions.{list}[1]");
        flagged(&json!({ "permissions": { list: ["Read", ""] } }), &path);
        flagged(
            &json!({ "permissions": { list: ["Read", "Read(\u{1b}x)"] } }),
            &path,
        );
    }

    for mode in [
        "default",
        "acceptEdits",
        "plan",
        "auto",
        "dontAsk",
        "bypassPermissions",
    ] {
        clean(&json!({ "permissions": { "defaultMode": mode } }));
    }
    // An unknown mode runs as the default one and is confirmed as code, not refused.
    clean(&json!({ "permissions": { "defaultMode": "sampleMode" } }));

    clean(&json!({ "permissions": { "additionalDirectories": [abs("a"), abs("b")] } }));
    flagged(
        &json!({ "permissions": { "additionalDirectories": [abs("a"), "relative/sample"] } }),
        "permissions.additionalDirectories[1]",
    );

    clean(&json!({ "env": { "SAMPLE_VAR": "sample", "_SAMPLE_2": "" } }));
    flagged(
        &json!({ "env": { "SAMPLE_VAR": "a\u{0}b" } }),
        "env.SAMPLE_VAR",
    );
    flagged_under(&json!({ "env": { "1BAD": "sample" } }), "env");
    flagged_under(&json!({ "env": { "SAMPLE-DASH": "sample" } }), "env");

    for model in ["sample-model", "sample/model:1@x[1m]", "a.b_c"] {
        clean(&json!({ "model": model }));
    }
    for model in ["sample model", "", "sample!"] {
        flagged(&json!({ "model": model }), "model");
    }

    clean(&json!({ "statusLine": { "type": "command", "command": "echo sample", "padding": 0 } }));
    clean(&json!({ "statusLine": { "type": "command", "command": "echo sample" } }));
    let line = |v: Value| json!({ "statusLine": v });
    flagged(
        &line(json!({ "type": "sample", "command": "echo" })),
        "statusLine.type",
    );
    flagged(
        &line(json!({ "type": "command", "command": "" })),
        "statusLine.command",
    );
    flagged(
        &line(json!({ "type": "command", "command": "a\u{0}b" })),
        "statusLine.command",
    );
    flagged(
        &line(json!({ "type": "command", "command": "echo", "padding": 1.5 })),
        "statusLine.padding",
    );
    flagged(
        &line(json!({ "type": "command", "command": "echo", "padding": -1 })),
        "statusLine.padding",
    );

    clean(&json!({ "outputStyle": "sample-style" }));
    flagged(&json!({ "outputStyle": "" }), "outputStyle");
    flagged(&json!({ "outputStyle": "sample\u{7}" }), "outputStyle");

    clean(&json!({ "disableAllHooks": true }));
    clean(&json!({ "disableAllHooks": false }));
    flagged(&json!({ "disableAllHooks": "yes" }), "disableAllHooks");

    let good = json!({ "type": "command", "command": "echo sample", "timeout": 30 });
    clean(&stop(
        json!([good.clone(), { "type": "command", "command": "echo two" }]),
    ));
    clean(&json!({ "hooks": { "PreToolUse": [
        { "matcher": "Bash", "hooks": [good.clone()] },
        { "hooks": [good.clone()] }
    ] } }));
    flagged(
        &stop(json!([good.clone(), { "type": "command", "command": "echo", "timeout": 0 }])),
        "hooks.Stop[0].hooks[1].timeout",
    );
    flagged(
        &stop(json!([good.clone(), { "type": "command", "command": "echo", "timeout": 2.5 }])),
        "hooks.Stop[0].hooks[1].timeout",
    );
    flagged(
        &stop(json!([{ "type": "command", "command": "" }])),
        "hooks.Stop[0].hooks[0].command",
    );
    flagged(
        &stop(json!([{ "type": "command", "command": "a\u{0}b" }])),
        "hooks.Stop[0].hooks[0].command",
    );
    flagged_under(
        &stop(json!([{ "command": "echo sample" }])),
        "hooks.Stop[0].hooks[0]",
    );
}

fn holds(limit: usize, path: &str, make: impl Fn(usize) -> Value) {
    clean(&make(limit));
    flagged(&make(limit + 1), path);
}

fn chars(count: usize) -> String {
    "\u{e9}".repeat(count)
}

#[test]
fn setting_limits_hold_at_n_and_n_plus_one() {
    for list in ["allow", "ask", "deny"] {
        let rules =
            |count: usize| -> Vec<String> { (0..count).map(|i| format!("Read(./{i})")).collect() };
        holds(
            n(MAX_RULES),
            &format!("permissions.{list}"),
            |c| json!({ "permissions": { list: rules(c) } }),
        );
        holds(
            n(MAX_RULE_CHARS),
            &format!("permissions.{list}[0]"),
            |c| json!({ "permissions": { list: [chars(c)] } }),
        );
        flagged(
            &json!({ "permissions": { list: [""] } }),
            &format!("permissions.{list}[0]"),
        );
        clean(&json!({ "permissions": { list: ["R"] } }));
    }

    holds(
        n(MAX_EXTRA_DIRS),
        "permissions.additionalDirectories",
        |c| {
            let dirs: Vec<String> = (0..c).map(|i| abs(&i.to_string())).collect();
            json!({ "permissions": { "additionalDirectories": dirs } })
        },
    );
    let root = abs("");
    holds(
        n(MAX_PATH_CHARS),
        "permissions.additionalDirectories[0]",
        |c| {
            let path = format!("{root}{}", chars(c - root.chars().count()));
            json!({ "permissions": { "additionalDirectories": [path] } })
        },
    );

    holds(n(MAX_ENV_VARS), "env", |c| {
        let vars: serde_json::Map<String, Value> = (0..c)
            .map(|i| (format!("SAMPLE_{i}"), json!("x")))
            .collect();
        json!({ "env": vars })
    });
    holds(
        n(MAX_ENV_VALUE_CHARS),
        "env.SAMPLE_VAR",
        |c| json!({ "env": { "SAMPLE_VAR": chars(c) } }),
    );
    clean(&json!({ "env": { "A".repeat(256): "x" } }));
    flagged_under(&json!({ "env": { "A".repeat(257): "x" } }), "env");

    holds(200, "model", |c| json!({ "model": "m".repeat(c) }));
    clean(&json!({ "model": "m" }));

    holds(
        n(MAX_COMMAND_CHARS),
        "statusLine.command",
        |c| json!({ "statusLine": { "type": "command", "command": chars(c) } }),
    );
    holds(
        n(MAX_PADDING),
        "statusLine.padding",
        |c| json!({ "statusLine": { "type": "command", "command": "echo", "padding": c } }),
    );
    holds(
        n(MAX_STYLE_NAME_CHARS),
        "outputStyle",
        |c| json!({ "outputStyle": chars(c) }),
    );
    clean(&json!({ "outputStyle": "s" }));

    let hook = |command: String, timeout: Option<usize>| match timeout {
        Some(t) => json!({ "type": "command", "command": command, "timeout": t }),
        None => json!({ "type": "command", "command": command }),
    };
    holds(
        n(MAX_COMMAND_CHARS),
        "hooks.Stop[0].hooks[0].command",
        |c| stop(json!([hook(chars(c), None)])),
    );
    holds(
        n(MAX_HOOK_TIMEOUT_S),
        "hooks.Stop[0].hooks[0].timeout",
        |c| stop(json!([hook("echo".into(), Some(c))])),
    );
    clean(&stop(json!([hook("e".into(), Some(1))])));
    flagged(
        &stop(json!([hook("echo".into(), Some(0))])),
        "hooks.Stop[0].hooks[0].timeout",
    );
    holds(n(MAX_HOOKS_PER_GROUP), "hooks.Stop[0].hooks", |c| {
        let hooks: Vec<Value> = (0..c).map(|i| hook(format!("echo {i}"), None)).collect();
        stop(json!(hooks))
    });
    holds(n(MAX_HOOK_GROUPS), "hooks.Stop", |c| {
        let groups: Vec<Value> = (0..c)
            .map(|i| json!({ "hooks": [hook(format!("echo {i}"), None)] }))
            .collect();
        json!({ "hooks": { "Stop": groups } })
    });
    holds(n(MAX_MATCHER_CHARS), "hooks.PreToolUse[0].matcher", |c| {
        json!({ "hooks": { "PreToolUse": [
            { "matcher": chars(c), "hooks": [hook("echo".into(), None)] }
        ] } })
    });
}

#[test]
fn wrong_types_drop_the_file() {
    for value in [
        value_of(&read("settings", "wrong-type.json")),
        json!({ "permissions": "sample" }),
    ] {
        let found = problems(&value);
        assert_eq!(found.len(), 1, "{value}");
        assert!(
            found[0].message.starts_with(WHOLE_FILE),
            "{:?}",
            found[0].message
        );
    }
}

#[test]
fn unknown_keys_are_listed_not_checked() {
    let listed = |value: &Value, part: &str| {
        let (found, unchecked) = settings(value);
        let paths: Vec<&str> = found.iter().map(|p| p.path.as_str()).collect();
        assert!(paths.is_empty(), "{paths:?}");
        assert!(
            unchecked.iter().any(|k| k.contains(part)),
            "{part}: {unchecked:?}"
        );
    };
    listed(
        &value_of(&read("settings", "unknown-key.json")),
        "sampleUnknownKey",
    );
    listed(
        &json!({ "hooks": { "SampleUnknownEvent": [{ "hooks": [{ "type": "command", "command": "" }] }] } }),
        "SampleUnknownEvent",
    );
    listed(
        &json!({ "hooks": { "UserPromptSubmit": [{ "hooks": [{ "type": "prompt", "prompt": "Say sample.", "timeout": 0 }] }] } }),
        "UserPromptSubmit",
    );
    let each = value_of(&read("settings", "hooks-each-type.json"));
    for event in ["UserPromptSubmit", "Stop", "PostToolUse", "SessionStart"] {
        listed(&each, event);
    }
}

enum Node {
    Leaf(String),
    Tree(Vec<(String, Node)>),
}

fn put(tree: &mut Vec<(String, Node)>, path: &[&str], leaf: Value) {
    let (head, rest) = path.split_first().unwrap();
    if rest.is_empty() {
        assert!(tree.iter().all(|(k, _)| k != head), "{head} twice");
        tree.push((head.to_string(), Node::Leaf(leaf.to_string())));
        return;
    }
    let at = match tree.iter().position(|(k, _)| k == head) {
        Some(i) => i,
        None => {
            tree.push((head.to_string(), Node::Tree(Vec::new())));
            tree.len() - 1
        }
    };
    match &mut tree[at].1 {
        Node::Tree(sub) => put(sub, rest, leaf),
        Node::Leaf(_) => panic!("{head} is a value"),
    }
}

fn render(tree: &[(String, Node)]) -> String {
    let members: Vec<String> = tree
        .iter()
        .map(|(k, node)| match node {
            Node::Leaf(text) => format!("{}: {text}", json!(k)),
            Node::Tree(sub) => format!("{}: {}", json!(k), render(sub)),
        })
        .collect();
    format!("{{\n{}\n}}", members.join(",\n"))
}

fn group(matcher: &str, commands: &[&str]) -> Value {
    let hooks: Vec<Value> = commands
        .iter()
        .map(|c| json!({ "type": "command", "command": c }))
        .collect();
    json!({ "matcher": matcher, "hooks": hooks })
}

#[test]
fn code_keys_of_every_class_are_found() {
    let mut tree = Vec::new();
    let mut want = Vec::new();
    put(&mut tree, &["statusLine", "type"], json!("command"));
    put(
        &mut tree,
        &["statusLine", "command"],
        json!("echo sample-status"),
    );
    want.push(pair("statusLine.command", "echo sample-status"));
    put(
        &mut tree,
        &["hooks", "PreToolUse"],
        json!([group("Bash", &["echo sample-pre"])]),
    );
    want.push(pair("hooks.PreToolUse(Bash)", "echo sample-pre"));
    put(
        &mut tree,
        &["hooks", "PostToolUse"],
        json!([group("Edit", &["echo sample-post"])]),
    );
    want.push(pair("hooks.PostToolUse(Edit)", "echo sample-post"));
    put(&mut tree, &["env", "SAMPLE_PLAIN"], json!("plain"));
    put(
        &mut tree,
        &["env", "NODE_OPTIONS"],
        json!("--sample-loader"),
    );
    want.push(pair("env.NODE_OPTIONS", "--sample-loader"));
    for (i, key) in COMMAND_KEYS.iter().enumerate() {
        if key.starts_with("hooks") || key.contains('*') || *key == "statusLine.command" {
            continue;
        }
        let text = format!("echo sample-command-{i}");
        let path: Vec<&str> = key.split('.').collect();
        put(&mut tree, &path, json!(text));
        want.push(pair(key, &text));
    }
    let plugins = json!({ "sample-plugin@sample-market": true });
    for key in SERVER_KEYS {
        put(
            &mut tree,
            &key.split('.').collect::<Vec<_>>(),
            plugins.clone(),
        );
        want.push(pair(key, "{\"sample-plugin@sample-market\":true}"));
    }
    put(
        &mut tree,
        &["permissions", "allow"],
        json!(["Bash(echo sample:*)"]),
    );
    want.push(pair("permissions.allow", "Bash(echo sample:*)"));
    put(
        &mut tree,
        &["permissions", "defaultMode"],
        json!("acceptEdits"),
    );
    want.push(pair("permissions.defaultMode", "acceptEdits"));

    let found = code_keys(&value_of(&render(&tree)));
    assert_eq!(pairs(&found), want);
    assert_eq!(found[1].place, "A `PreToolUse` hook (`Bash`)");
    assert!(found.iter().all(|k| !k.place.trim().is_empty()));

    let fixture = code_keys(&value_of(&read("settings", "code-keys.json")));
    let keys: Vec<&str> = fixture.iter().map(|k| k.key.as_str()).collect();
    assert_eq!(
        keys,
        [
            "apiKeyHelper",
            "awsAuthRefresh",
            "statusLine.command",
            "env.NODE_OPTIONS",
            "env.CLAUDE_CODE_SHELL_PREFIX",
            "enabledPlugins",
            "permissions.defaultMode",
            "permissions.allow",
        ]
    );

    let agent = markdown_code_keys(ItemKind::Agent, &read("front-matter", "agent.md"));
    let hook = agent
        .iter()
        .find(|k| k.text.contains("echo sample"))
        .unwrap_or_else(|| panic!("{:?}", pairs(&agent)));
    assert!(hook.key.contains("hooks"), "{:?}", hook.key);
    assert!(hook.text.contains("PreToolUse"), "{:?}", hook.text);
    assert!(!hook.text.contains("Body"), "{:?}", hook.text);
    assert!(agent.iter().all(|k| !k.text.contains("Read, Bash")));

    let skill = markdown_code_keys(ItemKind::Skill, &read("front-matter", "skill.md"));
    assert!(
        skill.iter().any(|k| k.text.contains("Bash(echo sample)")),
        "{:?}",
        pairs(&skill)
    );

    let command = [
        "---",
        "description: Says sample",
        "---",
        "!`echo sample-run`",
        "! spaced",
        "Text with !`echo sample-inline` inside.",
        "```sh",
        "!`echo sample-fenced`",
        "```",
        "",
    ]
    .join("\n");
    let found = markdown_code_keys(ItemKind::Command, &command);
    let texts: Vec<&str> = found.iter().map(|k| k.text.as_str()).collect();
    assert_eq!(found.len(), 3, "{texts:?}");
    for run in [
        "echo sample-run",
        "echo sample-inline",
        "echo sample-fenced",
    ] {
        assert!(texts.iter().any(|t| t.contains(run)), "{texts:?}");
    }
    let as_skill = markdown_code_keys(ItemKind::Skill, &command);
    assert_eq!(as_skill.len(), 3);
    assert!(markdown_code_keys(ItemKind::Agent, &command).is_empty());
    let plain = read("front-matter", "command-plain.md");
    assert!(markdown_code_keys(ItemKind::Command, &plain).is_empty());
}

#[test]
fn loader_names_match_in_any_case() {
    let value = json!({ "env": {
        "Path": "/tmp/sample-bin",
        "node_options": "--sample",
        "Ld_Preload": "/tmp/sample.so",
        "PATHS": "/tmp/plain",
        "NODE_OPTIONS_X": "plain"
    } });
    let mut found: Vec<String> = code_keys(&value).into_iter().map(|k| k.key).collect();
    found.sort();
    assert_eq!(found, ["env.Ld_Preload", "env.Path", "env.node_options"]);
}

#[test]
fn unknown_mode_values_ask() {
    let mode = |m: &str| code_keys(&json!({ "permissions": { "defaultMode": m } }));
    for asks in ["acceptEdits", "autoApprove"] {
        assert_eq!(pairs(&mode(asks)), [pair("permissions.defaultMode", asks)]);
    }
    for quiet in ["default", "plan"] {
        assert!(mode(quiet).is_empty(), "{quiet}");
    }
}

#[test]
fn guards_are_found_and_lost() {
    let all = json!({
        "disableAllHooks": true,
        "permissions": {
            "deny": ["Read(./secrets/**)"],
            "ask": ["Bash(rm:*)"],
            "defaultMode": "plan"
        }
    });
    let guards = guard_keys(&all);
    assert_eq!(
        pairs(&guards),
        [
            pair("disableAllHooks", "true"),
            pair("permissions.deny", "Read(./secrets/**)"),
            pair("permissions.ask", "Bash(rm:*)"),
            pair("permissions.defaultMode", "plan"),
        ]
    );
    assert!(guard_keys(&json!({ "disableAllHooks": false })).is_empty());

    let lost = |old: Value, new: Value| lost_guards(&guard_keys(&old), &guard_keys(&new));
    let one = |old: Value, new: Value| {
        let found = lost(old, new);
        assert_eq!(found.len(), 1, "{:?}", pairs(&found));
        found.into_iter().next().unwrap()
    };
    let none = |old: Value, new: Value| {
        let found = lost(old, new);
        assert!(found.is_empty(), "{:?}", pairs(&found));
    };
    let mode = |m: &str| json!({ "permissions": { "defaultMode": m } });
    let deny = |rules: &[&str]| json!({ "permissions": { "deny": rules } });
    let ask = |rules: &[&str]| json!({ "permissions": { "ask": rules } });

    let hooks_on = one(json!({ "disableAllHooks": true }), json!({}));
    assert_eq!(hooks_on.place, "All hooks turn back on");
    assert_eq!(hooks_on.key, "disableAllHooks");
    one(
        json!({ "disableAllHooks": true }),
        json!({ "disableAllHooks": false }),
    );
    let rule = one(deny(&["Read(./a)", "Read(./b)"]), deny(&["Read(./a)"]));
    assert!(
        rule.place.starts_with("Deny rule removed"),
        "{}",
        rule.place
    );
    assert_eq!(rule.text, "Read(./b)");
    let rule = one(ask(&["Bash(rm:*)"]), json!({}));
    assert!(rule.place.starts_with("Ask rule removed"), "{}", rule.place);
    let plan = one(mode("plan"), json!({}));
    assert!(plan.place.contains("no longer `plan`"), "{}", plan.place);
    one(mode("plan"), mode("default"));
    one(mode("plan"), mode("acceptEdits"));

    none(mode("default"), json!({}));
    none(mode("default"), mode("plan"));
    none(deny(&["Read(./a)"]), deny(&["Read(./a)", "Read(./b)"]));
    none(
        deny(&["Read(./a)", "Read(./b)"]),
        deny(&["Read(./b)", "Read(./a)"]),
    );
    none(all.clone(), all.clone());

    let twice = one(deny(&["Read(./a)", "Read(./a)"]), deny(&["Read(./a)"]));
    assert_eq!(twice.text, "Read(./a)");
    assert_eq!(lost(deny(&["Read(./a)", "Read(./a)"]), json!({})).len(), 2);
}

#[test]
fn new_code_ignores_moves_and_removals() {
    let added = |old: Value, new: Value| new_code(&code_keys(&old), &code_keys(&new));
    let pre = |groups: Value| json!({ "hooks": { "PreToolUse": groups } });

    let changed = added(
        pre(json!([group("Bash", &["echo a"])])),
        pre(json!([group("Bash", &["echo b"])])),
    );
    assert_eq!(pairs(&changed), [pair("hooks.PreToolUse(Bash)", "echo b")]);

    let allow = |rules: &[&str]| json!({ "permissions": { "allow": rules } });
    let rule = added(allow(&["Read(./a)"]), allow(&["Read(./a)", "Read(./b)"]));
    assert_eq!(pairs(&rule), [pair("permissions.allow", "Read(./b)")]);

    let copy = added(
        pre(json!([group("Bash", &["echo a"])])),
        pre(json!([group("Bash", &["echo a", "echo a"])])),
    );
    assert_eq!(pairs(&copy), [pair("hooks.PreToolUse(Bash)", "echo a")]);

    let quiet = [
        (
            pre(json!([group("Bash", &["echo a", "echo b"])])),
            pre(json!([group("Bash", &["echo a"])])),
        ),
        (
            allow(&["Read(./a)", "Read(./b)"]),
            allow(&["Read(./b)", "Read(./a)"]),
        ),
        (
            pre(json!([group("Bash", &["echo a", "echo b"])])),
            pre(json!([
                group("Bash", &["echo a"]),
                group("Bash", &["echo b"])
            ])),
        ),
        (
            json!({ "env": { "NODE_OPTIONS": "--a" }, "model": "a" }),
            json!({ "model": "b", "env": { "NODE_OPTIONS": "--a" } }),
        ),
    ];
    for (old, new) in quiet {
        let found = added(old, new);
        assert!(found.is_empty(), "{:?}", pairs(&found));
    }

    let other = added(
        pre(json!([group("Bash", &["echo a", "echo b"])])),
        pre(json!([
            group("Bash", &["echo a"]),
            group("Edit", &["echo b"])
        ])),
    );
    assert_eq!(pairs(&other), [pair("hooks.PreToolUse(Edit)", "echo b")]);

    let mode = added(
        json!({}),
        json!({ "permissions": { "defaultMode": "acceptEdits" } }),
    );
    assert_eq!(
        pairs(&mode),
        [pair("permissions.defaultMode", "acceptEdits")]
    );
}

#[test]
fn default_mode_bypass_is_never_written() {
    let mode = |m: &str| json!({ "permissions": { "defaultMode": m } });
    let bypass = mode("bypassPermissions");
    let named = vec!["permissions.defaultMode".to_string()];
    assert_eq!(bypass_set(None, &bypass), named);
    assert_eq!(bypass_set(Some(&json!({})), &bypass), named);
    assert_eq!(bypass_set(Some(&mode("plan")), &bypass), named);
    assert!(bypass_set(Some(&bypass), &bypass).is_empty());
    let moved_on = json!({ "permissions": { "defaultMode": "bypassPermissions" }, "model": "b" });
    let before = json!({ "permissions": { "defaultMode": "bypassPermissions" }, "model": "a" });
    assert!(bypass_set(Some(&before), &moved_on).is_empty());
    assert!(bypass_set(Some(&bypass), &mode("plan")).is_empty());
    assert!(bypass_set(None, &mode("acceptEdits")).is_empty());

    let agent = |m: &str| {
        format!("---\nname: sample-agent\ndescription: Sample\npermissionMode: {m}\n---\nBody.\n")
    };
    let plain = "---\nname: sample-agent\ndescription: Sample\n---\nBody.\n";
    assert!(markdown_bypass_set(None, &agent("bypassPermissions")));
    assert!(markdown_bypass_set(
        Some(plain),
        &agent("bypassPermissions")
    ));
    assert!(markdown_bypass_set(
        Some(&agent("plan")),
        &agent("bypassPermissions")
    ));
    let same = agent("bypassPermissions");
    assert!(!markdown_bypass_set(Some(&same), &same));
    assert!(!markdown_bypass_set(
        Some(&same),
        &same.replace("Body.", "Other body.")
    ));
    assert!(!markdown_bypass_set(None, &agent("plan")));
    assert!(!markdown_bypass_set(Some(&same), plain));
}
