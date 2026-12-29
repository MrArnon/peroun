//! The local channel through which agents in terminals ask for the owner's attention.

#![cfg_attr(not(any(unix, windows)), allow(dead_code))]

use std::io::Read;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use peroun_notify::{Call, NOTIFY_MSG_MAX, NOTIFY_RATE_MAX, NOTIFY_READ_MS, decode};

pub type KnownTab = Arc<dyn Fn(&str) -> bool + Send + Sync>;
pub type EmitCall = Arc<dyn Fn(Call) + Send + Sync>;

/// Ends the channel when dropped.
pub struct Stop {
    #[cfg(unix)]
    _unix: unix::Listening,
    #[cfg(windows)]
    _windows: windows::Listening,
}

/// Listens for the helper's calls. `known_tab` says whether a tab id is one of Peroun's
/// terminals; `others` is "Also from other terminals"; `emit` tells the page.
pub fn start(
    data_dir: &Path,
    known_tab: KnownTab,
    others: Arc<AtomicBool>,
    emit: EmitCall,
) -> std::io::Result<Stop> {
    let take = Taker {
        known_tab,
        others,
        emit,
    };
    #[cfg(unix)]
    {
        Ok(Stop {
            _unix: unix::listen(data_dir, take)?,
        })
    }
    #[cfg(windows)]
    {
        Ok(Stop {
            _windows: windows::listen(data_dir, take)?,
        })
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = (data_dir, take);
        Err(std::io::Error::new(
            std::io::ErrorKind::Unsupported,
            "no notify channel on this system yet",
        ))
    }
}

/// What a valid line becomes.
struct Taker {
    known_tab: KnownTab,
    others: Arc<AtomicBool>,
    emit: EmitCall,
}

impl Taker {
    fn take(&self, line: &[u8]) {
        let Some(call) = decode(line) else {
            return;
        };
        let allowed = match call.tab.as_deref() {
            Some(tab) => (self.known_tab)(tab),
            None => self.others.load(Ordering::SeqCst),
        };
        if allowed {
            (self.emit)(call);
        }
    }
}

/// At most `NOTIFY_RATE_MAX` calls in each second, counted from the first call of the second.
struct Rate {
    since: Instant,
    count: u32,
}

impl Rate {
    fn new() -> Rate {
        Rate {
            since: Instant::now(),
            count: 0,
        }
    }

    fn allow(&mut self) -> bool {
        let now = Instant::now();
        if now.duration_since(self.since) >= Duration::from_secs(1) {
            self.since = now;
            self.count = 0;
        }
        self.count += 1;
        self.count <= NOTIFY_RATE_MAX
    }
}

/// One line of at most `NOTIFY_MSG_MAX` bytes, its newline included, within `NOTIFY_READ_MS`.
/// `set_timeout` bounds the next read, or answers false when it cannot.
fn read_line<S: Read>(
    stream: &mut S,
    set_timeout: impl Fn(&S, Duration) -> bool,
) -> Option<Vec<u8>> {
    let deadline = Instant::now() + Duration::from_millis(NOTIFY_READ_MS);
    let mut buf = vec![0_u8; NOTIFY_MSG_MAX];
    let mut len = 0;
    while len < buf.len() {
        let left = deadline.checked_duration_since(Instant::now())?;
        if left.is_zero() {
            return None;
        }
        if !set_timeout(stream, left) {
            return None;
        }
        let n = stream.read(&mut buf[len..]).ok()?;
        if n == 0 {
            return None;
        }
        let start = len;
        len += n;
        if let Some(at) = buf[start..len].iter().position(|b| *b == b'\n') {
            buf.truncate(start + at + 1);
            return Some(buf);
        }
    }
    None
}

#[cfg(unix)]
mod unix {
    use std::fs;
    use std::io;
    use std::os::unix::fs::{DirBuilderExt, FileTypeExt, MetadataExt, PermissionsExt};
    use std::os::unix::net::{UnixListener, UnixStream};
    use std::path::{Path, PathBuf};
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::thread;
    use std::time::Duration;

    use peroun_notify::{channel_path, owner_of};

    use super::{Rate, Taker, read_line};

    pub(super) struct Listening {
        path: PathBuf,
        ino: u64,
        stop: Arc<AtomicBool>,
    }

    impl Drop for Listening {
        fn drop(&mut self) {
            self.stop.store(true, Ordering::SeqCst);
            let _ = UnixStream::connect(&self.path);
            if fs::symlink_metadata(&self.path).is_ok_and(|m| m.ino() == self.ino) {
                let _ = fs::remove_file(&self.path);
            }
        }
    }

    fn refused(why: &str) -> io::Error {
        io::Error::new(io::ErrorKind::PermissionDenied, why.to_string())
    }

