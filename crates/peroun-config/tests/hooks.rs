use std::path::Path;

use peroun_config::Level;
use peroun_config::document::apply;
use peroun_config::hooks::{Hook, HookChange, hook_edits, hooks_of};
use serde_json::{Value, json};

const LISTED: &str = r#"{
  "hooks": {
    "PreToolUse": [
      {
        "matcher": "Bash",
        "hooks": [
          { "type": "command", "command": "echo fake-one" },
          { "type": "command", "command": "echo fake-one" }
        ]
      },
      {
        "matcher": "*",
        "hooks": [ { "type": "command", "command": "echo fake-two", "timeout": 5 } ]
      }
    ],
    "Stop": [
      { "matcher": "", "hooks": [ { "type": "command", "command": "echo fake-three" } ] },
      { "hooks": [ { "type": "command", "command": "echo fake-four" } ] }
    ]
  }
}
"#;

type Place<'a> = (&'a str, Option<&'a str>, usize, usize, Option<&'a str>);

fn value(text: &str) -> Value {
    serde_json::from_str(text).unwrap()
}

fn listed(text: &str) -> Vec<Hook> {
    hooks_of(Level::User, None, &value(text))
}

fn edited(text: &str, hook: Option<&Hook>, change: HookChange) -> String {
    let edits = hook_edits(&value(text), hook, change)
        .unwrap_or_else(|p| panic!("{}: {}", p.path, p.message));
    apply(text, &edits).unwrap_or_else(|p| panic!("{}: {}", p.path, p.message))
}

fn command(text: &str) -> Value {
    json!({ "type": "command", "command": text })
}

fn is_key(key: &str) -> bool {
    key.len() == 16
        && key
            .chars()
            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
}

