use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use peroun_lib::config::notify_hooks::notify_others_set_with;
use peroun_lib::config::notify_hooks::start_channel as start;
use peroun_lib::read_notify_others;
use peroun_notify::{Call, Kind, NOTIFY_MSG_MAX, NOTIFY_RATE_MAX, NOTIFY_READ_MS, channel_path};

const TABS: [&str; 2] = ["fake-tab-1", "fake-tab-2"];

type Seen = Arc<Mutex<Vec<(String, Option<String>)>>>;

struct Rig {
    _stop: Box<dyn std::any::Any>,
    data: PathBuf,
    seen: Seen,
    others: Arc<AtomicBool>,
    _tmp: tempfile::TempDir,
}

// Short folders, so no rig falls back to the shared one under the temporary folder.
fn short_tmp() -> tempfile::TempDir {
    if cfg!(unix) {
        tempfile::Builder::new()
            .prefix("pc")
            .tempdir_in("/tmp")
            .unwrap()
    } else {
        tempfile::tempdir().unwrap()
    }
}

fn rig_with(others: bool) -> Rig {
    let tmp = short_tmp();
    let data = tmp.path().join("d");
    fs::create_dir_all(&data).unwrap();
    let seen: Seen = Arc::new(Mutex::new(Vec::new()));
    let others = Arc::new(AtomicBool::new(others));
    let into = seen.clone();
    let emit = Arc::new(move |call: Call| {
        let kind = match call.kind {
            Kind::Working => "working",
            Kind::Waiting => "waiting",
            Kind::Finished => "finished",
        };
        into.lock().unwrap().push((kind.to_string(), call.tab));
    });
    let known = Arc::new(|id: &str| TABS.contains(&id));
    let stop = start(&data, known, others.clone(), emit).unwrap();
    Rig {
        _stop: Box::new(stop),
        data,
        seen,
        others,
        _tmp: tmp,
    }
}

fn rig() -> Rig {
    rig_with(false)
}

#[cfg(unix)]
fn connect(path: &Path) -> std::os::unix::net::UnixStream {
    let until = Instant::now() + Duration::from_secs(4);
    loop {
        match std::os::unix::net::UnixStream::connect(path) {
            Ok(s) => return s,
            Err(e) if Instant::now() > until => panic!("{}: {e}", path.display()),
            Err(_) => thread::sleep(Duration::from_millis(20)),
        }
    }
}

#[cfg(windows)]
fn connect(path: &Path) -> fs::File {
    let until = Instant::now() + Duration::from_secs(4);
    loop {
        match fs::OpenOptions::new().write(true).open(path) {
            Ok(f) => return f,
            Err(e) if Instant::now() > until => panic!("{}: {e}", path.display()),
            Err(_) => thread::sleep(Duration::from_millis(20)),
        }
    }
}

impl Rig {
    fn send(&self, bytes: &[u8]) {
        let mut conn = connect(&channel_path(&self.data));
        let _ = conn.write_all(bytes);
        let _ = conn.flush();
    }

    fn call(&self, kind: &str, tab: Option<&str>) {
        let tab = tab.map_or("null".to_string(), |t| format!("\"{t}\""));
        self.send(format!("{{\"kind\":\"{kind}\",\"tab\":{tab}}}\n").as_bytes());
    }

    // Waits for `n` calls, then a little longer so a stray extra one shows too.
    fn seen_after(&self, n: usize, wait: Duration) -> Vec<(String, Option<String>)> {
        let until = Instant::now() + wait;
        while Instant::now() < until && self.seen.lock().unwrap().len() < n {
            thread::sleep(Duration::from_millis(10));
        }
        thread::sleep(Duration::from_millis(300));
        self.seen.lock().unwrap().clone()
    }
}

fn one(kind: &str, tab: Option<&str>) -> (String, Option<String>) {
    (kind.to_string(), tab.map(str::to_string))
}

fn sorted(mut v: Vec<(String, Option<String>)>) -> Vec<(String, Option<String>)> {
    v.sort();
    v
}

