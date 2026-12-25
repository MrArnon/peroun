use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use peroun_lib::{
    NOTIFY_TITLE_MAX_BYTES, Notifier, NotifyFailure, NotifyKind, NotifyOutcome, Readiness,
    notify_body, notify_title, notify_with,
};
use serde_json::json;

const TEST_BODY: &str = "Notifications from Peroun are working.";
const WAIT: Duration = Duration::from_secs(5);

struct FakeNotifier {
    readiness: Readiness,
    show_result: Result<(), ()>,
    show_sleep: Duration,
    shown: Mutex<Vec<(String, String)>>,
}

impl FakeNotifier {
    fn new(readiness: Readiness, show_result: Result<(), ()>) -> Arc<Self> {
        Self::slow(readiness, show_result, Duration::ZERO)
    }

    fn slow(readiness: Readiness, show_result: Result<(), ()>, show_sleep: Duration) -> Arc<Self> {
        Arc::new(Self {
            readiness,
            show_result,
            show_sleep,
            shown: Mutex::new(Vec::new()),
        })
    }

    fn shown(&self) -> Vec<(String, String)> {
        self.shown.lock().unwrap().clone()
    }
}

impl Notifier for FakeNotifier {
    fn readiness(&self) -> Readiness {
        self.readiness
    }

    fn show(&self, title: &str, body: &str) -> Result<(), ()> {
        if !self.show_sleep.is_zero() {
            std::thread::sleep(self.show_sleep);
        }
        self.shown
            .lock()
            .unwrap()
            .push((title.to_owned(), body.to_owned()));
        self.show_result
    }
}

fn run(fake: &Arc<FakeNotifier>, kind: NotifyKind, title: &str) -> NotifyOutcome {
    let notifier: Arc<dyn Notifier> = fake.clone();
    notify_with(notifier, kind, title, WAIT)
}

fn shown_title(raw: &str) -> String {
    let fake = FakeNotifier::new(Readiness::Ready, Ok(()));
    assert_eq!(run(&fake, NotifyKind::Finished, raw), NotifyOutcome::Sent);
    let shown = fake.shown();
    assert_eq!(shown.len(), 1, "one show for {raw:?}");
    assert_eq!(shown[0].1, "finished");
    shown[0].0.clone()
}

#[test]
fn body_is_a_fixed_word_per_kind() {
    assert_eq!(notify_body(NotifyKind::NeedsYou), "needs your input");
    assert_eq!(notify_body(NotifyKind::Finished), "finished");
    assert_eq!(notify_body(NotifyKind::Failed), "failed");
    assert_eq!(notify_body(NotifyKind::Test), TEST_BODY);
}

#[test]
fn test_kind_has_a_fixed_title() {
    assert_eq!(notify_title(NotifyKind::Test, "anything"), "Peroun");
    assert_eq!(notify_title(NotifyKind::Test, ""), "Peroun");

    let fake = FakeNotifier::new(Readiness::Ready, Ok(()));
    assert_eq!(
        run(&fake, NotifyKind::Test, "anything"),
        NotifyOutcome::Sent
    );
    assert_eq!(
        fake.shown(),
        vec![("Peroun".to_owned(), TEST_BODY.to_owned())]
    );
}

#[test]
fn title_is_cleaned_and_bounded() {
    let raw = "  \u{1b}[31mbeta\u{1b}[0m\u{202e}  work\n\tnow  ";
    assert_eq!(notify_title(NotifyKind::NeedsYou, raw), "beta work now");
    let shown = shown_title(raw);
    assert_eq!(shown, "beta work now");
    assert!(!shown.contains('\u{1b}'));
    assert!(!shown.contains('\u{202e}'));
    assert!(!shown.contains('\n'));

    let long: String = "é".repeat(500);
    let shown = shown_title(&long);
    assert_eq!(shown, notify_title(NotifyKind::Finished, &long));
    let cut = shown.trim_end_matches('…');
    assert!(!cut.is_empty());
    assert!(
        cut.len() <= NOTIFY_TITLE_MAX_BYTES,
        "title cut to {} bytes",
        cut.len()
    );
    assert!(cut.chars().all(|c| c == 'é'));
    assert!(long.starts_with(cut));
    assert!(shown.len() <= NOTIFY_TITLE_MAX_BYTES + '…'.len_utf8());

    for empty in ["", "   ", "\u{1b}[0m\u{202e}\u{7}\n\t", "\u{200b}\u{feff}"] {
        assert_eq!(
            notify_title(NotifyKind::Failed, empty),
            "Peroun",
            "{empty:?}"
        );
        assert_eq!(shown_title(empty), "Peroun", "{empty:?}");
    }
}

