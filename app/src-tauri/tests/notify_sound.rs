use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use peroun_lib::{
    Notifier, NotifyFailure, NotifyKind, NotifyOutcome, Readiness, notify_body, notify_with_sound,
    sound_name,
};

const WAIT: Duration = Duration::from_secs(5);
const KINDS: [NotifyKind; 4] = [
    NotifyKind::NeedsYou,
    NotifyKind::Finished,
    NotifyKind::Failed,
    NotifyKind::Test,
];

#[derive(Clone, Debug, PartialEq)]
struct Shown {
    title: String,
    body: String,
    // `None` when only `show` was called.
    sound: Option<bool>,
}

struct Recorder {
    readiness: Readiness,
    sleep: Duration,
    shown: Mutex<Vec<Shown>>,
}

impl Recorder {
    fn new() -> Arc<Self> {
        Self::slow(Duration::ZERO)
    }

    fn slow(sleep: Duration) -> Arc<Self> {
        Arc::new(Self {
            readiness: Readiness::Ready,
            sleep,
            shown: Mutex::new(Vec::new()),
        })
    }

    fn shown(&self) -> Vec<Shown> {
        self.shown.lock().unwrap().clone()
    }

    fn record(&self, title: &str, body: &str, sound: Option<bool>) -> Result<(), ()> {
        if !self.sleep.is_zero() {
            std::thread::sleep(self.sleep);
        }
        self.shown.lock().unwrap().push(Shown {
            title: title.to_owned(),
            body: body.to_owned(),
            sound,
        });
        Ok(())
    }
}

impl Notifier for Recorder {
    fn readiness(&self) -> Readiness {
        self.readiness
    }

    fn show(&self, title: &str, body: &str) -> Result<(), ()> {
        self.record(title, body, None)
    }

    fn show_with(&self, title: &str, body: &str, sound: bool) -> Result<(), ()> {
        self.record(title, body, Some(sound))
    }
}

fn send(fake: &Arc<Recorder>, kind: NotifyKind, title: &str, sound: bool) -> NotifyOutcome {
    let notifier: Arc<dyn Notifier> = fake.clone();
    notify_with_sound(notifier, kind, title, WAIT, sound)
}

#[test]
fn sound_true_plays() {
    for kind in KINDS {
        let fake = Recorder::new();
        assert_eq!(
            send(&fake, kind, "fake alpha", true),
            NotifyOutcome::Sent,
            "{kind:?}"
        );
        let shown = fake.shown();
        assert_eq!(shown.len(), 1, "one show for {kind:?}");
        assert_eq!(shown[0].sound, Some(true), "{kind:?} asks for the sound");
        assert_eq!(shown[0].body, notify_body(kind));
    }
}

#[test]
fn sound_false_is_silent() {
    for kind in KINDS {
        let fake = Recorder::new();
        assert_eq!(
            send(&fake, kind, "fake alpha", false),
            NotifyOutcome::Sent,
            "{kind:?}"
        );
        let shown = fake.shown();
        assert_eq!(shown.len(), 1, "one show for {kind:?}");
        assert_ne!(shown[0].sound, Some(true), "{kind:?} stays silent");
        assert_eq!(shown[0].body, notify_body(kind));
    }
}

#[test]
fn the_sound_name_per_system() {
    assert_eq!(sound_name("macos"), "NSUserNotificationDefaultSoundName");
    assert_eq!(sound_name("windows"), "Default");
    assert_eq!(sound_name("linux"), "message-new-instant");
    for os in ["macos", "windows", "linux"] {
        let name = sound_name(os);
        assert_ne!(name, "default", "{os}: `default` plays nothing");
        assert!(!name.is_empty(), "{os}");
    }
    let here = sound_name(std::env::consts::OS);
    assert_ne!(here, "default");
}

#[test]
fn the_body_still_carries_no_text() {
    let title = "fake private words in the title";
    for kind in KINDS {
        for sound in [true, false] {
            let fake = Recorder::new();
            assert_eq!(send(&fake, kind, title, sound), NotifyOutcome::Sent);
            let shown = fake.shown();
            assert_eq!(shown.len(), 1);
            assert_eq!(shown[0].body, notify_body(kind), "{kind:?} {sound}");
            assert!(!shown[0].body.contains("private"), "{kind:?} {sound}");
        }
    }
}

#[test]
fn a_timeout_still_answers() {
    for sound in [true, false] {
        let fake = Recorder::slow(Duration::from_millis(500));
        let notifier: Arc<dyn Notifier> = fake.clone();
        let started = Instant::now();
        let outcome = notify_with_sound(
            notifier,
            NotifyKind::Finished,
            "fake alpha",
            Duration::from_millis(50),
            sound,
        );
        let took = started.elapsed();
        assert_eq!(
            outcome,
            NotifyOutcome::Failed {
                reason: NotifyFailure::TimedOut
            },
            "sound {sound}"
        );
        assert!(took < Duration::from_millis(400), "took {took:?}");
    }
}
