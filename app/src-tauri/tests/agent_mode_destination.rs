use peroun_lib::drop_disallowed_mode_updates;
use serde_json::{Value, json};

fn set_mode(destination: Option<&str>) -> Value {
    let mut update = json!({ "type": "setMode", "mode": "acceptEdits" });
    if let Some(d) = destination {
        update["destination"] = json!(d);
    }
    update
}

#[test]
fn user_settings_set_mode_is_dropped_from_events_and_responses() {
    let rule =
        json!({ "type": "addRules", "rules": [], "behavior": "allow", "destination": "session" });
    for key in ["suggestions", "updatedPermissions"] {
        let mut value = json!({
            key: [
                set_mode(Some("userSettings")),
                set_mode(Some("projectSettings")),
                set_mode(Some("localSettings")),
                set_mode(None),
                set_mode(Some("session")),
                rule,
            ],
        });
        drop_disallowed_mode_updates(&mut value);
        assert_eq!(
            value[key],
            json!([set_mode(Some("session")), rule]),
            "{key}"
        );
    }
}
