// The stubs of lane D; its first test author deletes this file.
#![allow(unused_imports)]

use peroun_config::applies::*;
use peroun_config::*;
use serde_json::json;

#[test]
fn smoke_d_applies_stubs() {
    let all = [
        Category::Instructions,
        Category::Memory,
        Category::Permissions,
        Category::Environment,
        Category::Model,
        Category::StatusLine,
        Category::OutputStyle,
        Category::Hooks,
        Category::Agents,
        Category::Commands,
        Category::Skills,
        Category::OutputStyles,
        Category::Other,
    ];
    for c in all {
        assert!(matches!(applies(c), Applies::Restart));
    }
    let got = changed(&json!({ "model": "fake-a" }), &json!({ "model": "fake-b" }));
    assert!(
        matches!(got.as_slice(), [Category::Other]),
        "{} categories",
        got.len()
    );
}