#[test]
fn hooks_are_listed_with_ids() {
    let hooks = listed(LISTED);
    let shape: Vec<Place<'_>> = hooks
        .iter()
        .map(|h| {
            let cmd = h.command.as_deref();
            (
                h.event.as_str(),
                h.matcher.as_deref(),
                h.group,
                h.index,
                cmd,
            )
        })
        .collect();
    assert_eq!(
        shape,
        vec![
            ("PreToolUse", Some("Bash"), 0, 0, Some("echo fake-one")),
            ("PreToolUse", Some("Bash"), 0, 1, Some("echo fake-one")),
            ("PreToolUse", None, 1, 0, Some("echo fake-two")),
            ("Stop", None, 0, 0, Some("echo fake-three")),
            ("Stop", None, 1, 0, Some("echo fake-four")),
        ]
    );
    for h in &hooks {
        assert_eq!(h.kind, "command");
        assert!(h.editable, "{}", h.event);
        assert!(is_key(&h.key), "{}", h.key);
    }
    assert_eq!(hooks[0].timeout, None);
    assert_eq!(hooks[2].timeout, Some(5));
    assert_eq!(
        hooks[2].json,
        json!({ "type": "command", "command": "echo fake-two", "timeout": 5 })
    );

    assert_eq!(hooks[0].json, hooks[1].json);
    assert_eq!((hooks[0].occurrence, hooks[1].occurrence), (0, 1));
    assert_ne!(hooks[0].key, hooks[1].key);
    let mut keys: Vec<&str> = hooks.iter().map(|h| h.key.as_str()).collect();
    keys.sort_unstable();
    keys.dedup();
    assert_eq!(keys.len(), hooks.len());

    let compact = serde_json::to_string(&value(LISTED)).unwrap();
    let pretty = serde_json::to_string_pretty(&value(LISTED)).unwrap();
    for text in [compact.as_str(), pretty.as_str()] {
        let again: Vec<String> = listed(text).into_iter().map(|h| h.key).collect();
        let first: Vec<String> = hooks.iter().map(|h| h.key.clone()).collect();
        assert_eq!(again, first);
    }

    let alpha = Path::new("/tmp/alpha-fake");
    let beta = Path::new("/tmp/beta-fake");
    let v = value(LISTED);
    let places = [
        hooks_of(Level::User, None, &v),
        hooks_of(Level::Project, Some(alpha), &v),
        hooks_of(Level::Project, Some(beta), &v),
        hooks_of(Level::Local, Some(alpha), &v),
    ];
    for (i, a) in places.iter().enumerate() {
        for b in places.iter().skip(i + 1) {
            for (x, y) in a.iter().zip(b.iter()) {
                assert_ne!(x.key, y.key, "{} at {}/{}", x.event, x.group, x.index);
            }
        }
    }
    assert!(listed(r#"{ "hooks": [1, 2] }"#).is_empty());
    assert!(listed(r#"{ "hooks": { "Stop": "fake" } }"#).is_empty());
    assert!(listed(r#"{ "model": "fake-model" }"#).is_empty());
}

const KEPT: &str = r#"{
  "hooks": {
    "FakeEvent": [
      { "hooks": [ { "type": "command", "command": "echo fake-unknown-event" } ] }
    ],
    "PreToolUse": [
      {
        "matcher": "Bash",
        "hooks": [
          {"type":"prompt",   "prompt":"Say fake."},
          { "type": "command", "command": "echo fake-async",  "async": true },
          { "type": "http", "url": "http://127.0.0.1:9/fake" },
          { "type": "command", "command": "echo fake-plain" }
        ]
      }
    ]
  }
}
"#;

#[test]
fn unknown_events_and_types_are_kept() {
    let hooks = listed(KEPT);
    let shape: Vec<(&str, &str, bool)> = hooks
        .iter()
        .map(|h| (h.event.as_str(), h.kind.as_str(), h.editable))
        .collect();
    assert_eq!(
        shape,
        vec![
            ("FakeEvent", "command", false),
            ("PreToolUse", "prompt", false),
            ("PreToolUse", "command", false),
            ("PreToolUse", "http", false),
            ("PreToolUse", "command", true),
        ]
    );
    assert_eq!(hooks[3].command, None);
    let managed = hooks_of(Level::Managed, None, &value(KEPT));
    assert!(managed.iter().all(|h| !h.editable));

    let plain = &hooks[4];
    let change = HookChange::Replace {
        json: json!({ "type": "command", "command": "echo fake-edited", "timeout": 7 }),
    };
    let out = edited(KEPT, Some(plain), change);
    for line in [
        r#"{ "hooks": [ { "type": "command", "command": "echo fake-unknown-event" } ] }"#,
        r#"{"type":"prompt",   "prompt":"Say fake."},"#,
        r#"{ "type": "command", "command": "echo fake-async",  "async": true },"#,
        r#"{ "type": "http", "url": "http://127.0.0.1:9/fake" },"#,
    ] {
        assert!(out.contains(line), "{line} lost from {out}");
    }
    assert_eq!(
        value(&out)["hooks"]["PreToolUse"][0]["hooks"][3],
        json!({ "type": "command", "command": "echo fake-edited", "timeout": 7 })
    );
}

const GROUPS: &str = r#"{
  "model": "fake-model",
  "hooks": {
    "PreToolUse": [
      { "matcher": "Bash", "hooks": [ { "type": "command", "command": "echo fake-a" } ] },
      { "matcher": "Edit", "hooks": [ { "type": "command", "command": "echo fake-b" } ] },
      { "hooks": [ { "type": "command", "command": "echo fake-c" } ] }
    ]
  }
}
"#;

fn add(text: &str, event: &str, matcher: Option<&str>, json: Value) -> Value {
    let change = HookChange::Add {
        event: event.to_string(),
        matcher: matcher.map(str::to_string),
        json,
    };
    value(&edited(text, None, change))
}

#[test]
fn new_hooks_join_their_matcher_group() {
    let new = command("echo fake-new");
    let v = add(GROUPS, "PreToolUse", Some("Edit"), new.clone());
    let groups = v["hooks"]["PreToolUse"].as_array().unwrap();
    assert_eq!(groups.len(), 3);
    assert_eq!(groups[1]["hooks"], json!([command("echo fake-b"), new]));
    assert_eq!(groups[0], value(GROUPS)["hooks"]["PreToolUse"][0]);

    let v = add(GROUPS, "PreToolUse", None, new.clone());
    assert_eq!(
        v["hooks"]["PreToolUse"][2]["hooks"],
        json!([command("echo fake-c"), new])
    );
    assert_eq!(v["hooks"]["PreToolUse"].as_array().unwrap().len(), 3);

    let v = add(GROUPS, "PreToolUse", Some("Write"), new.clone());
    let groups = v["hooks"]["PreToolUse"].as_array().unwrap();
    assert_eq!(groups.len(), 4);
    assert_eq!(groups[3], json!({ "matcher": "Write", "hooks": [new] }));

    let alone = r#"{ "hooks": { "PreToolUse": [ { "matcher": "Bash", "hooks": [] } ] } }"#;
    let v = add(alone, "PreToolUse", None, new.clone());
    assert_eq!(v["hooks"]["PreToolUse"][1], json!({ "hooks": [new] }));
    assert!(v["hooks"]["PreToolUse"][1].get("matcher").is_none());

    let v = add(GROUPS, "Stop", None, new.clone());
    assert_eq!(v["hooks"]["Stop"], json!([{ "hooks": [new] }]));
    assert_eq!(
        v["hooks"]["PreToolUse"],
        value(GROUPS)["hooks"]["PreToolUse"]
    );
    assert_eq!(v["model"], "fake-model");

    for text in ["{ \"model\": \"fake-model\" }\n", "{}\n"] {
        let v = add(text, "Stop", Some("fake"), new.clone());
        assert_eq!(
            v["hooks"],
            json!({ "Stop": [{ "matcher": "fake", "hooks": [new] }] })
        );
    }
    let restore = HookChange::Restore {
        event: "PreToolUse".into(),
        matcher: Some("Edit".into()),
        json: new.clone(),
    };
    let v = value(&edited(GROUPS, None, restore));
    assert_eq!(
        v["hooks"]["PreToolUse"][1]["hooks"],
        json!([command("echo fake-b"), new])
    );
}

const EDITS: &str = r#"{
  "hooks": {
    "PreToolUse": [
      {
        "matcher": "Bash",
        "hooks": [
          { "type": "command", "command": "echo fake-first",  "timeout": 5 },
          { "type": "command", "command": "echo fake-second", "timeout": 6 }
        ]
      }
    ],
    "Stop": [ { "hooks": [ { "type": "command", "command": "echo fake-third" } ] } ]
  }
}
"#;

#[test]
fn edits_change_only_that_hook() {
    let hooks = listed(EDITS);
    let first = hooks
        .iter()
        .find(|h| h.command.as_deref() == Some("echo fake-first"))
        .unwrap();
    let replaced = json!({ "type": "command", "command": "echo fake-changed", "timeout": 9 });
    let out = edited(
        EDITS,
        Some(first),
        HookChange::Replace {
            json: replaced.clone(),
        },
    );
    let v = value(&out);
    assert_eq!(v["hooks"]["PreToolUse"][0]["hooks"][0], replaced);
    assert_eq!(v["hooks"]["PreToolUse"][0]["matcher"], "Bash");
    for line in [
        r#"{ "type": "command", "command": "echo fake-second", "timeout": 6 }"#,
        r#""Stop": [ { "hooks": [ { "type": "command", "command": "echo fake-third" } ] } ]"#,
    ] {
        assert!(out.contains(line), "{line} lost from {out}");
    }

    let no_timeout = command("echo fake-first");
    let out = edited(
        EDITS,
        Some(first),
        HookChange::Replace {
            json: no_timeout.clone(),
        },
    );
    let v = value(&out);
    assert_eq!(v["hooks"]["PreToolUse"][0]["hooks"][0], no_timeout);
    assert!(
        v["hooks"]["PreToolUse"][0]["hooks"][0]
            .get("timeout")
            .is_none()
    );
    assert_eq!(v["hooks"]["PreToolUse"][0]["hooks"][1]["timeout"], 6);

    let moved = EDITS.replace("fake-first", "fake-moved");
    assert!(
        hook_edits(
            &value(&moved),
            Some(first),
            HookChange::Replace { json: replaced }
        )
        .is_err()
    );
}
