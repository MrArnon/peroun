use std::sync::Arc;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum NotifyKind {
    NeedsYou,
    Finished,
    Failed,
    Test,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub enum NotifyFailure {
    NoService,
    Refused,
    TimedOut,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(tag = "outcome", rename_all = "camelCase")]
pub enum NotifyOutcome {
    Sent,
    Blocked,
    Failed { reason: NotifyFailure },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Readiness {
    Ready,
    Blocked,
    NoService,
    Unknown,
}

pub trait Notifier: Send + Sync + 'static {
    fn readiness(&self) -> Readiness;
    /// Errors carry no text: the reason is always `Refused`.
    #[allow(clippy::result_unit_err)]
    fn show(&self, title: &str, body: &str) -> Result<(), ()>;
    /// `sound` asks for the system's default sound.
    #[allow(clippy::result_unit_err)]
    fn show_with(&self, title: &str, body: &str, sound: bool) -> Result<(), ()> {
        let _ = sound;
        self.show(title, body)
    }
}

pub const NOTIFY_TIMEOUT: Duration = Duration::from_secs(5);
pub const NOTIFY_TITLE_MAX_BYTES: usize = 120;
const FALLBACK_TITLE: &str = "Peroun";

// Only the state goes out: agent and user text may hold sensitive data.
pub fn notify_body(kind: NotifyKind) -> &'static str {
    match kind {
        NotifyKind::NeedsYou => "needs your input",
        NotifyKind::Finished => "finished",
        NotifyKind::Failed => "failed",
        NotifyKind::Test => "Notifications from Peroun are working.",
    }
}

pub fn notify_title(kind: NotifyKind, raw: &str) -> String {
    if kind == NotifyKind::Test {
        return FALLBACK_TITLE.to_owned();
    }
    let title = peroun_cli::text::clean_line(raw, NOTIFY_TITLE_MAX_BYTES);
    if title.is_empty() {
        FALLBACK_TITLE.to_owned()
    } else {
        title
    }
}

/// The system's default sound for `os` (a `std::env::consts::OS` value); `default` plays nothing
/// on macOS and Windows.
pub fn sound_name(os: &str) -> &'static str {
    match os {
        "macos" => "NSUserNotificationDefaultSoundName",
        "windows" => "Default",
        _ => "message-new-instant",
    }
}

fn attempt(notifier: &dyn Notifier, title: &str, body: &str, sound: bool) -> NotifyOutcome {
    match notifier.readiness() {
        Readiness::Blocked => NotifyOutcome::Blocked,
        Readiness::NoService => NotifyOutcome::Failed {
            reason: NotifyFailure::NoService,
        },
        Readiness::Ready | Readiness::Unknown => match notifier.show_with(title, body, sound) {
            Ok(()) => NotifyOutcome::Sent,
            Err(()) => NotifyOutcome::Failed {
                reason: NotifyFailure::Refused,
            },
        },
    }
}

/// Blocks the calling thread for at most `timeout`; never panics.
pub fn notify_with(
    notifier: Arc<dyn Notifier>,
    kind: NotifyKind,
    raw_title: &str,
    timeout: Duration,
) -> NotifyOutcome {
    notify_with_sound(notifier, kind, raw_title, timeout, false)
}

/// As [`notify_with`], with the window's choice of sound.
pub fn notify_with_sound(
    notifier: Arc<dyn Notifier>,
    kind: NotifyKind,
    raw_title: &str,
    timeout: Duration,
    sound: bool,
) -> NotifyOutcome {
    let title = notify_title(kind, raw_title);
    let body = notify_body(kind);
    let (tx, rx) = mpsc::channel();
    let spawned = std::thread::Builder::new()
        .name("notify".into())
        .spawn(move || {
            let _ = tx.send(attempt(notifier.as_ref(), &title, body, sound));
        });
    let refused = NotifyOutcome::Failed {
        reason: NotifyFailure::Refused,
    };
    if spawned.is_err() {
        return refused;
    }
    match rx.recv_timeout(timeout) {
        Ok(outcome) => outcome,
        Err(RecvTimeoutError::Timeout) => NotifyOutcome::Failed {
            reason: NotifyFailure::TimedOut,
        },
        // The notifier panicked.
        Err(RecvTimeoutError::Disconnected) => refused,
    }
}

struct SystemNotifier {
    app: tauri::AppHandle,
}

impl Notifier for SystemNotifier {
    fn readiness(&self) -> Readiness {
        sys::readiness(&self.app)
    }

    fn show(&self, title: &str, body: &str) -> Result<(), ()> {
        self.show_with(title, body, false)
    }

    // No `.sound` call is the silent form.
    fn show_with(&self, title: &str, body: &str, sound: bool) -> Result<(), ()> {
        use tauri_plugin_notification::NotificationExt;
        let builder = self.app.notification().builder().title(title).body(body);
        let builder = if sound {
            builder.sound(sound_name(std::env::consts::OS))
        } else {
            builder
        };
        builder.show().map_err(|_| ())
    }
}

#[tauri::command]
pub async fn notify_send(
    app: tauri::AppHandle,
    kind: NotifyKind,
    title: String,
    sound: bool,
) -> NotifyOutcome {
    let notifier: Arc<dyn Notifier> = Arc::new(SystemNotifier { app });
    tauri::async_runtime::spawn_blocking(move || {
        notify_with_sound(notifier, kind, &title, NOTIFY_TIMEOUT, sound)
    })
    .await
    .unwrap_or(NotifyOutcome::Failed {
        reason: NotifyFailure::Refused,
    })
}

#[cfg(windows)]
mod sys {
    use super::Readiness;
    use windows::UI::Notifications::{NotificationSetting, ToastNotificationManager};
    use windows::core::HSTRING;

    // The toast library's default id, used for a build that is not installed.
    const POWERSHELL_APP_ID: &str =
        "{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\\WindowsPowerShell\\v1.0\\powershell.exe";

    fn app_id(app: &tauri::AppHandle) -> Option<String> {
        let exe = tauri::utils::platform::current_exe().ok()?;
        let dir = exe.parent()?;
        let built = dir.ends_with(std::path::Path::new("target").join("debug"))
            || dir.ends_with(std::path::Path::new("target").join("release"));
        Some(if built {
            POWERSHELL_APP_ID.to_owned()
        } else {
            app.config().identifier.clone()
        })
    }

    pub(super) fn readiness(app: &tauri::AppHandle) -> Readiness {
        let Some(id) = app_id(app) else {
            return Readiness::Unknown;
        };
        let setting = ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(id))
            .and_then(|notifier| notifier.Setting());
        match setting {
            Ok(NotificationSetting::Enabled) => Readiness::Ready,
            Ok(
                NotificationSetting::DisabledForApplication
                | NotificationSetting::DisabledForUser
                | NotificationSetting::DisabledByGroupPolicy
                | NotificationSetting::DisabledByManifest,
            ) => Readiness::Blocked,
            _ => Readiness::Unknown,
        }
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
mod sys {
    use super::Readiness;

    pub(super) fn readiness(_app: &tauri::AppHandle) -> Readiness {
        match notify_rust::get_server_information() {
            Ok(_) => Readiness::Ready,
            Err(_) => Readiness::NoService,
        }
    }
}

// macOS offers no way to read whether the user allows the app's notifications.
#[cfg(not(any(windows, all(unix, not(target_os = "macos")))))]
mod sys {
    use super::Readiness;

    pub(super) fn readiness(_app: &tauri::AppHandle) -> Readiness {
        Readiness::Unknown
    }
}
