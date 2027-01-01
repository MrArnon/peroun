mod config_common;

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use config_common::*;
use peroun_config::Level;
use peroun_lib::config::notify_hooks::{
    HooksState, notify_hooks_preview_with, notify_hooks_state_with, runs_helper,
};
use peroun_lib::config::rulings::record;
use peroun_lib::config::types::TEXT_OTHER_CONFIG_DIR;
use serde_json::{Value, json};

fn file_name() -> String {
    format!("peroun-notify{}", std::env::consts::EXE_SUFFIX)
}

// A fake helper file; the settings only ever name it.
fn helper_in(w: &World, dir: &str) -> PathBuf {
    let path = w.base.join(dir).join(file_name());
    put(&path, "fake helper\n");
    path
}

fn line(helper: &Path, arg: &str) -> String {
    format!("\"{}\" {arg}", helper.display())
}

fn entry(helper: &Path, arg: &str) -> Value {
    json!({ "type": "command", "command": line(helper, arg) })
}

fn cmd(text: &str) -> Value {
    json!({ "type": "command", "command": text })
}

fn user(w: &World) -> PathBuf {
    w.settings_of("user")
}

fn preview(w: &World, helper: &Path, on: bool) -> Result<Value, String> {
    w.run(|deps| notify_hooks_preview_with(deps, helper, on))
        .map(|p| serde_json::to_value(p).unwrap())
}

fn applied(w: &World, helper: &Path, on: bool) -> Value {
    let p = preview(w, helper, on).unwrap_or_else(|e| panic!("refused: {e}"));
    let saved = w.save(&held_id(&p));
    assert_eq!(saved["kind"], "saved", "{saved}");
    p
}

fn state(w: &World, helper: &Path, others: bool) -> (bool, bool) {
    let s: HooksState = w
        .run(|deps| notify_hooks_state_with(deps, helper, others))
        .unwrap_or_else(|e| panic!("{e}"));
    let v = serde_json::to_value(&s).unwrap();
    assert_eq!(v, json!({ "on": s.on, "others": s.others }));
    (s.on, s.others)
}

fn value(w: &World) -> Value {
    serde_json::from_str(&read(&user(w))).unwrap()
}

fn diff(preview: &Value) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for hunk in preview["diff"]["hunks"]
        .as_array()
        .cloned()
        .unwrap_or_default()
    {
        for l in hunk["lines"].as_array().unwrap() {
            let text = l["text"].as_str().unwrap_or("").trim();
            let text = text.strip_suffix(',').unwrap_or(text).trim_end();
            out.push((l["op"].as_str().unwrap().to_string(), text.to_string()));
        }
    }
    out
}

// The command lines a preview takes out and puts in, a line moved or re-punctuated counted
// on neither side.
fn changed_commands(preview: &Value) -> (Vec<String>, Vec<String>) {
    let mut net: HashMap<String, i32> = HashMap::new();
    for (op, text) in diff(preview) {
        if !text.contains("\"command\":") {
            continue;
        }
        match op.as_str() {
            "-" => *net.entry(text).or_default() -= 1,
            "+" => *net.entry(text).or_default() += 1,
            _ => {}
        }
    }
    let (mut gone, mut added) = (Vec::new(), Vec::new());
    for (text, n) in net {
        for _ in 0..n.unsigned_abs() {
            if n < 0 {
                gone.push(text.clone());
            } else {
                added.push(text.clone());
            }
        }
    }
    gone.sort();
    added.sort();
    (gone, added)
}

fn names(lines: &[String], helper: &Path, arg: &str) -> bool {
    let name = file_name();
    let shown = serde_json::to_string(&line(helper, arg)).unwrap();
    lines
        .iter()
        .any(|l| l.contains(&name) && l.contains(&shown))
}

fn count_of(v: &Value, command: &str) -> usize {
    let mut n = 0;
    for groups in v["hooks"].as_object().into_iter().flat_map(|m| m.values()) {
        for group in groups.as_array().into_iter().flatten() {
            for hook in group["hooks"].as_array().into_iter().flatten() {
                n += usize::from(hook["command"] == command);
            }
        }
    }
    n
}