#[cfg(unix)]
#[test]
fn the_channel_is_the_user_s_only() {
    use std::os::unix::fs::{FileTypeExt, PermissionsExt};
    use std::os::unix::net::UnixListener;

    let mode = |p: &Path| fs::symlink_metadata(p).unwrap().permissions().mode() & 0o777;
    let r = rig();
    let path = channel_path(&r.data);
    assert!(path.starts_with(&r.data), "{}", path.display());
    let meta = fs::symlink_metadata(&path).unwrap();
    assert!(meta.file_type().is_socket(), "{}", path.display());
    assert_eq!(mode(&path), 0o600, "the socket");
    assert_eq!(mode(path.parent().unwrap()), 0o700, "the socket's folder");
    r.call("waiting", Some("fake-tab-1"));
    assert_eq!(
        r.seen_after(1, Duration::from_secs(3)),
        vec![one("waiting", Some("fake-tab-1"))]
    );

    let tmp = short_tmp();
    let data = tmp.path().join("d");
    let old = channel_path(&data);
    let folder = old.parent().unwrap();
    fs::create_dir_all(folder).unwrap();
    fs::set_permissions(folder, fs::Permissions::from_mode(0o700)).unwrap();
    drop(UnixListener::bind(&old).unwrap());
    assert!(old.exists(), "a stale socket file");
    let seen: Seen = Arc::new(Mutex::new(Vec::new()));
    let into = seen.clone();
    let emit = Arc::new(move |call: Call| into.lock().unwrap().push(("call".into(), call.tab)));
    let known = Arc::new(|id: &str| TABS.contains(&id));
    let others = Arc::new(AtomicBool::new(false));
    let stop: Box<dyn std::any::Any> = Box::new(
        start(&data, known.clone(), others.clone(), emit.clone())
            .expect("a stale socket file is replaced"),
    );
    let mut conn = connect(&old);
    conn.write_all(b"{\"kind\":\"finished\",\"tab\":\"fake-tab-2\"}\n")
        .unwrap();
    drop(conn);
    let until = Instant::now() + Duration::from_secs(3);
    while Instant::now() < until && seen.lock().unwrap().is_empty() {
        thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(seen.lock().unwrap().len(), 1, "the new channel answers");
    drop(stop);

    let tmp = short_tmp();
    let data = tmp.path().join("d");
    let live = channel_path(&data);
    let folder = live.parent().unwrap();
    fs::create_dir_all(folder).unwrap();
    fs::set_permissions(folder, fs::Permissions::from_mode(0o700)).unwrap();
    let listener = UnixListener::bind(&live).unwrap();
    let taken = start(&data, known, others, emit).map(|s| Box::new(s) as Box<dyn std::any::Any>);
    drop(taken);
    listener.set_nonblocking(true).unwrap();
    let _client = std::os::unix::net::UnixStream::connect(&live)
        .expect("a socket someone listens on is left in place");
    let until = Instant::now() + Duration::from_secs(3);
    let mut reached = false;
    while Instant::now() < until && !reached {
        reached = listener.accept().is_ok();
        thread::sleep(Duration::from_millis(10));
    }
    assert!(reached, "the listening socket still belongs to its owner");
}

#[test]
fn the_channel_refuses_unknown_kinds_and_tabs() {
    let r = rig();
    let refused: [&[u8]; 12] = [
        b"{\"kind\":\"started\",\"tab\":\"fake-tab-1\"}\n",
        b"{\"kind\":\"Waiting\",\"tab\":\"fake-tab-1\"}\n",
        b"{\"kind\":\"\",\"tab\":\"fake-tab-1\"}\n",
        b"{\"kind\":7,\"tab\":\"fake-tab-1\"}\n",
        b"{\"tab\":\"fake-tab-1\"}\n",
        b"{\"kind\":\"waiting\",\"tab\":\"fake-tab-9\"}\n",
        b"{\"kind\":\"waiting\",\"tab\":\"../fake-tab-1\"}\n",
        b"{\"kind\":\"waiting\",\"tab\":7}\n",
        b"{\"kind\":\"finished\",\"tab\":[\"fake-tab-1\"]}\n",
        b"not json at all\n",
        b"\n",
        b"{\"kind\":\"waiting\",\"tab\":\"fake-tab-1\"} trailing\n",
    ];
    for bytes in refused {
        r.send(bytes);
    }
    r.call("waiting", Some("fake-tab-1"));
    r.call("finished", Some("fake-tab-2"));
    assert_eq!(
        sorted(r.seen_after(2, Duration::from_secs(5))),
        vec![
            one("finished", Some("fake-tab-2")),
            one("waiting", Some("fake-tab-1")),
        ]
    );
}

// A valid call padded with spaces to exactly `len` bytes, its newline included.
fn padded(tab: &str, len: usize) -> Vec<u8> {
    let head = format!("{{\"kind\":\"waiting\",\"tab\":\"{tab}\"");
    let pad = len - head.len() - 2;
    format!("{head}{}}}\n", " ".repeat(pad)).into_bytes()
}

#[test]
fn the_channel_caps_size_time_and_rate() {
    assert_eq!(NOTIFY_MSG_MAX, 256);
    let size = rig();
    let at_cap = padded("fake-tab-1", NOTIFY_MSG_MAX);
    let past_cap = padded("fake-tab-2", NOTIFY_MSG_MAX + 1);
    assert_eq!((at_cap.len(), past_cap.len()), (256, 257));
    size.send(&at_cap);
    size.send(&past_cap);
    size.send(&padded("fake-tab-2", 4096));
    assert_eq!(
        size.seen_after(1, Duration::from_secs(3)),
        vec![one("waiting", Some("fake-tab-1"))],
        "256 bytes pass, 257 do not"
    );

    let time = rig();
    let mut slow = connect(&channel_path(&time.data));
    slow.write_all(b"{\"kind\":\"waiting\",").unwrap();
    let _idle = connect(&channel_path(&time.data));
    thread::sleep(Duration::from_millis(NOTIFY_READ_MS + 600));
    let _ = slow.write_all(b"\"tab\":\"fake-tab-1\"}\n");
    let _ = slow.flush();
    drop(slow);
    time.call("finished", Some("fake-tab-2"));
    assert_eq!(
        time.seen_after(1, Duration::from_secs(4)),
        vec![one("finished", Some("fake-tab-2"))],
        "a line not done within the read time is dropped; an idle client blocks no one"
    );

    assert_eq!(NOTIFY_RATE_MAX, 20);
    let rate = rig();
    let began = Instant::now();
    for i in 0..=NOTIFY_RATE_MAX {
        let tab = TABS[usize::try_from(i).unwrap() % 2];
        rate.call("waiting", Some(tab));
    }
    let took = began.elapsed();
    let first = rate.seen_after(20, Duration::from_secs(3)).len();
    if took < Duration::from_millis(900) {
        assert_eq!(first, 20, "20 calls in a second pass, the 21st is dropped");
    } else {
        assert!(first <= 21, "{first} calls in {took:?}");
        eprintln!("21 calls took {took:?}; the exact cap is not checked");
    }
    thread::sleep(Duration::from_millis(1_200));
    rate.call("finished", Some("fake-tab-1"));
    let later = rate.seen_after(first + 1, Duration::from_secs(3));
    assert_eq!(later.len(), first + 1, "a new second takes calls again");
    assert_eq!(later.last().unwrap(), &one("finished", Some("fake-tab-1")));
}

#[test]
fn other_terminals_count_only_when_allowed() {
    let r = rig();
    r.call("waiting", None);
    r.call("finished", Some("fake-tab-1"));
    assert_eq!(
        r.seen_after(1, Duration::from_secs(3)),
        vec![one("finished", Some("fake-tab-1"))],
        "off: a call without a tab is dropped"
    );

    r.others.store(true, Ordering::SeqCst);
    r.call("waiting", None);
    r.call("finished", Some("fake-tab-9"));
    assert_eq!(
        r.seen_after(2, Duration::from_secs(3)),
        vec![one("finished", Some("fake-tab-1")), one("waiting", None)],
        "on: a call without a tab counts; an unknown tab still does not"
    );

    r.others.store(false, Ordering::SeqCst);
    r.call("finished", None);
    assert_eq!(r.seen_after(3, Duration::from_millis(700)).len(), 2);

    let on = rig_with(true);
    on.call("finished", None);
    assert_eq!(
        on.seen_after(1, Duration::from_secs(3)),
        vec![one("finished", None)]
    );
}

#[cfg(unix)]
#[test]
fn a_long_data_folder_falls_back_to_a_short_socket() {
    use peroun_notify::channel_path_with;
    use std::os::unix::fs::MetadataExt;

    let temp = PathBuf::from("/fake-tmp");
    let uid = 501;
    let fallback = temp.join(format!("peroun-{uid}")).join("n.sock");
    let root = PathBuf::from("/fake-data");
    let socket_len = |data: &Path| {
        let full = channel_path_with(data, &temp, uid, usize::MAX);
        assert!(full.starts_with(data), "{}", full.display());
        full.as_os_str().len() - data.as_os_str().len()
    };
    let tail = socket_len(&root.join("x"));
    // A data folder whose own socket path is `len` bytes long.
    let data_for = |len: usize| {
        let pad = len - tail - root.as_os_str().len() - 1;
        root.join("x".repeat(pad))
    };

    // The limit holds the path's closing zero byte too.
    for (max, kept, over) in [(104, 103, [104, 105]), (108, 107, [108, 109])] {
        let data = data_for(kept);
        let own = channel_path_with(&data, &temp, uid, max);
        assert_eq!(own.as_os_str().len(), kept);
        assert!(own.starts_with(&data), "{} kept: {}", kept, own.display());
        for len in over {
            let data = data_for(len);
            assert_eq!(
                channel_path_with(&data, &temp, uid, usize::MAX)
                    .as_os_str()
                    .len(),
                len
            );
            assert_eq!(
                channel_path_with(&data, &temp, uid, max),
                fallback,
                "{len} bytes against {max}"
            );
        }
    }

    let tmp = short_tmp();
    let probe = tmp.path().join("probe");
    fs::write(&probe, "fake").unwrap();
    let me = fs::metadata(&probe).unwrap().uid();
    let limit = if cfg!(target_os = "macos") { 104 } else { 108 };
    let long = tmp.path().join("y".repeat(120));
    assert_eq!(
        channel_path(&long),
        channel_path_with(&long, &std::env::temp_dir(), me, limit)
    );
    assert!(channel_path(&long).as_os_str().len() < limit);
    let short = tmp.path().join("d");
    assert!(channel_path(&short).starts_with(&short));
}

#[test]
fn the_others_switch_outlives_a_restart() {
    let tmp = short_tmp();
    let config = tmp.path().join("fake-config");
    fs::create_dir_all(&config).unwrap();
    let file = config.join("notify.json");
    fs::write(&file, "not json at all").unwrap();
    let flag = AtomicBool::new(false);

    notify_others_set_with(&config, &flag, true).unwrap();
    assert!(flag.load(Ordering::SeqCst), "the running flag");
    let v: serde_json::Value = serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
    assert_eq!(v["others"], true, "{v}");
    let names: Vec<String> = fs::read_dir(&config)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().to_string())
        .collect();
    assert_eq!(
        names,
        vec!["notify.json".to_string()],
        "no temporary file left"
    );

    assert!(read_notify_others(&config), "read again after a restart");
    let after = rig_with(read_notify_others(&config));
    after.call("waiting", None);
    assert_eq!(
        after.seen_after(1, Duration::from_secs(3)),
        vec![one("waiting", None)]
    );

    notify_others_set_with(&config, &flag, false).unwrap();
    assert!(!flag.load(Ordering::SeqCst));
    assert!(!read_notify_others(&config));
    let off = rig_with(read_notify_others(&config));
    off.call("waiting", None);
    assert!(off.seen_after(1, Duration::from_millis(700)).is_empty());
}

