use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use peroun_lib::activity::ActivityReport;
use peroun_lib::power::{PowerBackend, PowerState, PowerView};
use serde_json::{Value, json};

#[derive(Clone, Debug, PartialEq)]
enum Call {
    Hold(bool),
    Release,
}

#[derive(Clone, Default)]
struct Fake {
    calls: Arc<Mutex<Vec<Call>>>,
    refusal: Option<String>,
    note: Option<String>,
}

impl PowerBackend for Fake {
    fn hold(&self, display: bool) -> Result<(), String> {
        self.calls.lock().unwrap().push(Call::Hold(display));
        match &self.refusal {
            Some(text) => Err(text.clone()),
            None => Ok(()),
        }
    }
    fn release(&self) {
        self.calls.lock().unwrap().push(Call::Release);
    }
    fn note(&self) -> Option<String> {
        self.note.clone()
    }
}

type Seen = (bool, u32, Option<String>);

struct Rig {
    power: PowerState,
    calls: Arc<Mutex<Vec<Call>>>,
    clock: Arc<Mutex<Instant>>,
    emitted: Arc<Mutex<Vec<Seen>>>,
}

impl Rig {
    fn new() -> Rig {
        Rig::with(Fake::default())
    }

    fn with(fake: Fake) -> Rig {
        let calls = fake.calls.clone();
        let clock = Arc::new(Mutex::new(Instant::now()));
        let emitted = Arc::new(Mutex::new(Vec::new()));
        let now = clock.clone();
        let seen = emitted.clone();
        let power = PowerState::new(
            Box::new(fake),
            Box::new(move || *now.lock().unwrap()),
            Box::new(move |v: &PowerView| {
                seen.lock()
                    .unwrap()
                    .push((v.held, v.working, v.note.clone()));
            }),
        );
        Rig {
            power,
            calls,
            clock,
            emitted,
        }
    }

    fn calls(&self) -> Vec<Call> {
        self.calls.lock().unwrap().clone()
    }

    fn emitted(&self) -> Vec<Seen> {
        self.emitted.lock().unwrap().clone()
    }

    // Moves the clock in 250 ms ticks, as the core's tick thread does.
    fn ticks(&self, total_ms: u64) {
        for _ in 0..total_ms / 250 {
            *self.clock.lock().unwrap() += Duration::from_millis(250);
            self.power.tick();
        }
    }

    fn report(&self, report: Value) {
        let report: ActivityReport = serde_json::from_value(report).expect("a report");
        self.power.activity(&report);
    }
}

fn session(key: &str, kind: &str, state: &str) -> Value {
    let mut s = json!({ "key": key, "name": format!("Fake {key}"), "kind": kind, "state": state });
    if state == "continue" {
        s["at"] = json!(1_767_225_600_000_u64);
    }
    s
}

fn report_of(sessions: Vec<Value>, keep_awake: bool, display_sleep: bool) -> Value {
    json!({
        "sessions": sessions,
        "keepAwake": keep_awake,
        "displaySleep": display_sleep,
        "quitGuard": true,
    })
}

fn holds(calls: &[Call]) -> usize {
    calls.iter().filter(|c| matches!(c, Call::Hold(_))).count()
}

fn releases(calls: &[Call]) -> usize {
    calls.iter().filter(|c| **c == Call::Release).count()
}

#[test]
fn work_holds_once() {
    let rig = Rig::new();
    rig.power.chat_running(1);
    rig.report(report_of(
        vec![session("t-1", "terminal", "working")],
        true,
        true,
    ));
    rig.ticks(1_000);
    assert_eq!(rig.calls(), [Call::Hold(false)]);
    let view = rig.power.view();
    assert!(view.held);
    assert_eq!(view.working, 2);
}

#[test]
fn the_last_end_releases_after_the_settle() {
    let rig = Rig::new();
    rig.power.chat_running(1);
    rig.ticks(500);
    rig.power.chat_running(0);
    rig.ticks(1_750);
    assert_eq!(releases(&rig.calls()), 0, "released inside the settle");
    assert!(rig.power.view().held);
    rig.ticks(500);
    assert_eq!(rig.calls(), [Call::Hold(false), Call::Release]);
    assert!(!rig.power.view().held);
}

#[test]
fn a_new_turn_inside_the_settle_keeps_the_hold() {
    let rig = Rig::new();
    rig.power.chat_running(1);
    rig.power.chat_running(0);
    rig.ticks(1_000);
    rig.power.chat_running(1);
    rig.ticks(5_000);
    assert_eq!(rig.calls(), [Call::Hold(false)]);
    assert!(rig.power.view().held);
}