#[test]
fn hook_entries_preview_exactly_three() {
    let w = World::new();
    let helper = helper_in(&w, "fake-bin");
    let p = preview(&w, &helper, true).unwrap_or_else(|e| panic!("{e}"));
    held_id(&p);
    let (gone, added) = changed_commands(&p);
    assert!(gone.is_empty(), "{gone:?}");
    assert_eq!(added.len(), 3, "{added:?}");
    assert!(names(&added, &helper, "working"), "{added:?}");
    assert!(names(&added, &helper, "waiting"), "{added:?}");
    assert!(names(&added, &helper, "finished"), "{added:?}");
    assert!(
        !user(&w).exists(),
        "nothing is written before the confirmation"
    );

    assert_eq!(w.save(&held_id(&p))["kind"], "saved");
    asked_once_with(&w, &file_name());
    let v = value(&w);
    assert_eq!(
        v,
        json!({ "hooks": {
            "UserPromptSubmit": [{ "hooks": [entry(&helper, "working")] }],
            "Notification": [{ "hooks": [entry(&helper, "waiting")] }],
            "Stop": [{ "hooks": [entry(&helper, "finished")] }],
        } })
    );
    assert_eq!(state(&w, &helper, false), (true, false));

    w.consent.clear();
    let again = preview(&w, &helper, true);
    if let Ok(p) = &again {
        let (gone, added) = changed_commands(p);
        assert!(gone.is_empty() && added.is_empty(), "{p}");
        if p["previewId"].is_string() {
            w.save(&held_id(p));
        }
    }
    assert_eq!(value(&w), v, "an entry already there is not added twice");

    let w = World::new();
    let helper = helper_in(&w, "fake-bin");
    let kept = json!({
        "model": "fake-model",
        "hooks": {
            "PreToolUse": [{ "matcher": "Bash", "hooks": [cmd("echo fake-pre")] }],
            "Stop": [{ "hooks": [cmd("echo fake-stop"), entry(&helper, "finished")] }],
        }
    });
    put_json(&user(&w), &kept);
    let p = applied(&w, &helper, true);
    let (_, added) = changed_commands(&p);
    assert_eq!(added.len(), 2, "only the missing entries: {added:?}");
    assert!(names(&added, &helper, "working"), "{added:?}");
    assert!(names(&added, &helper, "waiting"), "{added:?}");
    let mut want = kept.clone();
    want["hooks"]["UserPromptSubmit"] = json!([{ "hooks": [entry(&helper, "working")] }]);
    want["hooks"]["Notification"] = json!([{ "hooks": [entry(&helper, "waiting")] }]);
    assert_eq!(value(&w), want);

    let w = World::new();
    let helper = helper_in(&w, "fake-bin");
    put_json(
        &user(&w),
        &json!({ "hooks": { "Stop": [{ "hooks": [cmd("echo fake-stop")] }] } }),
    );
    applied(&w, &helper, true);
    assert_eq!(
        value(&w)["hooks"],
        json!({
            "Stop": [{ "hooks": [cmd("echo fake-stop"), entry(&helper, "finished")] }],
            "UserPromptSubmit": [{ "hooks": [entry(&helper, "working")] }],
            "Notification": [{ "hooks": [entry(&helper, "waiting")] }],
        }),
        "the Stop entry joins the existing group, the others get groups of their own"
    );
}

#[test]
fn off_removes_only_peroun_s_entries() {
    let w = World::new();
    let helper = helper_in(&w, "fake-bin");
    let file = user(&w);
    put_json(
        &file,
        &json!({
            "model": "fake-model",
            "hooks": {
                "PreToolUse": [{ "matcher": "Bash", "hooks": [cmd("echo fake-pre")] }],
                "Stop": [{ "hooks": [cmd("echo fake-stop")] }],
            }
        }),
    );
    let before = fs::read(&file).unwrap();
    applied(&w, &helper, true);
    let backups = w.backups_of(&file).len();
    assert!(backups >= 1, "a backup before the write");

    let p = applied(&w, &helper, false);
    let (gone, added) = changed_commands(&p);
    assert!(added.is_empty(), "{added:?}");
    assert_eq!(gone.len(), 3, "{gone:?}");
    assert!(names(&gone, &helper, "working"));
    assert!(names(&gone, &helper, "waiting") && names(&gone, &helper, "finished"));
    assert_eq!(
        fs::read(&file).unwrap(),
        before,
        "the other settings come back byte for byte"
    );
    assert!(w.backups_of(&file).len() > backups);
    assert_eq!(state(&w, &helper, false), (false, false));

    let w = World::new();
    let helper = helper_in(&w, "fake-bin");
    let dir = helper.parent().unwrap();
    let decoys = [
        cmd(&format!("{} --loud", line(&helper, "waiting"))),
        cmd(&format!(
            "\"{}\" finished",
            dir.join("peroun-notify-extra").display()
        )),
        cmd(&line(&helper, "started")),
        cmd("echo peroun-notify waiting"),
        cmd(&format!("\"{}\"", helper.display())),
    ];
    put_json(
        &user(&w),
        &json!({ "hooks": {
            "Notification": [{
                "matcher": "permission_prompt",
                "hooks": [entry(&helper, "waiting"), cmd("echo fake-note")],
            }],
            "Stop": [
                { "hooks": [entry(&helper, "finished")] },
                { "hooks": decoys.clone() },
            ],
        } }),
    );
    let p = applied(&w, &helper, false);
    let (gone, added) = changed_commands(&p);
    assert!(added.is_empty(), "{added:?}");
    assert_eq!(gone.len(), 2, "exactly Peroun's entries go: {gone:?}");
    assert_eq!(
        value(&w)["hooks"],
        json!({
            "Notification": [{ "matcher": "permission_prompt", "hooks": [cmd("echo fake-note")] }],
            "Stop": [{ "hooks": decoys }],
        })
    );
}

