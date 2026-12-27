//! Commands for sessions of other agents, which speak the Agent Client Protocol.

use std::time::Duration;

use serde_json::Value;
use tauri::{AppHandle, Manager, Runtime};

use super::commands::{AgentState, consented_launch, start_request};
use super::host::{AgentHost, AgentPid, StartRequest};
use crate::agents::AgentsState;
use crate::agents::consent::NativeConsent;

/// The most an agent session's history keeps, in bytes of its events' JSON.
pub const MAX_ACP_HISTORY_BYTES: usize = 67_108_864;
/// A mode id, or the value of the option that carries the modes.
pub const MAX_MODE_OR_VALUE_CHARS: usize = 200;
pub const MAX_AUTH_METHOD_ID_CHARS: usize = 64;
pub const MAX_CONFIG_ID_CHARS: usize = 200;
/// How far a running process's start time may be from the one reported for it to be the same.
pub const PID_START_TOLERANCE: Duration = Duration::from_secs(2);

/// The session ids an agent may give, for resuming.
pub const ACP_SESSION_ID: &str = r"^[A-Za-z0-9][A-Za-z0-9._:-]{0,127}$";
pub const ACP_START_TIMEOUT: Duration = Duration::from_secs(45);
pub const AGENT_DESCRIBE_TIMEOUT: Duration = Duration::from_secs(45);
pub const AGENT_LIST_TIMEOUT: Duration = Duration::from_secs(75);

pub(crate) const NO_SUCH_SETTING: &str = "This session's agent has no such setting";
pub(crate) const INVALID_PARAMS: &str = "invalid params";
const NO_PROFILES: &str = "Only the default agent uses connection profiles";
const OWN_MODES: &str = "This agent uses its own modes";
const STARTING: &str = "Peroun is still starting";

pub fn valid_acp_session_id(id: &str) -> bool {
    let mut chars = id.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphanumeric())
        && id.len() <= 128
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | ':' | '-'))
}

/// Why another agent's start cannot carry what the request asks for, if it cannot.
pub(crate) fn start_refusal(req: &StartRequest) -> Option<&'static str> {
    if req
        .profile_id
        .as_deref()
        .is_some_and(|id| id != crate::profiles::INHERIT_ID)
    {
        return Some(NO_PROFILES);
    }
    req.permission_mode.is_some().then_some(OWN_MODES)
}

pub(crate) fn check_chars(text: &str, max: usize) -> Result<(), String> {
    if text.chars().count() > max {
        return Err(INVALID_PARAMS.to_string());
    }
    Ok(())
}

/// The pid guard alone: never pid 0 or 1, the app itself or, on Unix, the app's own group.
pub fn may_end(pid: u32, own_pid: u32, own_group: u32) -> bool {
    pid > 1 && pid != own_pid && !(cfg!(unix) && pid == own_group)
}

/// Ends a recorded agent's process tree when the pid is still that agent's; true when it sent
/// the end.
pub fn end_agent_tree(entry: AgentPid) -> bool {
    if !may_end(entry.pid, std::process::id(), own_group()) {
        return false;
    }
    end_if_same(entry, started(entry.pid))
}

/// Ends every recorded agent's tree as `end_agent_tree` does.
#[cfg(not(windows))]
pub(crate) fn end_agent_trees(entries: Vec<AgentPid>) {
    for entry in entries {
        end_agent_tree(entry);
    }
}

// Each start time costs a PowerShell call, so all of them are read in one.
#[cfg(windows)]
pub(crate) fn end_agent_trees(entries: Vec<AgentPid>) {
    let (own, group) = (std::process::id(), own_group());
    let entries: Vec<AgentPid> = entries
        .into_iter()
        .filter(|e| may_end(e.pid, own, group))
        .collect();
    let pids: Vec<u32> = entries.iter().map(|e| e.pid).collect();
    for (entry, started) in entries.into_iter().zip(started_all(&pids)) {
        end_if_same(entry, started);
    }
}

fn end_if_same(entry: AgentPid, started: Started) -> bool {
    let tolerance = PID_START_TOLERANCE.as_millis() as u64;
    match started {
        Started::Gone => end_gone_group(entry.pid),
        Started::At(ms) if ms.abs_diff(entry.start_ms) <= tolerance => {
            crate::guard::kill_tree(entry.pid);
            true
        }
        Started::At(_) | Started::Unknown => false,
    }
}

#[derive(Debug, PartialEq, Eq)]
enum Started {
    Gone,
    At(u64),
    Unknown,
}

#[cfg(unix)]
fn own_group() -> u32 {
    u32::try_from(nix::unistd::getpgrp().as_raw()).unwrap_or(0)
}

#[cfg(not(unix))]
fn own_group() -> u32 {
    0
}

