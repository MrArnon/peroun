// The stubs of lane A; its first test author deletes this file.
#![allow(unused_imports)]

use peroun_config::check::*;
use peroun_config::document::*;
use peroun_config::front::*;
use peroun_config::mask::*;
use peroun_config::*;
use serde_json::json;

const NOT_AVAILABLE: &str = "Not available yet";
const MASK: &str = "\u{2022}\u{2022}\u{2022}";

fn key(place: &str) -> CodeKey {
    CodeKey {
        place: place.to_string(),
        key: "apiKeyHelper".to_string(),
        text: "fake-helper".to_string(),
    }
}

#[test]
fn smoke_a_document_stubs() {
    let Err(e) = parse("{\"model\": \"fake\"}") else {
        panic!("parse is a stub");
    };
    assert_eq!((e.line as u64, e.column as u64), (1, 1));
    assert_eq!(e.message, NOT_AVAILABLE);

    let Err(p) = apply("{}", &[Edit::Remove(vec!["model".to_string()])]) else {
        panic!("apply is a stub");
    };
    assert_eq!(p.path, "");
    assert_eq!(p.message, NOT_AVAILABLE);
}

#[test]
fn smoke_a_check_stubs() {
    let value = json!({
        "apiKeyHelper": "fake-helper",
        "disableAllHooks": true,
        "permissions": { "defaultMode": "bypassPermissions", "deny": ["Bash(fake)"] }
    });
    let (problems, warnings) = settings(&json!({ "model": 7 }));
    assert!(problems.is_empty() && warnings.is_empty());
    let (problems, warnings) = check_markdown(ItemKind::Agent, "fake", "---\nname: [\n");
    assert!(problems.is_empty() && warnings.is_empty());
    assert!(code_keys(&value).is_empty());
    assert!(markdown_code_keys(ItemKind::Command, "!`echo fake`\n").is_empty());
    assert!(new_code(&[], &[key("apiKeyHelper")]).is_empty());
    assert!(guard_keys(&value).is_empty());
    assert!(lost_guards(&[key("disableAllHooks")], &[]).is_empty());
    assert!(bypass_set(None, &value).is_empty());
    let bypass = "---\npermissionMode: bypassPermissions\n---\n";
    assert!(!markdown_bypass_set(None, bypass));
}

#[test]
fn smoke_a_mask_and_front_stubs() {
    let value = json!({ "a": "fake", "b": ["fake-two", { "c": "fake-three" }], "n": 1, "t": true });
    assert_eq!(
        mask(&value),
        json!({ "a": MASK, "b": [MASK, { "c": MASK }], "n": 1, "t": true })
    );
    assert_eq!(mask_words("fake words here"), MASK);
    assert!(is_masked(&json!({ "plain": "fake" })));
    assert!(matches!(
        front_matter("---\nname: fake\n---\nbody\n"),
        Ok(None)
    ));
}