#[test]
fn a_moved_helper_is_still_found_and_removed() {
    let w = World::new();
    let old = helper_in(&w, "old-place");
    let new = helper_in(&w, "new-place");
    put_json(
        &user(&w),
        &json!({ "hooks": {
            "Notification": [
                { "hooks": [entry(&old, "waiting")] },
                { "matcher": "idle_prompt", "hooks": [entry(&old, "waiting"), cmd("echo fake-idle")] },
            ],
            "Stop": [{ "hooks": [cmd("echo fake-stop"), entry(&old, "finished")] }],
        } }),
    );
    let p = applied(&w, &new, false);
    let (gone, added) = changed_commands(&p);
    assert!(added.is_empty(), "{added:?}");
    assert_eq!(gone.len(), 3, "{gone:?}");
    assert!(names(&gone, &old, "waiting") && names(&gone, &old, "finished"));
    let v = value(&w);
    assert_eq!(
        v["hooks"],
        json!({
            "Notification": [{ "matcher": "idle_prompt", "hooks": [cmd("echo fake-idle")] }],
            "Stop": [{ "hooks": [cmd("echo fake-stop")] }],
        })
    );
    assert_eq!(count_of(&v, &line(&old, "waiting")), 0);

    applied(&w, &new, true);
    let v = value(&w);
    assert_eq!(count_of(&v, &line(&new, "waiting")), 1);
    assert_eq!(count_of(&v, &line(&new, "finished")), 1);
    assert_eq!(state(&w, &new, true), (true, true));
}

#[test]
fn read_only_levels_are_refused() {
    let w = World::new();
    let helper = helper_in(&w, "fake-bin");
    let file = user(&w);
    put_json(
        &file,
        &json!({ "hooks": {
            "Notification": [{ "hooks": [entry(&helper, "waiting")] }],
            "Stop": [{ "hooks": [cmd("echo fake-stop")] }],
        } }),
    );
    let early = held_id(&preview(&w, &helper, true).unwrap());
    let before = read(&file);
    record(
        &w.state.rulings,
        None,
        &[(file.clone(), Level::User, TEXT_OTHER_CONFIG_DIR)],
    );

    for on in [true, false] {
        assert_refused_with(&preview(&w, &helper, on), TEXT_OTHER_CONFIG_DIR);
    }
    assert_eq!(
        w.save_raw(&early),
        Err(TEXT_OTHER_CONFIG_DIR.to_string()),
        "a preview made before the level turned read-only"
    );
    assert_eq!(read(&file), before);
    assert!(w.backups_of(&file).is_empty());
    assert!(w.consent.asked_nothing());
}

#[test]
fn the_state_reports_both_switches() {
    let w = World::new();
    let helper = helper_in(&w, "fake-bin");
    for others in [false, true] {
        assert_eq!(state(&w, &helper, others), (false, others), "no file");
    }

    let file = user(&w);
    let cases = [
        (json!({ "model": "fake-model" }), false),
        (
            json!({ "hooks": { "Stop": [{ "hooks": [entry(&helper, "finished")] }] } }),
            false,
        ),
        (
            json!({ "hooks": { "Notification": [{ "hooks": [entry(&helper, "waiting")] }] } }),
            false,
        ),
        (
            json!({ "hooks": {
                "Notification": [{ "hooks": [entry(&helper, "finished")] }],
                "Stop": [{ "hooks": [entry(&helper, "waiting")] }],
            } }),
            false,
        ),
        (
            json!({ "hooks": {
                "Notification": [{ "hooks": [entry(&helper, "waiting")] }],
                "Stop": [{ "hooks": [cmd("echo fake-stop"), entry(&helper, "finished")] }],
            } }),
            false,
        ),
        (
            json!({ "hooks": {
                "UserPromptSubmit": [{ "hooks": [entry(&helper, "working")] }],
                "Notification": [{ "hooks": [entry(&helper, "waiting")] }],
                "Stop": [{ "hooks": [cmd("echo fake-stop"), entry(&helper, "finished")] }],
            } }),
            true,
        ),
    ];
    for (settings, on) in cases {
        put_json(&file, &settings);
        for others in [false, true] {
            assert_eq!(state(&w, &helper, others), (on, others), "{settings}");
        }
    }
}

#[test]
fn only_the_helper_with_one_state_word_is_peroun_s() {
    let helper = PathBuf::from("/fake/apps").join(file_name());
    let quoted = |rest: &str| format!("\"/elsewhere/{}\"{rest}", file_name());
    for (command, ours) in [
        (format!("{} waiting", file_name()), true),
        (format!("  /moved/{}   finished  ", file_name()), true),
        (quoted(" waiting"), true),
        (quoted(" finished now"), false),
        (quoted("waiting"), false),
        (format!("\"/elsewhere/{} waiting", file_name()), false),
        (format!("{} started", file_name()), false),
        (file_name(), false),
        ("fake-other-notify waiting".to_string(), false),
    ] {
        assert_eq!(runs_helper(&command, &helper), ours, "{command}");
    }
    assert!(!runs_helper("peroun-notify waiting", Path::new("/")));
    let upper = format!("{} waiting", file_name().to_uppercase());
    assert_eq!(runs_helper(&upper, &helper), cfg!(windows), "{upper}");
    if cfg!(windows) {
        assert!(runs_helper("peroun-notify waiting", &helper));
    }
}