// A group id is not reused while the group lives, so with its leader gone it is the agent's.
#[cfg(unix)]
fn end_gone_group(pid: u32) -> bool {
    crate::guard::kill_tree(pid);
    true
}

// Without its root the tree cannot be found.
#[cfg(not(unix))]
fn end_gone_group(_pid: u32) -> bool {
    false
}

#[cfg(unix)]
fn exists(pid: u32) -> Option<bool> {
    let raw = nix::unistd::Pid::from_raw(i32::try_from(pid).ok()?);
    match nix::sys::signal::kill(raw, None) {
        Ok(()) | Err(nix::errno::Errno::EPERM) => Some(true),
        Err(nix::errno::Errno::ESRCH) => Some(false),
        Err(_) => None,
    }
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

// Linux reports start times in USER_HZ ticks since boot, 100 on every architecture it runs on.
#[cfg(target_os = "linux")]
fn started(pid: u32) -> Started {
    const TICKS_PER_SECOND: u64 = 100;
    match exists(pid) {
        Some(true) => {}
        Some(false) => return Started::Gone,
        None => return Started::Unknown,
    }
    let ticks = std::fs::read_to_string(format!("/proc/{pid}/stat"))
        .ok()
        .and_then(|stat| proc_start_ticks(&stat));
    let uptime = std::fs::read_to_string("/proc/uptime")
        .ok()
        .and_then(|text| {
            let secs: f64 = text.split_whitespace().next()?.parse().ok()?;
            Some((secs * 1000.0) as u64)
        });
    match (ticks, uptime) {
        (Some(ticks), Some(uptime)) => {
            let boot = now_ms().saturating_sub(uptime);
            Started::At(boot + ticks * 1000 / TICKS_PER_SECOND)
        }
        _ => Started::Unknown,
    }
}

// The command name in parentheses may hold spaces, so fields count from its closing one.
#[cfg(any(target_os = "linux", test))]
fn proc_start_ticks(stat: &str) -> Option<u64> {
    let (_, rest) = stat.rsplit_once(')')?;
    rest.split_whitespace().nth(19)?.parse().ok()
}

// `ps` counts whole seconds, so the middle of that second stands for the start.
#[cfg(target_os = "macos")]
fn started(pid: u32) -> Started {
    match exists(pid) {
        Some(true) => {}
        Some(false) => return Started::Gone,
        None => return Started::Unknown,
    }
    let out = std::process::Command::new("/bin/ps")
        .args(["-o", "etime=", "-p", &pid.to_string()])
        .env("LC_ALL", "C")
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .output();
    match out
        .ok()
        .and_then(|o| elapsed_secs(&String::from_utf8_lossy(&o.stdout)))
    {
        Some(secs) => Started::At(now_ms().saturating_sub(secs * 1000 + 500)),
        None => Started::Unknown,
    }
}

/// `ps`'s elapsed time, `[[dd-]hh:]mm:ss`, in seconds.
#[cfg(any(target_os = "macos", test))]
fn elapsed_secs(text: &str) -> Option<u64> {
    let text = text.trim();
    let (days, clock) = match text.split_once('-') {
        Some((d, rest)) => (d.parse::<u64>().ok()?, rest),
        None => (0, text),
    };
    let parts: Vec<u64> = clock
        .split(':')
        .map(|p| p.parse().ok())
        .collect::<Option<_>>()?;
    let (h, m, s) = match parts[..] {
        [m, s] => (0, m, s),
        [h, m, s] => (h, m, s),
        _ => return None,
    };
    Some(((days * 24 + h) * 60 + m) * 60 + s)
}

#[cfg(all(unix, not(any(target_os = "linux", target_os = "macos"))))]
fn started(pid: u32) -> Started {
    match exists(pid) {
        Some(false) => Started::Gone,
        _ => Started::Unknown,
    }
}

// The system's own creation time, through the system's PowerShell.
#[cfg(windows)]
fn started(pid: u32) -> Started {
    started_all(&[pid]).pop().unwrap_or(Started::Unknown)
}

#[cfg(windows)]
fn started_all(pids: &[u32]) -> Vec<Started> {
    // Each call's command line stays far below the system's limit.
    pids.chunks(256).flat_map(started_chunk).collect()
}

#[cfg(windows)]
fn started_chunk(pids: &[u32]) -> Vec<Started> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let root = std::env::var_os("SystemRoot")
        .map(std::path::PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| std::path::PathBuf::from(r"C:\Windows"));
    let program = root.join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
    let ids: Vec<String> = pids.iter().map(u32::to_string).collect();
    let script = format!(
        "foreach ($i in @({})) {{ try {{ \
         $p = Get-Process -Id $i -ErrorAction SilentlyContinue; \
         if ($p) {{ [string]$i + ' ' + ([DateTimeOffset]$p.StartTime).ToUnixTimeMilliseconds() }} \
         else {{ [string]$i + ' gone' }} }} catch {{ }} }}",
        ids.join(",")
    );
    let out = std::process::Command::new(program)
        .args(["-NoProfile", "-NonInteractive", "-Command", &script])
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .output();
    let text = out
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default();
    start_times(&text, pids)
}

