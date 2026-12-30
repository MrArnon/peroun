//! `peroun-notify waiting|finished`: tells Peroun an agent in one of its terminals needs the
//! owner. It never fails the hook that runs it: whatever happens it prints nothing and exits 0.

use std::io::Write;
use std::path::Path;
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use peroun_notify::{
    Call, Kind, NOTIFY_CONNECT_MS, NOTIFY_READ_MS, channel_path, data_dir, encode, valid_tab,
};

fn main() {
    std::panic::set_hook(Box::new(|_| {}));
    let mut args = std::env::args_os().skip(1);
    let (Some(arg), None) = (args.next(), args.next()) else {
        return;
    };
    let Some(kind) = arg.to_str().and_then(Kind::parse) else {
        return;
    };
    // Peroun notifies for the sessions its sidecar starts itself.
    if std::env::var_os("PEROUN_SESSION").is_some_and(|v| !v.is_empty()) {
        return;
    }
    let tab = std::env::var("PEROUN_TERMINAL_TAB")
        .ok()
        .filter(|t| valid_tab(t));
    let Some(data) = data_dir() else {
        return;
    };
    if cfg!(unix) && !data.is_dir() {
        return;
    }
    let line = encode(&Call { kind, tab });
    let path = channel_path(&data);
    if !trusted(&data, &path) {
        return;
    }
    let started = Instant::now();
    let (step, steps) = mpsc::channel();
    let sent = thread::Builder::new().spawn(move || send(&path, line.as_bytes(), &step));
    let connect = Duration::from_millis(NOTIFY_CONNECT_MS);
    if sent.is_ok() && steps.recv_timeout(connect).is_ok() {
        // A pipe made without a buffer holds the write until the server reads, which it does
        // for NOTIFY_READ_MS at most; leaving earlier would cancel the line.
        let rest = Duration::from_millis(NOTIFY_READ_MS).saturating_sub(started.elapsed());
        let _ = steps.recv_timeout(rest);
    }
}

// The fallback under the temporary folder is shared ground: only the user's own private
// folder is used.
#[cfg(unix)]
fn trusted(data: &Path, path: &Path) -> bool {
    path.starts_with(data)
        || path
            .parent()
            .is_some_and(|f| peroun_notify::private_folder_ok(f, peroun_notify::owner_of(data)))
}

#[cfg(not(unix))]
fn trusted(_data: &Path, _path: &Path) -> bool {
    true
}

#[cfg(unix)]
fn send(path: &Path, line: &[u8], step: &mpsc::Sender<()>) {
    use std::os::unix::net::UnixStream;
    let Ok(mut stream) = UnixStream::connect(path) else {
        return;
    };
    let _ = step.send(());
    let _ = stream.set_write_timeout(Some(Duration::from_millis(NOTIFY_CONNECT_MS)));
    let _ = stream.write_all(line);
    let _ = step.send(());
}

// SECURITY_ANONYMOUS, to which std adds SECURITY_SQOS_PRESENT: a server squatting the pipe's
// name cannot act as the user who runs the hook.
#[cfg(windows)]
const ANONYMOUS_QOS: u32 = 0;

#[cfg(windows)]
fn send(path: &Path, line: &[u8], step: &mpsc::Sender<()>) {
    use std::os::windows::fs::OpenOptionsExt;
    let Ok(mut pipe) = std::fs::OpenOptions::new()
        .write(true)
        .security_qos_flags(ANONYMOUS_QOS)
        .open(path)
    else {
        return;
    };
    let _ = step.send(());
    let _ = pipe.write_all(line);
    let _ = step.send(());
}
