use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use peroun_notify::{Kind, channel_path, decode};
use serde_json::{Value, json};

const IDENTIFIER: &str = "dev.peroun.desktop";
const MARGIN: Duration = Duration::from_secs(2);
const HOOK_INPUT: &str =
    "{\"session_id\":\"fake-session\",\"last_assistant_message\":\"fake-reply-text\"}\n";

// One fake channel at a time, so the timed helper runs do not share the machine's load.
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

fn lock() -> std::sync::MutexGuard<'static, ()> {
    ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner())
}

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Scratch {
        static N: AtomicU32 = AtomicU32::new(0);
        let base = if cfg!(unix) {
            PathBuf::from("/tmp")
        } else {
            std::env::temp_dir()
        };
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .subsec_nanos();
        let n = N.fetch_add(1, Ordering::SeqCst);
        let dir = base.join(format!("ntf-{}-{n}-{nanos}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        Scratch(dir)
    }

    fn home(&self) -> PathBuf {
        self.0.join("h")
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

// The app data folder Peroun's core uses for this home, as the helper must find it.
fn data_dir(home: &Path) -> PathBuf {
    if cfg!(target_os = "macos") {
        home.join("Library")
            .join("Application Support")
            .join(IDENTIFIER)
    } else if cfg!(windows) {
        home.join("appdata").join(IDENTIFIER)
    } else {
        home.join(".local").join("share").join(IDENTIFIER)
    }
}

struct Ran {
    output: Output,
    took: Duration,
}

fn helper(home: &Path, args: &[&str], vars: &[(&str, &str)]) -> Ran {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_peroun-notify"));
    cmd.args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if cfg!(unix) {
        cmd.env_clear().env("HOME", home);
        // A coverage run's profile goes where the run collects it, not into the working folder.
        if let Some(profile) = std::env::var_os("LLVM_PROFILE_FILE") {
            cmd.env("LLVM_PROFILE_FILE", profile);
        }
    } else {
        cmd.env_remove("PEROUN_TERMINAL_TAB")
            .env_remove("PEROUN_SESSION")
            .env("APPDATA", home.join("appdata"));
    }
    cmd.env("FAKE_AGENT_TOKEN", "fake-token-value");
    for (k, v) in vars {
        cmd.env(k, v);
    }
    let started = Instant::now();
    let mut child = cmd.spawn().unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let _ = stdin.write_all(HOOK_INPUT.as_bytes());
    let _ = stdin.flush();
    let took = wait_for(&mut child, Duration::from_secs(10), started);
    let output = child.wait_with_output().unwrap();
    drop(stdin);
    Ran { output, took }
}

// Waits with standard input still open: a helper that read it would never end.
fn wait_for(child: &mut Child, limit: Duration, started: Instant) -> Duration {
    loop {
        if child.try_wait().unwrap().is_some() {
            return started.elapsed();
        }
        if started.elapsed() > limit {
            let _ = child.kill();
            panic!("the helper still runs after {limit:?}");
        }
        thread::sleep(Duration::from_millis(5));
    }
}

fn quiet_success(ran: &Ran, what: &str) {
    assert_eq!(ran.output.status.code(), Some(0), "{what}");
    assert!(ran.output.stdout.is_empty(), "{what}: {:?}", ran.output);
    assert!(ran.output.stderr.is_empty(), "{what}: {:?}", ran.output);
}

fn line_of(bytes: &[u8]) -> Value {
    let text = std::str::from_utf8(bytes).unwrap();
    assert!(text.ends_with('\n'), "{text:?}");
    assert_eq!(text.matches('\n').count(), 1, "one line: {text:?}");
    assert!(!text.contains("fake-reply-text"), "{text:?}");
    assert!(!text.contains("fake-token-value"), "{text:?}");
    let v: Value = serde_json::from_str(text.trim_end()).unwrap();
    let keys: Vec<&String> = v.as_object().unwrap().keys().collect();
    assert_eq!(keys.len(), 2, "kind and tab only: {v}");
    v
}

#[cfg(unix)]
mod chan {
    use std::io::Read;
    use std::os::unix::net::{UnixListener, UnixStream};
    use std::sync::atomic::{AtomicBool, AtomicUsize};
    use std::sync::{Arc, Mutex};

    use super::*;

    pub struct Channel {
        stop: Arc<AtomicBool>,
        accepted: Arc<AtomicUsize>,
        lines: Arc<Mutex<Vec<Vec<u8>>>>,
    }

    impl Channel {
        pub fn open(data: &Path, hold: bool) -> Channel {
            let path = channel_path(data);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            let _ = fs::remove_file(&path);
            let listener = UnixListener::bind(&path).unwrap();
            listener.set_nonblocking(true).unwrap();
            let stop = Arc::new(AtomicBool::new(false));
            let accepted = Arc::new(AtomicUsize::new(0));
            let lines = Arc::new(Mutex::new(Vec::new()));
            let (s, a, l) = (stop.clone(), accepted.clone(), lines.clone());
            thread::spawn(move || {
                while !s.load(Ordering::SeqCst) {
                    match listener.accept() {
                        Ok((stream, _)) => {
                            a.fetch_add(1, Ordering::SeqCst);
                            let l = l.clone();
                            thread::spawn(move || serve(stream, hold, &l));
                        }
                        Err(_) => thread::sleep(Duration::from_millis(5)),
                    }
                }
            });
            Channel {
                stop,
                accepted,
                lines,
            }
        }

        pub fn first(&self, wait: Duration) -> Option<Vec<u8>> {
            let until = Instant::now() + wait;
            while Instant::now() < until {
                if let Some(line) = self.lines.lock().unwrap().first() {
                    return Some(line.clone());
                }
                thread::sleep(Duration::from_millis(10));
            }
            None
        }

        pub fn connections(&self, wait: Duration) -> usize {
            thread::sleep(wait);
            self.accepted.load(Ordering::SeqCst)
        }
    }

    fn serve(mut stream: UnixStream, hold: bool, lines: &Mutex<Vec<Vec<u8>>>) {
        let _ = stream.set_nonblocking(false);
        if hold {
            thread::sleep(Duration::from_secs(5));
            return;
        }
        let _ = stream.set_read_timeout(Some(Duration::from_secs(3)));
        let mut bytes = Vec::new();
        let _ = stream.read_to_end(&mut bytes);
        lines.lock().unwrap().push(bytes);
    }

    impl Drop for Channel {
        fn drop(&mut self) {
            self.stop.store(true, Ordering::SeqCst);
        }
    }
}

#[cfg(windows)]
mod chan {
    use std::io::{BufRead, BufReader};

    use super::*;

    const SERVER: &str = r#"
param([string]$name, [string]$out, [string]$mode, [int]$waitMs)
$s = New-Object System.IO.Pipes.NamedPipeServerStream($name, [System.IO.Pipes.PipeDirection]::InOut, 1, [System.IO.Pipes.PipeTransmissionMode]::Byte, [System.IO.Pipes.PipeOptions]::Asynchronous)
[Console]::Out.WriteLine('ready')
[Console]::Out.Flush()
$t = $s.WaitForConnectionAsync()
if (-not $t.Wait($waitMs)) { exit 0 }
[System.IO.File]::WriteAllText($out + '.connected', 'yes')
if ($mode -eq 'hold') { Start-Sleep -Seconds 6; exit 0 }
$ms = New-Object System.IO.MemoryStream
$s.CopyTo($ms)
[System.IO.File]::WriteAllBytes($out, $ms.ToArray())
"#;

    pub struct Channel {
        child: Child,
        out: PathBuf,
    }

    impl Channel {
        pub fn open(data: &Path, hold: bool) -> Channel {
            let path = channel_path(data);
            let text = path.to_string_lossy().to_string();
            let name = text
                .strip_prefix(r"\\.\pipe\")
                .unwrap_or_else(|| panic!("not a pipe name: {text}"))
                .to_string();
            let dir = std::env::temp_dir().join(format!(
                "ntf-pipe-{}-{}",
                std::process::id(),
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap()
                    .subsec_nanos()
            ));
            fs::create_dir_all(&dir).unwrap();
            let script = dir.join("server.ps1");
            fs::write(&script, SERVER).unwrap();
            let out = dir.join("line.bin");
            let mode = if hold { "hold" } else { "read" };
            let mut child = Command::new("powershell.exe")
                .args([
                    "-NoProfile",
                    "-NonInteractive",
                    "-ExecutionPolicy",
                    "Bypass",
                ])
                .arg("-File")
                .arg(&script)
                .arg(&name)
                .arg(&out)
                .arg(mode)
                .arg("6000")
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()
                .unwrap();
            let mut ready = String::new();
            BufReader::new(child.stdout.take().unwrap())
                .read_line(&mut ready)
                .unwrap();
            assert_eq!(ready.trim(), "ready", "the fake pipe did not start");
            Channel { child, out }
        }

        fn finish(&mut self, wait: Duration) {
            let until = Instant::now() + wait;
            while Instant::now() < until {
                if self.child.try_wait().unwrap().is_some() {
                    return;
                }
                thread::sleep(Duration::from_millis(20));
            }
            let _ = self.child.kill();
            let _ = self.child.wait();
        }

        pub fn first(&mut self, wait: Duration) -> Option<Vec<u8>> {
            self.finish(wait);
            fs::read(&self.out).ok()
        }

        pub fn connections(&mut self, wait: Duration) -> usize {
            self.finish(wait);
            usize::from(self.out.with_extension("bin.connected").exists())
        }
    }

    impl Drop for Channel {
        fn drop(&mut self) {
            let _ = self.child.kill();
            let _ = self.child.wait();
            if let Some(dir) = self.out.parent() {
                let _ = fs::remove_dir_all(dir);
            }
        }
    }
}

use chan::Channel;

#[test]
fn the_helper_sends_kind_and_tab_only() {
    let _one = lock();
    let long_ok = "a".repeat(64);
    let too_long = "b".repeat(65);
    let cases: [(&str, Option<&str>, Value); 6] = [
        (
            "waiting",
            Some("fake-tab-1"),
            json!({ "kind": "waiting", "tab": "fake-tab-1" }),
        ),
        ("finished", None, json!({ "kind": "finished", "tab": null })),
        (
            "finished",
            Some("Fake_Tab-2"),
            json!({ "kind": "finished", "tab": "Fake_Tab-2" }),
        ),
        (
            "waiting",
            Some(long_ok.as_str()),
            json!({ "kind": "waiting", "tab": long_ok.as_str() }),
        ),
        (
            "waiting",
            Some(too_long.as_str()),
            json!({ "kind": "waiting", "tab": null }),
        ),
        (
            "waiting",
            Some("fake tab;rm"),
            json!({ "kind": "waiting", "tab": null }),
        ),
    ];
    for (kind, tab, want) in cases {
        let s = Scratch::new();
        #[allow(unused_mut)]
        let mut channel = Channel::open(&data_dir(&s.home()), false);
        let vars: Vec<(&str, &str)> = tab
            .map(|t| ("PEROUN_TERMINAL_TAB", t))
            .into_iter()
            .collect();
        let ran = helper(&s.home(), &[kind], &vars);
        quiet_success(&ran, kind);
        let bytes = channel
            .first(Duration::from_secs(8))
            .unwrap_or_else(|| panic!("{kind} {tab:?}: the channel got nothing"));
        assert_eq!(line_of(&bytes), want, "{kind} {tab:?}");
        let call = decode(&bytes).unwrap_or_else(|| panic!("{kind} {tab:?}: not decoded"));
        let wanted_kind = if kind == "waiting" {
            matches!(call.kind, Kind::Waiting)
        } else {
            matches!(call.kind, Kind::Finished)
        };
        assert!(wanted_kind, "{kind} {tab:?}");
        assert_eq!(call.tab.as_deref(), want["tab"].as_str(), "{kind} {tab:?}");
    }
}

#[test]
fn the_helper_exits_zero_without_peroun() {
    let _one = lock();
    let s = Scratch::new();
    let tab = [("PEROUN_TERMINAL_TAB", "fake-tab-1")];
    for kind in ["waiting", "finished"] {
        let ran = helper(&s.home(), &[kind], &tab);
        quiet_success(&ran, "no data folder");
        assert!(ran.took < MARGIN, "no data folder: {:?}", ran.took);
    }

    let data = data_dir(&s.home());
    fs::create_dir_all(&data).unwrap();
    let ran = helper(&s.home(), &["waiting"], &tab);
    quiet_success(&ran, "no channel");
    assert!(ran.took < MARGIN, "no channel: {:?}", ran.took);

    #[cfg(unix)]
    {
        let path = channel_path(&data);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        drop(std::os::unix::net::UnixListener::bind(&path).unwrap());
        assert!(path.exists(), "a stale socket file stays behind");
        let ran = helper(&s.home(), &["finished"], &tab);
        quiet_success(&ran, "a stale socket");
        assert!(ran.took < MARGIN, "a stale socket: {:?}", ran.took);

        fs::remove_file(&path).unwrap();
        fs::write(&path, "fake").unwrap();
        let ran = helper(&s.home(), &["waiting"], &tab);
        quiet_success(&ran, "a plain file");
        assert!(ran.took < MARGIN, "a plain file: {:?}", ran.took);
    }
}

#[test]
fn the_helper_prints_nothing() {
    let _one = lock();
    let s = Scratch::new();
    let tab = [("PEROUN_TERMINAL_TAB", "fake-tab-1")];
    let odd: [&[&str]; 6] = [
        &[],
        &["unknown"],
        &["WAITING"],
        &["waiting", "extra"],
        &["--help"],
        &[""],
    ];
    for args in odd {
        let ran = helper(&s.home(), args, &tab);
        quiet_success(&ran, &format!("{args:?}"));
        assert!(ran.took < MARGIN, "{args:?}: {:?}", ran.took);
    }
    for kind in ["waiting", "finished"] {
        #[allow(unused_mut)]
        let mut channel = Channel::open(&data_dir(&s.home()), false);
        let ran = helper(&s.home(), &[kind], &tab);
        quiet_success(&ran, kind);
        assert!(
            channel.first(Duration::from_secs(8)).is_some(),
            "{kind}: no call"
        );
    }
}

#[test]
fn the_helper_gives_up_after_200_ms() {
    let _one = lock();
    let s = Scratch::new();
    #[allow(unused_mut)]
    let mut channel = Channel::open(&data_dir(&s.home()), true);
    let ran = helper(
        &s.home(),
        &["waiting"],
        &[("PEROUN_TERMINAL_TAB", "fake-tab-1")],
    );
    quiet_success(&ran, "a channel that never reads");
    assert!(ran.took < MARGIN, "the helper waited {:?}", ran.took);
    assert_eq!(
        channel.connections(Duration::from_millis(300)),
        1,
        "the helper reached the channel"
    );
}

#[test]
fn the_helper_stays_silent_in_peroun_s_own_sessions() {
    let _one = lock();
    for kind in ["waiting", "finished"] {
        let s = Scratch::new();
        #[allow(unused_mut)]
        let mut channel = Channel::open(&data_dir(&s.home()), false);
        let vars = [
            ("PEROUN_SESSION", "1"),
            ("PEROUN_TERMINAL_TAB", "fake-tab-1"),
        ];
        let ran = helper(&s.home(), &[kind], &vars);
        quiet_success(&ran, kind);
        assert!(ran.took < MARGIN, "{kind}: {:?}", ran.took);
        let wait = if cfg!(windows) {
            Duration::from_secs(8)
        } else {
            Duration::from_millis(500)
        };
        assert_eq!(channel.connections(wait), 0, "{kind}: the helper connected");
    }
}