/// Lines of `<pid> <ms>` or `<pid> gone`, in `pids`' order; a pid without one is unknown.
#[cfg(any(windows, test))]
fn start_times(text: &str, pids: &[u32]) -> Vec<Started> {
    let mut found = std::collections::HashMap::new();
    for line in text.lines() {
        let mut parts = line.split_whitespace();
        let (Some(pid), Some(value), None) = (parts.next(), parts.next(), parts.next()) else {
            continue;
        };
        let Ok(pid) = pid.parse::<u32>() else {
            continue;
        };
        let started = match value {
            "gone" => Started::Gone,
            ms => ms.parse().map_or(Started::Unknown, Started::At),
        };
        found.insert(pid, started);
    }
    pids.iter()
        .map(|p| found.remove(p).unwrap_or(Started::Unknown))
        .collect()
}

/// Runs `f` on the host off the main thread, since a request may wait for its time-out.
async fn on_host<R: Runtime, T: Send + 'static>(
    app: AppHandle<R>,
    f: impl FnOnce(&AgentHost) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(move || match app.try_state::<AgentState>() {
        Some(state) => f(state.host()),
        None => Err(STARTING.to_string()),
    })
    .await
    .map_err(|e| e.to_string())?
}

/// `agent_start` with an agent id, off the main thread: a dialog may wait for the owner.
pub(crate) async fn start_with_agent<R: Runtime>(
    app: AppHandle<R>,
    req: StartRequest,
) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let agents = app.try_state::<AgentsState>().ok_or(STARTING)?;
        let state = app.try_state::<AgentState>().ok_or(STARTING)?;
        let consent = NativeConsent::new(app.clone());
        start_request(state.host(), &agents, &consent, req)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn agents_describe<R: Runtime>(app: AppHandle<R>, id: String) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let agents = app.try_state::<AgentsState>().ok_or(STARTING)?;
        let state = app.try_state::<AgentState>().ok_or(STARTING)?;
        let launch = consented_launch(&agents, &NativeConsent::new(app.clone()), &id, true)?;
        let data = app.path().app_data_dir().map_err(|e| e.to_string())?;
        std::fs::create_dir_all(&data).map_err(|e| e.to_string())?;
        state.host().describe_agent(&launch, &data)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn agent_set_agent_mode<R: Runtime>(
    app: AppHandle<R>,
    key: String,
    mode_id: String,
) -> Result<(), String> {
    on_host(app, move |host| host.set_agent_mode(&key, &mode_id)).await
}

#[tauri::command]
pub async fn agent_set_config<R: Runtime>(
    app: AppHandle<R>,
    key: String,
    config_id: String,
    value: Value,
) -> Result<(), String> {
    on_host(app, move |host| host.set_config(&key, &config_id, &value)).await
}

#[tauri::command]
pub async fn agent_authenticate<R: Runtime>(
    app: AppHandle<R>,
    key: String,
    method_id: String,
) -> Result<(), String> {
    on_host(app, move |host| host.authenticate(&key, &method_id)).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resume_ids_follow_the_pattern() {
        assert!(valid_acp_session_id("a.b:c-1_2"));
        assert!(valid_acp_session_id(&format!("a{}", "b".repeat(127))));
        assert!(!valid_acp_session_id(&format!("a{}", "b".repeat(128))));
        for bad in ["", "-x", ".x", "a b", "a/b", "é"] {
            assert!(!valid_acp_session_id(bad), "{bad}");
        }
    }

    #[test]
    fn start_times_follow_the_pids() {
        let text = "12 1700000000123\r\n34 gone\nnoise\n56 x\n";
        assert_eq!(
            start_times(text, &[34, 12, 56, 78]),
            vec![
                Started::Gone,
                Started::At(1_700_000_000_123),
                Started::Unknown,
                Started::Unknown,
            ]
        );
        assert!(start_times("", &[]).is_empty());
    }

    #[test]
    fn elapsed_times_and_stat_lines_are_read() {
        assert_eq!(elapsed_secs("  00:07\n"), Some(7));
        assert_eq!(elapsed_secs("01:02:03"), Some(3723));
        assert_eq!(elapsed_secs("2-00:00:01"), Some(172_801));
        assert_eq!(elapsed_secs("x"), None);
        let stat = "42 (a) b) S 1 42 42 0 -1 0 0 0 0 0 0 0 0 0 20 0 1 0 98765 0 0";
        assert_eq!(proc_start_ticks(stat), Some(98765));
    }
}
