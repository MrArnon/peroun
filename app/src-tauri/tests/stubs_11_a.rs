// The account stubs P11-T02 leaves for the core's sign-in lane, which deletes this file.
#[path = "helpers/account_harness.rs"]
mod harness;

use harness::*;
use peroun_lib::PtyHub;
use peroun_lib::agents::account::{
    Offers, SignInPhase, SignInTabs, account_sign_in_code, account_sign_in_tab_code,
    account_sign_in_tab_state, check_code, choices_with, offers_with, sign_in_cancel,
    status_during_with, status_with, tab_code_with, tab_state_with, terminal_spec_with,
};
use serde_json::{Value, json};
use tauri::async_runtime::block_on;
use tauri::test::{mock_builder, mock_context, noop_assets};

const NOT_AVAILABLE: &str = "Not available yet";
const FAKE_CODE: &str = "fake-code-0000#fake-state-0000";

fn signed_out_text() -> String {
    fixture("status-signed-out.json")["json"].to_string()
}

#[test]
fn the_new_commands_answer_not_available_yet() {
    assert_eq!(
        account_sign_in_code("login-fake-1".into(), FAKE_CODE.into()),
        Err(NOT_AVAILABLE.to_string())
    );
    let app = mock_builder().build(mock_context(noop_assets())).unwrap();
    let h = app.handle().clone();
    assert_eq!(
        block_on(account_sign_in_tab_code(
            h.clone(),
            "pty-fake-1".into(),
            FAKE_CODE.into()
        )),
        Err(NOT_AVAILABLE.to_string())
    );
    let state = block_on(account_sign_in_tab_state(h, "pty-fake-1".into()));
    assert_eq!(state.err().as_deref(), Some(NOT_AVAILABLE));
}

#[test]
fn every_code_is_refused() {
    for code in [
        FAKE_CODE,
        "  fake-code-0000#fake-state-0000  ",
        "fakecode",
        "fake#x",
        "",
    ] {
        for state in [None, Some("fake-state-0000")] {
            assert!(check_code(code, state).is_err(), "{code:?} with {state:?}");
        }
    }
}

#[test]
fn the_tab_seams_know_no_tab() {
    let hub = PtyHub::default();
    let tabs = SignInTabs::default();
    assert!(tab_code_with(&hub, &tabs, "pty-fake-1", FAKE_CODE).is_err());
    assert!(tab_state_with(&hub, &tabs, "pty-fake-1").is_err());
}

#[test]
fn the_terminal_spec_is_a_login() {
    let lab = Lab::new();
    let parts = lab.parts(lab.owner_env(), ruled_version(), Clock::real());
    let deps = parts.deps();
    for choice in [None, Some("fake-choice")] {
        let (_spec, title, login) = terminal_spec_with(&deps, None, choice);
        assert!(login, "{choice:?}");
        assert!(!title.is_empty(), "{choice:?}");
    }
    assert!(parts.tabs().is_empty(), "a spec opens no tab");
}

#[test]
fn the_status_during_a_sign_in_answers_as_the_status() {
    let lab = Lab::new();
    lab.status_answer(&signed_out_text(), 1);
    let parts = lab.parts(lab.owner_env(), ruled_version(), Clock::real());
    let deps = parts.deps();
    let during = status_json(&status_during_with(&deps));
    assert_eq!(during, status_json(&status_with(&deps)));
    assert_eq!(during["state"], "signedOut");
}

#[test]
fn offers_follow_the_1_1_0_route() {
    let shape = Offers {
        login: true,
        status: true,
        logout: true,
        choices: vec![String::from("plain")],
    };
    assert_eq!(shape.choices, ["plain"]);

    let lab = Lab::new();
    let parts = lab.parts(lab.owner_env(), ruled_version(), Clock::real());
    let offers = offers_with(&parts.deps()).expect("the recognised version answers");
    assert!(
        offers.login && offers.status,
        "the recognised version signs in here"
    );

    let other = lab.parts(lab.owner_env(), "not a version", Clock::real());
    if let Ok(offers) = offers_with(&other.deps()) {
        assert!(!offers.login, "another version goes to the terminal");
    }
}

#[test]
fn code_refused_is_a_phase_never_sent() {
    assert_eq!(
        serde_json::to_value(SignInPhase::CodeRefused).unwrap(),
        json!("codeRefused")
    );

    let lab = Lab::new();
    let url = fake_url("no-browser");
    let mut steps = Vec::new();
    for step in login_steps("login-subscription.json", &url) {
        let address = step == format!("print {url}");
        steps.push(step);
        if address {
            steps.push(format!("browser {url}"));
        }
    }
    steps.push("wait".into());
    lab.script(&steps);
    let parts = lab.parts(lab.owner_env(), ruled_version(), Clock::real());
    let choices = serde_json::to_value(choices_with(&parts.deps())).unwrap();
    let choice = choices[0]["id"].as_str().expect("a choice").to_string();
    let run = spawn_sign_in(parts, &choice);
    let first = run.next_event(WAIT).expect("the address is shown");
    assert_eq!(phase(&first), "url", "{first}");
    let login_id = field(&first, "loginId").unwrap().to_string();
    sign_in_cancel(&login_id);
    let (events, _) = run.finish(WAIT);
    for event in std::iter::once(&first).chain(events.iter()) {
        let fields = event.as_object().expect("an event is an object");
        assert!(!fields.contains_key("noBrowser"), "{event}");
        assert_ne!(event["phase"], Value::from("codeRefused"), "{event}");
    }
}