#[cfg(windows)]
#[test]
fn the_pipe_admits_only_the_user() {
    const PROBE: &str = r#"
param([string]$name)
$rights = [System.IO.Pipes.PipeAccessRights]'Write, ReadPermissions'
$c = New-Object System.IO.Pipes.NamedPipeClientStream('.', $name, $rights, [System.IO.Pipes.PipeOptions]::None, [System.Security.Principal.TokenImpersonationLevel]::None, [System.IO.HandleInheritability]::None)
$c.Connect(5000)
$acl = $c.GetAccessControl()
[Console]::Out.WriteLine('user|' + [System.Security.Principal.WindowsIdentity]::GetCurrent().User.Value)
foreach ($r in $acl.GetAccessRules($true, $true, [System.Security.Principal.SecurityIdentifier])) {
  [Console]::Out.WriteLine([string]$r.AccessControlType + '|' + $r.IdentityReference.Value)
}
$c.Dispose()
"#;
    let r = rig();
    let pipe = channel_path(&r.data);
    let text = pipe.to_string_lossy().to_string();
    let name = text
        .strip_prefix(r"\\.\pipe\")
        .unwrap_or_else(|| panic!("not a pipe name: {text}"))
        .to_string();
    r.call("waiting", Some("fake-tab-1"));
    assert_eq!(
        r.seen_after(1, Duration::from_secs(5)),
        vec![one("waiting", Some("fake-tab-1"))]
    );

    let tmp = tempfile::tempdir().unwrap();
    let script = tmp.path().join("probe.ps1");
    fs::write(&script, PROBE).unwrap();
    let out = std::process::Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
        ])
        .arg("-File")
        .arg(&script)
        .arg(&name)
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    assert!(
        out.status.success(),
        "{text}\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let lines: Vec<(&str, &str)> = text
        .lines()
        .filter_map(|l| l.trim().split_once('|'))
        .collect();
    let user = lines
        .iter()
        .find(|(k, _)| *k == "user")
        .map(|(_, sid)| *sid)
        .unwrap_or_else(|| panic!("no user: {text}"));
    let allowed: Vec<&str> = lines
        .iter()
        .filter(|(k, _)| *k == "Allow")
        .map(|(_, sid)| *sid)
        .collect();
    assert!(!allowed.is_empty(), "{text}");
    assert!(
        allowed.iter().all(|sid| *sid == user),
        "only the user is allowed: {text}"
    );
}