#[test]
fn blocked_shows_nothing() {
    let fake = FakeNotifier::new(Readiness::Blocked, Ok(()));
    assert_eq!(
        run(&fake, NotifyKind::NeedsYou, "alpha"),
        NotifyOutcome::Blocked
    );
    assert!(fake.shown().is_empty());
}

#[test]
fn no_service_fails_without_showing() {
    let fake = FakeNotifier::new(Readiness::NoService, Ok(()));
    assert_eq!(
        run(&fake, NotifyKind::Finished, "alpha"),
        NotifyOutcome::Failed {
            reason: NotifyFailure::NoService
        }
    );
    assert!(fake.shown().is_empty());
}

#[test]
fn unknown_readiness_still_shows() {
    for readiness in [Readiness::Unknown, Readiness::Ready] {
        let fake = FakeNotifier::new(readiness, Ok(()));
        assert_eq!(
            run(&fake, NotifyKind::NeedsYou, " alpha\u{1b}[1m\nbeta "),
            NotifyOutcome::Sent,
            "{readiness:?}"
        );
        assert_eq!(
            fake.shown(),
            vec![("alpha beta".to_owned(), "needs your input".to_owned())],
            "{readiness:?}"
        );
    }
}

#[test]
fn show_error_is_refused() {
    let fake = FakeNotifier::new(Readiness::Ready, Err(()));
    assert_eq!(
        run(&fake, NotifyKind::Failed, "alpha"),
        NotifyOutcome::Failed {
            reason: NotifyFailure::Refused
        }
    );
    assert_eq!(fake.shown().len(), 1);
}

#[test]
fn slow_system_times_out() {
    let fake = FakeNotifier::slow(Readiness::Ready, Ok(()), Duration::from_millis(500));
    let notifier: Arc<dyn Notifier> = fake.clone();
    let started = Instant::now();
    let outcome = notify_with(
        notifier,
        NotifyKind::Finished,
        "alpha",
        Duration::from_millis(50),
    );
    let took = started.elapsed();
    assert_eq!(
        outcome,
        NotifyOutcome::Failed {
            reason: NotifyFailure::TimedOut
        }
    );
    assert!(took < Duration::from_millis(400), "took {took:?}");
}

#[test]
fn failure_reasons_are_fixed_codes() {
    let value = |o: NotifyOutcome| serde_json::to_value(o).expect("serialise outcome");
    assert_eq!(value(NotifyOutcome::Sent), json!({ "outcome": "sent" }));
    assert_eq!(
        value(NotifyOutcome::Blocked),
        json!({ "outcome": "blocked" })
    );
    for (reason, code) in [
        (NotifyFailure::NoService, "noService"),
        (NotifyFailure::Refused, "refused"),
        (NotifyFailure::TimedOut, "timedOut"),
    ] {
        assert_eq!(
            value(NotifyOutcome::Failed { reason }),
            json!({ "outcome": "failed", "reason": code })
        );
        assert_eq!(serde_json::to_value(reason).unwrap(), json!(code));
    }
}

#[test]
fn kind_rejects_unknown_values() {
    for (text, kind) in [
        ("needsYou", NotifyKind::NeedsYou),
        ("finished", NotifyKind::Finished),
        ("failed", NotifyKind::Failed),
        ("test", NotifyKind::Test),
    ] {
        let parsed: NotifyKind =
            serde_json::from_value(json!(text)).unwrap_or_else(|e| panic!("{text}: {e}"));
        assert_eq!(parsed, kind);
    }
    for bad in ["needs_you", "other", "NeedsYou", ""] {
        assert!(
            serde_json::from_value::<NotifyKind>(json!(bad)).is_err(),
            "{bad:?} should not deserialise"
        );
    }
}
