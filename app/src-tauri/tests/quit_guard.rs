use peroun_lib::activity::ActivityReport;
use peroun_lib::editor::guard::GuardState;
use serde_json::json;

fn report(sessions: usize, quit_guard: bool) -> ActivityReport {
    let list: Vec<_> = (0..sessions)
        .map(|i| {
            json!({
                "key": format!("fake-session-{i}"),
                "name": format!("Fake session {i}"),
                "kind": "chat",
                "state": "working",
                "at": null,
            })
        })
        .collect();
    serde_json::from_value(json!({
        "sessions": list,
        "keepAwake": true,
        "displaySleep": true,
        "quitGuard": quit_guard,
    }))
    .expect("a built activity report")
}

#[test]
fn dirty_holds_any_exit() {
    let state = GuardState::default();
    state.set_dirty(1);
    assert!(state.decide(false, &report(0, true)));
    assert!(state.decide(false, &report(2, true)));
    assert!(state.decide(false, &report(2, false)));
    assert!(state.decide(true, &report(0, false)));
    assert!(state.should_hold());
}

#[test]
fn sessions_hold_a_user_quit() {
    let state = GuardState::default();
    assert!(state.decide(true, &report(1, true)));
    assert!(state.decide(true, &report(3, true)));
    assert!(
        !state.decide(true, &report(0, true)),
        "no session, nothing unsaved"
    );
    assert!(
        !state.should_hold(),
        "should_hold stays the dirty-only rule"
    );
}

#[test]
fn sessions_do_not_hold_another_exit() {
    let state = GuardState::default();
    assert!(!state.decide(false, &report(2, true)));
    assert!(!state.decide(false, &report(1, true)));
}

#[test]
fn sessions_with_the_switch_off_do_not_hold() {
    let state = GuardState::default();
    assert!(!state.decide(true, &report(2, false)));
}

#[test]
fn confirmed_does_not_hold() {
    let state = GuardState::default();
    state.set_dirty(2);
    state.confirm();
    assert!(!state.decide(true, &report(2, true)));
    assert!(!state.decide(false, &report(0, true)));

    let sessions_only = GuardState::default();
    sessions_only.confirm();
    assert!(!sessions_only.decide(true, &report(2, true)));
}

#[test]
fn reset_clears() {
    let state = GuardState::default();
    state.set_dirty(2);
    state.confirm();
    state.reset();
    assert!(
        !state.decide(false, &report(2, true)),
        "the count is back to 0"
    );
    assert!(
        state.decide(true, &report(1, true)),
        "the confirmation is gone, so sessions hold a user quit again"
    );
    state.set_dirty(1);
    assert!(state.decide(false, &report(0, true)));
}

#[test]
fn a_kept_quit_then_a_system_exit_is_not_held() {
    let state = GuardState::default();
    let sessions = report(2, true);

    state.user_quit();
    let first = state.take_user_quit();
    assert!(first);
    assert!(state.decide(first, &sessions), "the user's quit is held");

    let second = state.take_user_quit();
    assert!(!second, "the kept quit's flag was taken");
    assert!(
        !state.decide(second, &sessions),
        "a later logout or shutdown is never held by sessions"
    );
}