#[test]
fn switch_off_releases_and_blocks() {
    let rig = Rig::new();
    rig.power.chat_running(1);
    rig.report(report_of(Vec::new(), false, true));
    assert_eq!(rig.calls(), [Call::Hold(false), Call::Release]);
    assert!(!rig.power.view().held);

    rig.power.chat_running(2);
    rig.report(report_of(
        vec![session("t-1", "terminal", "working")],
        false,
        true,
    ));
    rig.ticks(3_000);
    assert_eq!(holds(&rig.calls()), 1, "held with the switch off");
    assert!(!rig.power.view().held);
}

#[test]
fn display_flag_reholds() {
    let rig = Rig::new();
    rig.report(report_of(Vec::new(), true, true));
    rig.power.chat_running(1);
    assert_eq!(rig.calls(), [Call::Hold(false)]);
    rig.report(report_of(Vec::new(), true, false));
    assert_eq!(
        rig.calls(),
        [Call::Hold(false), Call::Release, Call::Hold(true)]
    );
    assert!(rig.power.view().held);
}

#[test]
fn continues_count_as_work() {
    let rig = Rig::new();
    rig.report(report_of(
        vec![session("s-1", "chat", "continue")],
        true,
        true,
    ));
    assert_eq!(rig.calls(), [Call::Hold(false)]);
    let view = rig.power.view();
    assert!(view.held);
    assert_eq!(view.working, 1);
}

#[test]
fn waiting_does_not_count() {
    let rig = Rig::new();
    rig.report(report_of(
        vec![
            session("t-1", "terminal", "waiting"),
            session("s-1", "chat", "waiting"),
        ],
        true,
        true,
    ));
    rig.ticks(1_000);
    assert!(rig.calls().is_empty(), "{:?}", rig.calls());
    let view = rig.power.view();
    assert!(!view.held);
    assert_eq!(view.working, 0);
}

#[test]
fn a_chat_entry_is_not_counted_twice() {
    let rig = Rig::new();
    rig.power.chat_running(1);
    rig.report(report_of(
        vec![session("s-1", "chat", "working")],
        true,
        true,
    ));
    assert_eq!(rig.power.view().working, 1);
    assert_eq!(rig.calls(), [Call::Hold(false)]);

    let rig = Rig::new();
    rig.report(report_of(
        vec![session("s-1", "chat", "working")],
        true,
        true,
    ));
    assert_eq!(rig.power.view().working, 0);
    assert!(rig.calls().is_empty());
}

#[test]
fn the_backend_note_shows_at_rest() {
    let rig = Rig::with(Fake {
        note: Some("fake note".to_string()),
        ..Fake::default()
    });
    let view = rig.power.view();
    assert!(!view.held);
    assert_eq!(view.note.as_deref(), Some("fake note"));
}

#[test]
fn a_hold_error_is_noted() {
    let rig = Rig::with(Fake {
        refusal: Some("fake refusal".to_string()),
        ..Fake::default()
    });
    rig.power.chat_running(1);
    rig.ticks(500);
    assert!(holds(&rig.calls()) >= 1);
    assert_eq!(releases(&rig.calls()), 0, "released a hold it never had");
    let view = rig.power.view();
    assert!(!view.held);
    assert_eq!(view.note.as_deref(), Some("fake refusal"));
}

#[test]
fn release_all_at_exit() {
    let rig = Rig::new();
    rig.power.chat_running(1);
    rig.power.release_all();
    assert_eq!(rig.calls(), [Call::Hold(false), Call::Release]);
    rig.ticks(5_000);
    rig.power.chat_running(0);
    rig.ticks(5_000);
    assert_eq!(rig.calls(), [Call::Hold(false), Call::Release]);
    assert!(!rig.power.view().held);
}

#[test]
fn the_view_is_emitted_on_change() {
    let rig = Rig::new();
    rig.ticks(1_000);
    assert!(rig.emitted().is_empty(), "emitted with nothing changed");

    rig.power.chat_running(1);
    rig.power.chat_running(0);
    let before_settle = rig.emitted().len();
    rig.ticks(1_750);
    assert_eq!(
        rig.emitted().len(),
        before_settle,
        "a tick emitted an unchanged view"
    );
    rig.ticks(500);
    rig.ticks(2_000);

    let seen = rig.emitted();
    assert!(seen.first().is_some_and(|v| v.0), "{seen:?}");
    assert_eq!(seen.last(), Some(&(false, 0, None)), "{seen:?}");
    let flips = seen.windows(2).filter(|w| w[0].0 != w[1].0).count();
    assert_eq!(
        flips, 1,
        "held went true then false, nothing between: {seen:?}"
    );
    assert!(
        seen.windows(2).all(|w| w[0] != w[1]),
        "an unchanged view was emitted: {seen:?}"
    );
}
