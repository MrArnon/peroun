use peroun_config::applies::{Applies, Category, applies, changed};
use serde_json::{Value, json};

fn base() -> Value {
    json!({
        "permissions": { "allow": ["Bash(echo sample)"], "defaultMode": "default" },
        "env": { "FAKE_VAR": "fake-one", "ANTHROPIC_MODEL": "m-env-fake" },
        "model": "m-fake",
        "statusLine": { "type": "command", "command": "echo sample" },
        "outputStyle": "sample-style",
        "hooks": { "Stop": [{ "hooks": [{ "type": "command", "command": "echo sample" }] }] },
        "disableAllHooks": false,
        "cleanupPeriodDays": 30
    })
}

fn with(path: &[&str], value: Value) -> Value {
    let mut v = base();
    let mut at = &mut v;
    for key in &path[..path.len() - 1] {
        at = &mut at[*key];
    }
    at[path[path.len() - 1]] = value;
    v
}

fn without(key: &str) -> Value {
    let mut v = base();
    v.as_object_mut().unwrap().remove(key);
    v
}

#[test]
fn changed_categories() {
    let old = base();
    assert_eq!(changed(&old, &base()), Vec::<Category>::new());

    let one = [
        (
            with(&["permissions", "allow"], json!(["Read(./fake/**)"])),
            Category::Permissions,
        ),
        (
            with(&["permissions", "defaultMode"], json!("plan")),
            Category::Permissions,
        ),
        (
            with(&["env", "FAKE_VAR"], json!("fake-two")),
            Category::Environment,
        ),
        (
            with(&["env", "FAKE_NEW"], json!("fake-three")),
            Category::Environment,
        ),
        (with(&["model"], json!("m-other")), Category::Model),
        (without("model"), Category::Model),
        (
            with(&["statusLine", "padding"], json!(2)),
            Category::StatusLine,
        ),
        (
            with(&["outputStyle"], json!("other-style")),
            Category::OutputStyle,
        ),
        (with(&["hooks", "Stop"], json!([])), Category::Hooks),
        (with(&["disableAllHooks"], json!(true)), Category::Hooks),
        (with(&["cleanupPeriodDays"], json!(7)), Category::Other),
        (with(&["fakeUnknownKey"], json!(true)), Category::Other),
    ];
    for (new, want) in one {
        assert_eq!(changed(&old, &new), vec![want], "{new}");
    }

    let mut two = with(&["model"], json!("m-other"));
    two["hooks"] = json!({});
    assert_eq!(changed(&old, &two), vec![Category::Model, Category::Hooks]);

    let mut others = with(&["cleanupPeriodDays"], json!(1));
    others["fakeUnknownKey"] = json!("x");
    assert_eq!(changed(&old, &others), vec![Category::Other]);

    let env_model = with(&["env", "ANTHROPIC_MODEL"], json!("m-env-other"));
    assert_eq!(
        changed(&old, &env_model),
        vec![Category::Environment, Category::Model]
    );
    let mut env_model_gone = base();
    env_model_gone["env"]
        .as_object_mut()
        .unwrap()
        .remove("ANTHROPIC_MODEL");
    assert_eq!(
        changed(&old, &env_model_gone),
        vec![Category::Environment, Category::Model]
    );

    assert_eq!(changed(&json!({}), &json!({})), Vec::<Category>::new());
    assert_eq!(
        changed(
            &json!({}),
            &json!({ "permissions": { "deny": ["Read(./fake)"] } })
        ),
        vec![Category::Permissions]
    );
}

#[test]
fn applies_follows_the_probe() {
    let table = [
        (Category::Permissions, Applies::Now),
        (Category::Environment, Applies::Now),
        (Category::Hooks, Applies::Now),
        (Category::OutputStyle, Applies::Now),
        (Category::Model, Applies::NewSession),
        (Category::Agents, Applies::NewSession),
        (Category::Instructions, Applies::Restart),
        (Category::Memory, Applies::Restart),
        (Category::Commands, Applies::Restart),
        (Category::Skills, Applies::Restart),
        (Category::OutputStyles, Applies::Restart),
        (Category::StatusLine, Applies::Restart),
        (Category::Other, Applies::Restart),
    ];
    for (category, want) in table {
        let name = format!("{category:?}");
        assert_eq!(applies(category), want, "{name}");
    }
}