    // The socket's folder: made at 0700, or one that exists only when it is the user's own
    // folder and no link.
    fn private_folder(folder: &Path, uid: u32) -> io::Result<()> {
        match fs::DirBuilder::new().mode(0o700).create(folder) {
            Ok(()) => {}
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e),
        }
        let meta = fs::symlink_metadata(folder)?;
        if !meta.file_type().is_dir() || meta.uid() != uid {
            return Err(refused("the channel's folder is not the user's own"));
        }
        if meta.mode() & 0o777 != 0o700 {
            fs::set_permissions(folder, fs::Permissions::from_mode(0o700))?;
        }
        Ok(())
    }

    // An older socket of the same name goes only when no one listens on it.
    fn clear_stale(path: &Path) -> io::Result<()> {
        let Ok(meta) = fs::symlink_metadata(path) else {
            return Ok(());
        };
        if !meta.file_type().is_socket() {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "something else has the channel's name",
            ));
        }
        if UnixStream::connect(path).is_ok() {
            return Err(io::Error::new(
                io::ErrorKind::AddrInUse,
                "another channel listens there",
            ));
        }
        fs::remove_file(path)
    }

    pub(super) fn listen(data_dir: &Path, take: Taker) -> io::Result<Listening> {
        fs::create_dir_all(data_dir)?;
        let uid = owner_of(data_dir);
        let path = channel_path(data_dir);
        let folder = path.parent().ok_or_else(|| refused("no folder"))?;
        private_folder(folder, uid)?;
        clear_stale(&path)?;
        let listener = UnixListener::bind(&path)?;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600))?;
        let ino = fs::symlink_metadata(&path)?.ino();
        let stop = Arc::new(AtomicBool::new(false));
        let ended = Arc::clone(&stop);
        let take = Arc::new(take);
        thread::Builder::new()
            .name("notify-channel".into())
            .spawn(move || serve(&listener, &ended, &take))?;
        Ok(Listening { path, ino, stop })
    }

    fn serve(listener: &UnixListener, stop: &AtomicBool, take: &Arc<Taker>) {
        let mut rate = Rate::new();
        for stream in listener.incoming() {
            if stop.load(Ordering::SeqCst) {
                return;
            }
            let Ok(mut stream) = stream else {
                thread::sleep(Duration::from_millis(50));
                continue;
            };
            if !rate.allow() {
                continue;
            }
            let take = Arc::clone(take);
            let _ = thread::Builder::new()
                .name("notify-call".into())
                .spawn(move || {
                    // macOS refuses a timeout once the client has closed its end; a read that
                    // cannot wait then returns at once.
                    let set = |s: &UnixStream, d| {
                        s.set_read_timeout(Some(d)).is_ok() || s.set_nonblocking(true).is_ok()
                    };
                    if let Some(line) = read_line(&mut stream, set) {
                        take.take(&line);
                    }
                });
        }
    }
}

#[cfg(windows)]
mod windows {
    use std::fs;
    use std::io;
    use std::path::{Path, PathBuf};
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::thread;
    use std::time::Duration;

    use peroun_notify::channel_path;
    use peroun_winproc::pipe::{PipeListener, PipeStream};

    use super::{Rate, Taker, read_line};

    pub(super) struct Listening {
        name: PathBuf,
        stop: Arc<AtomicBool>,
    }

    impl Drop for Listening {
        fn drop(&mut self) {
            self.stop.store(true, Ordering::SeqCst);
            // A client of its own wakes the waiting accept, which then sees the stop.
            let _ = fs::OpenOptions::new().write(true).open(&self.name);
        }
    }

    pub(super) fn listen(data_dir: &Path, take: Taker) -> io::Result<Listening> {
        let name = channel_path(data_dir);
        let mut listener = PipeListener::bind(name.as_os_str())?;
        let stop = Arc::new(AtomicBool::new(false));
        let ended = Arc::clone(&stop);
        let take = Arc::new(take);
        thread::Builder::new()
            .name("notify-channel".into())
            .spawn(move || serve(&mut listener, &ended, &take))?;
        Ok(Listening { name, stop })
    }

    fn serve(listener: &mut PipeListener, stop: &AtomicBool, take: &Arc<Taker>) {
        let mut rate = Rate::new();
        loop {
            let stream = listener.accept();
            if stop.load(Ordering::SeqCst) {
                return;
            }
            let Ok(mut stream) = stream else {
                thread::sleep(Duration::from_millis(50));
                continue;
            };
            if !rate.allow() {
                continue;
            }
            let take = Arc::clone(take);
            let _ = thread::Builder::new()
                .name("notify-call".into())
                .spawn(move || {
                    let set = |s: &PipeStream, d| {
                        s.set_read_timeout(Some(d));
                        true
                    };
                    if let Some(line) = read_line(&mut stream, set) {
                        take.take(&line);
                    }
                });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Never;

    impl Read for Never {
        fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
            panic!("a read without a bound")
        }
    }

    #[test]
    fn no_read_starts_without_a_bound() {
        assert_eq!(read_line(&mut Never, |_, _| false), None);
    }

    #[test]
    fn a_line_ends_at_its_newline() {
        let mut bytes: &[u8] = b"{\"kind\":\"waiting\",\"tab\":null}\nrest";
        let line = read_line(&mut bytes, |_, _| true).unwrap();
        assert_eq!(line, b"{\"kind\":\"waiting\",\"tab\":null}\n");
    }
}
