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
    touch_config(&ctl);
    let code = match words.as_slice() {
        ["--version"] => {
            if ctl.join("version.hang").exists() {
                sleep(WAIT_MAX);
            }
            let text = read(&ctl, "version.out").unwrap_or_else(|| "2.1.358 (fake)\n".into());
            out(text.as_bytes());
            0
        }
        ["auth", "--help"] => help(&ctl, "help.auth"),
        ["auth", "login", "--help"] => help(&ctl, "help.login"),
        [] => login(&ctl),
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

// With `writes-config` in the control folder, a run leaves `.claude.json` in its folder, as the
// agent's first run does.
fn touch_config(ctl: &Path) {
    if ctl.join("writes-config").exists() {
        if let Some(dir) = safe_config_dir(ctl) {
            let _ = fs::write(dir.join(".claude.json"), "{\"fake\":true}");
        }
    }
}

// Prints the help text the control folder holds; `help.sleep` delays it, `help.exit` sets the exit.
fn help(ctl: &Path, name: &str) -> i32 {
    if let Some(ms) = number(ctl, "help.sleep") {
        sleep(Duration::from_millis(ms as u64).min(WAIT_MAX));
    }
    out(read(ctl, name).unwrap_or_default().as_bytes());
    number(ctl, "help.exit").unwrap_or(0) as i32
}

fn await_file(ctl: &Path, name: &str) {
    let until = SystemTime::now() + WAIT_MAX;
    while !ctl.join(name).exists() && SystemTime::now() < until {
        sleep(Duration::from_millis(20));
    }
}

fn hex(text: &str) -> Vec<u8> {
    (0..text.len() / 2)
        .map(|i| u8::from_str_radix(&text[i * 2..i * 2 + 2], 16).unwrap())
        .collect()
}

// One line of input, its bytes appended to input.log as they came.
fn read_line(ctl: &Path) -> Vec<u8> {
    use std::io::Read;
    let mut line = Vec::new();
    let mut stdin = std::io::stdin().lock();
    let mut byte = [0u8; 1];
    while let Ok(1) = stdin.read(&mut byte) {
        line.push(byte[0]);
        if byte[0] == b'\n' {
            break;
        }
    }
    let mut file = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(ctl.join("input.log"))
        .unwrap();
    file.write_all(&line).unwrap();
    line
}

fn credentials(ctl: &Path) -> Option<PathBuf> {
    safe_config_dir(ctl).map(|dir| dir.join(".credentials.json"))
}

fn out(bytes: &[u8]) {
    let mut stdout = std::io::stdout().lock();
    stdout.write_all(bytes).unwrap();
    stdout.flush().unwrap();
}

// With `status.read-first`, the status reads the credentials before its sleep, as a status that
// does slow work after its read.
fn status(ctl: &Path) -> i32 {
    let early = ctl
        .join("status.read-first")
        .exists()
        .then(|| credentials(ctl).is_some_and(|c| c.is_file()));
    if let Some(ms) = number(ctl, "status.sleep") {
        sleep(Duration::from_millis(ms as u64).min(WAIT_MAX));
    }
    if let Some(text) = read(ctl, "status.out") {
        out(text.as_bytes());
        return number(ctl, "status.exit").unwrap_or(0) as i32;
    }
    let signed_in = early.unwrap_or_else(|| credentials(ctl).is_some_and(|c| c.is_file()));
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

// One step per line of login.script: print, prompt, hex, fill, browser, sleep, sleeper, escaper,
// credentials, read, echo, noecho, mark, await, wait, exit.
fn login(ctl: &Path) -> i32 {
    let script = read(ctl, "login.script").unwrap_or_default();
    let mut input = Vec::new();
    for line in script.split('\n').filter(|l| !l.is_empty()) {
        let (step, rest) = line.split_once(' ').unwrap_or((line, ""));
        match step {
            "print" => out(format!("{rest}\n").as_bytes()),
            "prompt" => out(rest.as_bytes()),
            "hex" => out(&hex(rest)),
            "read" => input = read_line(ctl),
            "echo" => {
                let said = String::from_utf8_lossy(&input);
                out(format!("{rest}{}\n", said.trim_end()).as_bytes());
            }
            "mark" => fs::write(ctl.join(rest), "").unwrap(),
            "noecho" => {
                let _ = Command::new("stty").arg("-echo").status();
            }
            "await" => await_file(ctl, rest),
            "escaper" => {
                let ready = ctl.join("escaper.ready");
                let child = Command::new("perl")
                    .args(["-MPOSIX", "-e", "POSIX::setsid(); open(F, '>', $ARGV[0]); close(F); sleep 25"])
                    .arg(&ready)
                    .stdin(Stdio::null())
                    .spawn();
                if let Ok(child) = child {
                    // Only once it has left the process group does it hold the output alone.
                    let until = SystemTime::now() + Duration::from_secs(10);
                    while !ready.exists() && SystemTime::now() < until {
                        sleep(Duration::from_millis(5));
                    }
                    fs::write(ctl.join("escaper.pid"), child.id().to_string()).unwrap();
                }
            }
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
