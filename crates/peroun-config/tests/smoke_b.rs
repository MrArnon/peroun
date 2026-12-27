// The stubs of lane B; its first test author deletes this file.
#![allow(unused_imports)]

use std::path::Path;

use peroun_config::hooks::*;
use peroun_config::*;
use serde_json::json;

#[test]
fn smoke_b_hooks_stubs() {
    let value = json!({
        "hooks": {
            "PreToolUse": [
                { "matcher": "Bash", "hooks": [{ "type": "command", "command": "echo fake" }] }
            ]
        }
    });
    assert!(hooks_of(Level::User, None, &value).is_empty());
    assert!(hooks_of(Level::Project, Some(Path::new("/fake/work")), &value).is_empty());

    let add = HookChange::Add {
        event: "Stop".to_string(),
        matcher: None,
        json: json!({ "type": "command", "command": "echo fake-stop" }),
    };
    match hook_edits(&value, None, add) {
        Ok(edits) => assert!(edits.is_empty(), "the stub finds no edit"),
        Err(p) => panic!("the stub refuses nothing: {}", p.message),
    }
    match hook_edits(&value, None, HookChange::Remove) {
        Ok(edits) => assert!(edits.is_empty()),
        Err(p) => panic!("the stub refuses nothing: {}", p.message),
    }
}
