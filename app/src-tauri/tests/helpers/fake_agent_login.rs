// A fake of the agent program's account commands (status, login, logout), driven by files in the
// folder PEROUN_FAKE_LOGIN_DIR names. The account tests compile it with rustc; it never signs in,
// opens a browser or reaches the network.
use std::env;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio, exit};
use std::thread::sleep;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const WAIT_MAX: Duration = Duration::from_secs(120);
const FILLER: &[u8] = b"fake-filler-";

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let ctl = env::var_os("PEROUN_FAKE_LOGIN_DIR").map(PathBuf::from);
    if args.first().is_some_and(|a| a.starts_with("http")) {
        if let Some(ctl) = ctl {
            append(&ctl.join("browser.log"), &format!("browser {}\n", args[0]));
        }
        return;
    }
    if args.first().map(String::as_str) == Some("--fake-sleeper") {
        sleep(WAIT_MAX);
        return;
    }
    let Some(ctl) = ctl else {
        eprintln!("fake agent: no control folder");
        exit(2);
    };
    let run = record(&ctl, &args);
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    let code = match words.as_slice() {
        ["--version"] => {
            println!("2.1.358 (fake)");
            0
        }
        ["auth", "status", ..] => status(&ctl),
        ["auth", "login", ..] => login(&ctl),
        ["auth", "logout", ..] => logout(&ctl),
        _ => {
            eprintln!("fake agent: unknown command");
            2
        }
    };
    append(&run, &format!("end {}\n", nanos()));
    exit(code);
}

fn append(path: &Path, text: &str) {
    let mut file = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .expect("the control folder is writable");
    file.write_all(text.as_bytes()).unwrap();
}

fn nanos() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos()
}

fn record(ctl: &Path, args: &[String]) -> PathBuf {
    let runs = ctl.join("runs");
    fs::create_dir_all(&runs).unwrap();
    let at = nanos();
    let mut text = format!("at {at}\npid {}\n", std::process::id());
    for arg in args {
        text.push_str(&format!("arg {arg}\n"));
    }
    for (name, value) in env::vars_os() {
        let (name, value) = (name.to_string_lossy(), value.to_string_lossy());
        if !value.contains('\n') {
            text.push_str(&format!("env {name}={value}\n"));
        }
    }
    let name = format!("{at:040}-{}.txt", std::process::id());
    let path = runs.join(name);
    fs::write(&path, text).unwrap();
    path
}

fn read(ctl: &Path, name: &str) -> Option<String> {
    fs::read_to_string(ctl.join(name)).ok()
}

fn number(ctl: &Path, name: &str) -> Option<i64> {
    read(ctl, name).and_then(|t| t.trim().parse().ok())
}

fn config_dir() -> Option<PathBuf> {
    if let Some(dir) = env::var_os("CLAUDE_CONFIG_DIR").filter(|v| !v.is_empty()) {
        return Some(PathBuf::from(dir));
    }
    env::var_os("HOME")
        .or_else(|| env::var_os("USERPROFILE"))
        .map(|home| PathBuf::from(home).join(".claude"))
}

// Only a folder inside the test's own temporary root is ever written.
fn safe_config_dir(ctl: &Path) -> Option<PathBuf> {
    let dir = config_dir()?;
    let root = fs::canonicalize(ctl.parent()?).ok()?;
    let real = fs::canonicalize(&dir).ok()?;
    if real.starts_with(&root) {
        Some(dir)
    } else {
        append(
            &ctl.join("refused-writes.log"),
            &format!("{}\n", dir.display()),
        );
        None
    }
}

fn credentials(ctl: &Path) -> Option<PathBuf> {
    safe_config_dir(ctl).map(|dir| dir.join(".credentials.json"))
}

fn out(bytes: &[u8]) {
    let mut stdout = std::io::stdout().lock();
    stdout.write_all(bytes).unwrap();
    stdout.flush().unwrap();
}

fn status(ctl: &Path) -> i32 {
    if let Some(ms) = number(ctl, "status.sleep") {
        sleep(Duration::from_millis(ms as u64).min(WAIT_MAX));
    }
    if let Some(text) = read(ctl, "status.out") {
        out(text.as_bytes());
        return number(ctl, "status.exit").unwrap_or(0) as i32;
    }
    let signed_in = credentials(ctl).is_some_and(|c| c.is_file());
    let name = if signed_in {
        "status-signed-in.out"
    } else {
        "status-signed-out.out"
    };
    out(read(ctl, name).unwrap_or_default().as_bytes());
    out(b"\n");
    if signed_in { 0 } else { 1 }
}

fn logout(ctl: &Path) -> i32 {
    let code = number(ctl, "logout.exit").unwrap_or(0) as i32;
    if code == 0 {
        if let Some(file) = credentials(ctl) {
            let _ = fs::remove_file(file);
        }
        out("Successfully logged out from your <service> account.\n".as_bytes());
    } else {
        out(b"fake-logout-failure: the sign-out did not finish\n");
    }
    code
}

fn fill(total: usize) {
    let bytes: Vec<u8> = (0..total)
        .map(|i| {
            if i + 1 == total || i % 64 == 63 {
                b'\n'
            } else {
                FILLER[i % 64 % FILLER.len()]
            }
        })
        .collect();
    out(&bytes);
}

fn open_browser(ctl: &Path, url: &str) {
    match env::var_os("BROWSER").filter(|v| !v.is_empty()) {
        Some(browser) => {
            let _ = Command::new(browser)
                .arg(url)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
        }
        None => append(&ctl.join("browser.log"), &format!("system {url}\n")),
    }
}

// One step per line of login.script: print, prompt, fill, browser, sleep, sleeper, credentials,
// wait, exit.
fn login(ctl: &Path) -> i32 {
    let script = read(ctl, "login.script").unwrap_or_default();
    for line in script.split('\n').filter(|l| !l.is_empty()) {
        let (step, rest) = line.split_once(' ').unwrap_or((line, ""));
        match step {
            "print" => out(format!("{rest}\n").as_bytes()),
            "prompt" => out(rest.as_bytes()),
            "fill" => fill(rest.parse().unwrap()),
            "browser" => open_browser(ctl, rest),
            "sleep" => sleep(Duration::from_millis(rest.parse().unwrap())),
            "sleeper" => {
                let child = Command::new(env::current_exe().unwrap())
                    .arg("--fake-sleeper")
                    .stdin(Stdio::null())
                    .spawn()
                    .unwrap();
                fs::write(ctl.join("sleeper.pid"), child.id().to_string()).unwrap();
            }
            "credentials" => {
                if let Some(file) = credentials(ctl) {
                    fs::write(file, "{\"fake\":\"FAKE_CREDENTIAL_0000\"}").unwrap();
                }
            }
            "wait" => sleep(WAIT_MAX),
            "exit" => return rest.parse().unwrap(),
            other => panic!("fake agent: unknown step {other}"),
        }
    }
    0
}
