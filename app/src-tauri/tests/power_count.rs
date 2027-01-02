use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use peroun_lib::power::{PowerBackend, PowerState, PowerView};

#[derive(Clone, Debug, PartialEq)]
enum Call {
    Hold(bool),
    Release,
}

#[derive(Clone, Default)]
struct Fake {
    calls: Arc<Mutex<Vec<Call>>>,
}

impl PowerBackend for Fake {
    fn hold(&self, display: bool) -> Result<(), String> {
        self.calls.lock().unwrap().push(Call::Hold(display));
        Ok(())
    }
    fn release(&self) {
        self.calls.lock().unwrap().push(Call::Release);
    }
    fn note(&self) -> Option<String> {
        None
    }
}

struct Rig {
    power: PowerState,
    calls: Arc<Mutex<Vec<Call>>>,
    clock: Arc<Mutex<Instant>>,
}

impl Rig {
    fn new() -> Rig {
        let fake = Fake::default();
        let calls = fake.calls.clone();
        let clock = Arc::new(Mutex::new(Instant::now()));
        let now = clock.clone();
        let power = PowerState::new(
            Box::new(fake),
            Box::new(move || *now.lock().unwrap()),
            Box::new(|_: &PowerView| {}),
        );
        Rig {
            power,
            calls,
            clock,
        }
    }

    fn calls(&self) -> Vec<Call> {
        self.calls.lock().unwrap().clone()
    }

    // Moves the clock in 250 ms ticks, as the core's tick thread does.
    fn ticks(&self, total_ms: u64) {
        for _ in 0..total_ms / 250 {
            *self.clock.lock().unwrap() += Duration::from_millis(250);
            self.power.tick();
        }
    }
}

fn releases(calls: &[Call]) -> usize {
    calls.iter().filter(|c| **c == Call::Release).count()
}

#[test]
fn a_late_stale_count_is_corrected_by_the_next_tick() {
    let rig = Rig::new();
    let running = Arc::new(AtomicU32::new(1));
    let source = running.clone();
    rig.power
        .chat_source(Box::new(move || source.load(Ordering::SeqCst)));
    rig.power.chat_running(1);
    rig.ticks(1_000);
    assert_eq!(rig.calls(), [Call::Hold(false)]);
    assert!(rig.power.view().held);

    running.store(0, Ordering::SeqCst);
    rig.power.chat_running(0);
    rig.power.chat_running(1);
    rig.ticks(250);
    assert_eq!(releases(&rig.calls()), 0, "released inside the settle");
    assert!(rig.power.view().held);

    rig.ticks(3_000);
    assert_eq!(rig.calls(), [Call::Hold(false), Call::Release]);
    let view = rig.power.view();
    assert!(!view.held, "the stale count kept the hold");
    assert_eq!(view.working, 0);

    rig.ticks(5_000);
    assert_eq!(rig.calls(), [Call::Hold(false), Call::Release]);
}

#[test]
fn without_a_source_the_count_is_as_sent() {
    let rig = Rig::new();
    rig.power.chat_running(2);
    rig.ticks(1_000);
    assert_eq!(rig.calls(), [Call::Hold(false)]);
    assert_eq!(rig.power.view().working, 2);

    rig.power.chat_running(1);
    rig.ticks(5_000);
    assert_eq!(rig.calls(), [Call::Hold(false)]);
    let view = rig.power.view();
    assert!(view.held, "a sent count of 1 keeps the hold");
    assert_eq!(view.working, 1);

    rig.power.chat_running(0);
    rig.ticks(3_000);
    assert_eq!(rig.calls(), [Call::Hold(false), Call::Release]);
    let view = rig.power.view();
    assert!(!view.held);
    assert_eq!(view.working, 0);
}
