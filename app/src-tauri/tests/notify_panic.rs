use std::sync::Arc;
use std::time::{Duration, Instant};

use peroun_lib::{Notifier, NotifyFailure, NotifyKind, NotifyOutcome, Readiness, notify_with};

struct Panicking;

impl Notifier for Panicking {
    fn readiness(&self) -> Readiness {
        Readiness::Ready
    }

    fn show(&self, _title: &str, _body: &str) -> Result<(), ()> {
        panic!("the system notifier broke");
    }
}

#[test]
fn a_notifier_that_panics_is_reported_as_refused_without_waiting() {
    let started = Instant::now();
    let outcome = notify_with(
        Arc::new(Panicking),
        NotifyKind::Finished,
        "demo",
        Duration::from_secs(30),
    );
    assert_eq!(
        outcome,
        NotifyOutcome::Failed {
            reason: NotifyFailure::Refused
        }
    );
    assert!(started.elapsed() < Duration::from_secs(10));
}
