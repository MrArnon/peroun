//! Test-runs of a hook command.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::{Arc, Mutex, MutexGuard, TryLockError};
use std::time::{Duration, Instant};

use peroun_cli::mcp::{is_secret_name, is_secret_value};
use peroun_config::Level;
use peroun_config::hooks::HookShell;
use peroun_config::limits::{MAX_DESCRIPTION_CHARS, MAX_SAMPLE_BYTES};
use peroun_config::mask::{MASK, mask_words};
use peroun_paths::{AGENT_ENV_PREFIX, Env, NESTED_SESSION_VARS, SIDECAR_LOADER_VARS};
use serde_json::Value;

use super::confirm::{confirm_fits, run_text};
use super::hooks::{SCRATCH, is_off, live_hook, split};
use super::types::{
    ConfigDeps, HookRun, MAX_RUN_OUTPUT_BYTES, MAX_RUN_SECS, MIN_MASKED_VALUE_CHARS, RUN_DROP_VARS,
    RUN_KILL_GRACE, RunOutcome, TEXT_CONFIRM_TOO_LONG, TEXT_HOOK_CHANGED, TEXT_NO_SHELL,
    TEXT_NOT_RUNNABLE, TEXT_RUN_BUSY,
};
use crate::profiles::{CREDENTIAL_ENV, ENDPOINT_ENV, PROVIDER_SWITCHES};

const TEXT_SAMPLE_OBJECT: &str = "The sample input must be a JSON object";
const TEXT_NOT_STARTED: &str = "The test run could not start";
const POLL: Duration = Duration::from_millis(10);
const LEFTOVER_AGE: Duration = Duration::from_secs(3_600);
const SCRATCH_PREFIX: &str = "hook-run-";
const TRANSCRIPT: &str = "transcript.jsonl";

/// The shell the agent runs hooks with; the command goes last. `label` is its short name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shell {
    pub program: PathBuf,
    pub args: Vec<String>,
    pub label: String,
}

const PS_ARGS: [&str; 5] = [
    "-NoProfile",
    "-NonInteractive",
    "-ExecutionPolicy",
    "Bypass",
    "-Command",
];
// The agent's own suffix, so an `exit 2` blocks as it does in a session.
const PS_SUFFIX: &str = "\n; if (-not $?) { if ($LASTEXITCODE -eq 2) { exit 2 } }";

fn powershell(program: PathBuf) -> Shell {
    let label = program
        .file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    Shell {
        program,
        args: PS_ARGS.iter().map(|a| (*a).to_string()).collect(),
        label,
    }
}

fn path_of(env: &Env) -> std::ffi::OsString {
    std::env::join_paths(&env.path).unwrap_or_default()
}

#[cfg(windows)]
fn var<'a>(env: &'a Env, name: &str) -> Option<&'a str> {
    env.vars
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case(name))
        .map(|(_, v)| v.as_str())
}

#[cfg(windows)]
fn under(env: &Env, folder: &str, rest: &str) -> Option<PathBuf> {
    let base = PathBuf::from(var(env, folder)?);
    let file = base.join(rest);
    (base.is_absolute() && file.is_file()).then_some(file)
}

#[cfg(windows)]
fn on_path(env: &Env, name: &str) -> Option<PathBuf> {
    peroun_paths::find_program_as(&[name], &path_of(env), &[".exe".to_string()])
}

#[cfg(windows)]
fn git_bash(env: &Env) -> Option<PathBuf> {
    var(env, "CLAUDE_CODE_GIT_BASH_PATH")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute() && p.is_file())
        .or_else(|| {
            let git = on_path(env, "git")?;
            let bash = git.parent()?.parent()?.join("bin").join("bash.exe");
            bash.is_file().then_some(bash)
        })
        .or_else(|| under(env, "ProgramFiles", r"Git\bin\bash.exe"))
        .or_else(|| under(env, "ProgramFiles(x86)", r"Git\bin\bash.exe"))
}

#[cfg(windows)]
fn windows_shell(env: &Env, kind: HookShell) -> Result<Shell, &'static str> {
    if kind != HookShell::PowerShell
        && let Some(program) = git_bash(env)
    {
        return Ok(Shell {
            program,
            args: vec!["-c".to_string()],
            label: "bash.exe".to_string(),
        });
    }
    if kind == HookShell::Bash {
        return Err(TEXT_NO_SHELL);
    }
    on_path(env, "pwsh")
        .or_else(|| under(env, "ProgramFiles", r"PowerShell\7\pwsh.exe"))
        .or_else(|| under(env, "ProgramFiles", r"PowerShell\7-preview\pwsh.exe"))
        .or_else(|| {
            under(
                env,
                "SystemRoot",
                r"System32\WindowsPowerShell\v1.0\powershell.exe",
            )
        })
        .map(powershell)
        .ok_or(TEXT_NO_SHELL)
}

pub fn hook_shell(env: &Env, kind: HookShell) -> Result<Shell, &'static str> {
    #[cfg(windows)]
    {
        windows_shell(env, kind)
    }
    #[cfg(not(windows))]
    {
        if kind == HookShell::PowerShell {
            return peroun_paths::find_program(&["pwsh", "powershell"], &path_of(env), None)
                .map(powershell)
                .ok_or(TEXT_NO_SHELL);
        }
        let program = PathBuf::from("/bin/sh");
        if !program.is_file() {
            return Err(TEXT_NO_SHELL);
        }
        Ok(Shell {
            program,
            args: vec!["-c".to_string()],
            label: "/bin/sh".to_string(),
        })
    }
}

fn dropped(name: &str, value: &str) -> bool {
    let listed = |list: &[&str]| list.iter().any(|n| n.eq_ignore_ascii_case(name));
    let upper = name.to_ascii_uppercase();
    listed(&NESTED_SESSION_VARS)
        || listed(&SIDECAR_LOADER_VARS)
        || upper.starts_with(AGENT_ENV_PREFIX)
        || listed(&CREDENTIAL_ENV)
        || listed(&PROVIDER_SWITCHES)
        || listed(&ENDPOINT_ENV)
        || RUN_DROP_VARS.iter().any(|d| match d.starts_with('_') {
            true => upper.ends_with(d),
            false => d.eq_ignore_ascii_case(name),
        })
        || is_secret_name(name)
        || is_secret_value(value)
}

/// The child's whole environment, from `source`.
pub fn run_vars(source: &[(String, String)]) -> Vec<(String, String)> {
    source
        .iter()
        .filter(|(name, value)| {
            ["HOME", "PATH"]
                .iter()
                .any(|k| k.eq_ignore_ascii_case(name))
                || !dropped(name, value)
        })
        .cloned()
        .collect()
}

pub struct RunInput<'a> {
    pub command: &'a str,
    pub event: &'a str,
    pub sample: &'a str,
    pub vars: Vec<(String, String)>,
    /// Values masked in the outputs.
    pub mask: Vec<String>,
    pub shell: &'a Shell,
    pub temp: &'a Path,
    pub limit: Duration,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn random_hex() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let seed = format!(
        "{nanos}-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    );
    peroun_edit::text::hash_hex(seed.as_bytes())[..16].to_string()
}

// Folders an earlier run could not remove, once they are an hour old.
fn remove_leftovers(temp: &Path) {
    let Ok(entries) = std::fs::read_dir(temp) else {
        return;
    };
    for entry in entries.filter_map(Result::ok) {
        let named = entry
            .file_name()
            .to_string_lossy()
            .starts_with(SCRATCH_PREFIX);
        let old = std::fs::symlink_metadata(entry.path()).is_ok_and(|m| {
            m.is_dir()
                && m.modified()
                    .ok()
                    .and_then(|t| t.elapsed().ok())
                    .is_some_and(|age| age > LEFTOVER_AGE)
        });
        if named && old {
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
}

fn scratch(temp: &Path) -> Result<PathBuf, String> {
    for _ in 0..8 {
        let dir = temp.join(format!("{SCRATCH_PREFIX}{}", random_hex()));
        let builder = std::fs::DirBuilder::new();
        #[cfg(unix)]
        let builder = {
            use std::os::unix::fs::DirBuilderExt;
            let mut builder = builder;
            builder.mode(0o700);
            builder
        };
        match builder.create(&dir) {
            Ok(()) => {
                let made = std::fs::File::create(dir.join(TRANSCRIPT))
                    .and_then(|_| std::fs::canonicalize(&dir))
                    // A shell cannot start in a `\\?\` folder on Windows.
                    .map(|d| peroun_agents::custom::plain_form(&d).to_path_buf());
                if made.is_err() {
                    let _ = std::fs::remove_dir_all(&dir);
                }
                return made.map_err(|_| TEXT_NOT_STARTED.to_string());
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(_) => break,
        }
    }
    Err(TEXT_NOT_STARTED.to_string())
}

/// The sample with its `cwd` and `transcript_path` placed in the scratch folder.
fn placed(sample: &str, dir: &str) -> String {
    let Ok(Value::Object(mut map)) = serde_json::from_str::<Value>(sample) else {
        return sample.to_string();
    };
    for key in ["cwd", "transcript_path"] {
        if let Some(Value::String(s)) = map.get_mut(key)
            && let Some(rest) = s.strip_prefix(SCRATCH)
        {
            *s = format!("{dir}{rest}");
        }
    }
    Value::Object(map).to_string()
}

#[derive(Default)]
struct Captured {
    kept: Vec<u8>,
    cut: u64,
    done: bool,
}

// Reads to the end, keeping the first bytes and counting the rest, so the child never blocks.
fn reader(mut from: impl Read + Send + 'static) -> Result<Arc<Mutex<Captured>>, String> {
    let out = Arc::new(Mutex::new(Captured::default()));
    let shared = Arc::clone(&out);
    std::thread::Builder::new()
        .name("hook-run-output".to_string())
        .spawn(move || {
            let mut buf = [0u8; 8192];
            loop {
                match from.read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) => {
                        let mut c = lock(&shared);
                        let take = n.min(MAX_RUN_OUTPUT_BYTES.saturating_sub(c.kept.len()));
                        c.kept.extend_from_slice(&buf[..take]);
                        c.cut += u64::try_from(n - take).unwrap_or(u64::MAX);
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
                    Err(_) => break,
                }
            }
            lock(&shared).done = true;
        })
        .map_err(|_| TEXT_NOT_STARTED.to_string())?;
    Ok(out)
}

// What ends the shell's tree: its process group on Unix, a job object on Windows.
#[derive(Default)]
struct Group {
    #[cfg(windows)]
    job: Option<peroun_winproc::Job>,
}

// Without a job, `kill_tree` alone ends the tree at the limit.
#[cfg(windows)]
fn group(child: &Child) -> Group {
    let job = peroun_winproc::Job::kill_on_close()
        .and_then(|job| job.assign(child.id()).map(|()| job))
        .ok();
    Group { job }
}

#[cfg(unix)]
fn group(_child: &Child) -> Group {
    Group::default()
}

// The group gets a terminate, then a kill once the grace has passed.
#[cfg(unix)]
fn stop(child: &mut Child, _group: &Group) -> Option<ExitStatus> {
    use nix::sys::signal::{Signal, killpg};
    use nix::unistd::Pid;
    let group = i32::try_from(child.id()).ok().map(Pid::from_raw);
    if let Some(g) = group {
        let _ = killpg(g, Signal::SIGTERM);
    }
    let start = Instant::now();
    while start.elapsed() < RUN_KILL_GRACE && !matches!(child.try_wait(), Ok(Some(_))) {
        std::thread::sleep(POLL);
    }
    if let Some(g) = group {
        let _ = killpg(g, Signal::SIGKILL);
    }
    child.wait().ok()
}

// What the shell left running in its group ends with it.
#[cfg(unix)]
fn end_group(id: u32, _group: &Group) {
    use nix::sys::signal::{Signal, killpg};
    use nix::unistd::Pid;
    let Some(group) = i32::try_from(id).ok().map(Pid::from_raw) else {
        return;
    };
    if killpg(group, Signal::SIGTERM).is_err() {
        return;
    }
    let start = Instant::now();
    while start.elapsed() < RUN_KILL_GRACE && killpg(group, None).is_ok() {
        std::thread::sleep(POLL);
    }
    let _ = killpg(group, Signal::SIGKILL);
}

// The job's processes end asynchronously; one still holding the scratch folder keeps it.
#[cfg(windows)]
fn end_group(_id: u32, group: &Group) {
    let Some(job) = &group.job else {
        return;
    };
    if job.terminate().is_err() {
        return;
    }
    let start = Instant::now();
    while start.elapsed() < RUN_KILL_GRACE && job.process_ids().is_ok_and(|ids| !ids.is_empty()) {
        std::thread::sleep(POLL);
    }
}

#[cfg(windows)]
fn stop(child: &mut Child, group: &Group) -> Option<ExitStatus> {
    end_group(child.id(), group);
    crate::guard::kill_tree(child.id());
    child.wait().ok()
}

/// Decoded, without ANSI sequences or control characters other than tab and newline.
fn cleaned(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' {
            match chars.next() {
                Some('[') => {
                    for n in chars.by_ref() {
                        if ('\u{40}'..='\u{7e}').contains(&n) {
                            break;
                        }
                    }
                }
                Some(']') => {
                    while let Some(n) = chars.next() {
                        if n == '\u{7}' {
                            break;
                        }
                        if n == '\u{1b}' {
                            chars.next_if_eq(&'\\');
                            break;
                        }
                    }
                }
                _ => {}
            }
            continue;
        }
        if c == '\t' || c == '\n' || !c.is_control() {
            out.push(c);
        }
    }
    out
}

/// The values the outputs must not show, longest first.
fn mask_values(values: &[String]) -> Vec<String> {
    let mut kept: Vec<String> = values
        .iter()
        .filter(|v| v.chars().count() >= MIN_MASKED_VALUE_CHARS)
        .cloned()
        .collect();
    kept.sort_by_key(|v| std::cmp::Reverse(v.len()));
    kept.dedup();
    kept
}

fn masked(text: &str, values: &[String]) -> String {
    let mut out = text.to_string();
    for value in values {
        out = out.replace(value.as_str(), MASK);
    }
    mask_words(&out)
}

// Output that was cut may end inside a value, so a tail that begins one is masked too.
fn masked_cut(text: &str, values: &[String], cut: bool) -> String {
    let mut out = masked(text, values);
    if !cut {
        return out;
    }
    let tail = values
        .iter()
        .filter_map(|v| {
            (1..v.len())
                .rev()
                .filter(|&k| v.is_char_boundary(k))
                .find(|&k| out.ends_with(&v[..k]))
        })
        .max();
    if let Some(k) = tail {
        out.truncate(out.len() - k);
        out.push_str(MASK);
    }
    out
}

fn outcome(code: Option<i32>, timed_out: bool, event: &str, stdout: &str) -> RunOutcome {
    match code {
        _ if timed_out => RunOutcome::Error,
        Some(0) => {
            let joins = matches!(event, "UserPromptSubmit" | "SessionStart");
            let text = stdout.trim();
            match joins && !text.is_empty() && serde_json::from_str::<Value>(text).is_err() {
                true => RunOutcome::Context,
                false => RunOutcome::Continues,
            }
        }
        Some(2) => RunOutcome::Blocks,
        _ => RunOutcome::Error,
    }
}

/// What JSON output asks of the agent, one `key: value` line each.
fn decision(stdout: &str, values: &[String]) -> Option<String> {
    let Ok(Value::Object(map)) = serde_json::from_str::<Value>(stdout.trim()) else {
        return None;
    };
    let shown = |v: &Value| match v {
        Value::String(s) => s.clone(),
        other => other.to_string(),
    };
    let mut lines: Vec<String> = ["decision", "continue", "stopReason", "reason"]
        .iter()
        .filter_map(|key| map.get(*key).map(|v| format!("{key}: {}", shown(v))))
        .collect();
    if let Some(Value::Object(specific)) = map.get("hookSpecificOutput") {
        lines.extend(specific.iter().map(|(k, v)| format!("{k}: {}", shown(v))));
    }
    if lines.is_empty() {
        return None;
    }
    let text = masked(&cleaned(&lines.join("\n")), values);
    Some(text.chars().take(MAX_DESCRIPTION_CHARS).collect())
}

fn spawn(input: &RunInput<'_>, dir: &Path) -> Result<Child, String> {
    let mut command = Command::new(&input.shell.program);
    let line = if input.shell.args == PS_ARGS {
        format!("{}{PS_SUFFIX}", input.command)
    } else {
        input.command.to_string()
    };
    command
        .args(&input.shell.args)
        .arg(line)
        .current_dir(dir)
        .env_clear()
        .envs(input.vars.iter().map(|(k, v)| (k, v)))
        .env("CLAUDE_PROJECT_DIR", dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000);
    }
    command.spawn().map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => TEXT_NO_SHELL.to_string(),
        _ => TEXT_NOT_STARTED.to_string(),
    })
}

pub fn run_with(input: RunInput<'_>) -> Result<HookRun, String> {
    remove_leftovers(input.temp);
    let dir = scratch(input.temp)?;
    let ran = run_in(&input, &dir);
    let _ = std::fs::remove_dir_all(&dir);
    ran
}

fn run_in(input: &RunInput<'_>, dir: &Path) -> Result<HookRun, String> {
    let sample = placed(input.sample, &dir.to_string_lossy());
    let start = Instant::now();
    let mut child = spawn(input, dir)?;
    let group = group(&child);
    let (stdin, stdout, stderr) = (child.stdin.take(), child.stdout.take(), child.stderr.take());
    let readers = match (stdout.map(reader), stderr.map(reader)) {
        (Some(Ok(out)), Some(Ok(err))) => (out, err),
        _ => {
            let _ = stop(&mut child, &group);
            return Err(TEXT_NOT_STARTED.to_string());
        }
    };
    if let Some(mut stdin) = stdin {
        // A child that never reads its input must not hold the run.
        let _ = std::thread::Builder::new()
            .name("hook-run-input".to_string())
            .spawn(move || {
                let _ = stdin.write_all(sample.as_bytes());
            });
    }
    let mut timed_out = false;
    let mut exited = false;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                exited = true;
                break Some(status);
            }
            Ok(None) if start.elapsed() >= input.limit => {
                timed_out = true;
                break stop(&mut child, &group);
            }
            Ok(None) => std::thread::sleep(POLL),
            Err(_) => break stop(&mut child, &group),
        }
    };
    let ms = u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX);
    if exited {
        end_group(child.id(), &group);
    }
    let drained = Instant::now();
    let done = || lock(&readers.0).done && lock(&readers.1).done;
    while !done() && drained.elapsed() < RUN_KILL_GRACE {
        std::thread::sleep(POLL);
    }
    let still_open = !done();
    let code = status.and_then(|s| s.code()).filter(|_| !timed_out);
    let values = mask_values(&input.mask);
    let take = |c: &Arc<Mutex<Captured>>| {
        let c = lock(c);
        (cleaned(&String::from_utf8_lossy(&c.kept)), c.cut)
    };
    let (out, stdout_cut) = take(&readers.0);
    let (err, stderr_cut) = take(&readers.1);
    Ok(HookRun {
        code,
        timed_out,
        ms,
        outcome: outcome(code, timed_out, input.event, &out),
        decision: decision(&out, &values),
        stdout: masked_cut(&out, &values, stdout_cut > 0 || still_open),
        stderr: masked_cut(&err, &values, stderr_cut > 0 || still_open),
        stdout_cut,
        stderr_cut,
        still_open,
        shell: Some(input.shell.label.clone()),
    })
}

/// `None` when the owner cancelled the confirmation.
pub fn hook_run_with(
    deps: &ConfigDeps<'_>,
    temp: &Path,
    hook_id: &str,
    sample: &str,
) -> Result<Option<HookRun>, String> {
    let (entry, rest) = split(deps, hook_id)?;
    if entry.level == Level::Managed || is_off(rest) {
        return Err(TEXT_NOT_RUNNABLE.to_string());
    }
    let (hook, _, _) = live_hook(&entry, rest)?;
    let kind = hook.run_shell()?;
    let command = hook.command.clone().ok_or(TEXT_HOOK_CHANGED)?;
    let shell = hook_shell(deps.env, kind);
    let program = shell
        .as_ref()
        .map(|s| s.program.to_string_lossy().into_owned())
        .unwrap_or_default();
    if !confirm_fits(&run_text(&command, &program)) {
        return Err(TEXT_CONFIRM_TOO_LONG.to_string());
    }
    if sample.len() > MAX_SAMPLE_BYTES {
        return Err(format!(
            "The sample input is at most {MAX_SAMPLE_BYTES} bytes"
        ));
    }
    if !matches!(serde_json::from_str::<Value>(sample), Ok(Value::Object(_))) {
        return Err(TEXT_SAMPLE_OBJECT.to_string());
    }
    let _running = match deps.state.running.try_lock() {
        Ok(guard) => guard,
        Err(TryLockError::Poisoned(p)) => p.into_inner(),
        Err(TryLockError::WouldBlock) => return Err(TEXT_RUN_BUSY.to_string()),
    };
    let shell = shell?;
    if !deps.consent.confirm_run(&command, &program) {
        return Ok(None);
    }
    let source: Vec<(String, String)> = deps
        .env
        .vars
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    let secs = hook
        .timeout
        .map_or(MAX_RUN_SECS, |t| u64::from(t).min(MAX_RUN_SECS));
    let input = RunInput {
        command: &command,
        event: &hook.event,
        sample,
        vars: run_vars(&source),
        mask: source.into_iter().map(|(_, v)| v).collect(),
        shell: &shell,
        temp,
        limit: Duration::from_secs(secs),
    };
    run_with(input).map(Some)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cut_output_masks_a_split_value() {
        let values = mask_values(&["fake-secret-value-0001".to_string()]);
        assert_eq!(
            masked_cut("out: fake-sec", &values, true),
            format!("out: {MASK}")
        );
        assert_eq!(masked_cut("out: fake-sec", &values, false), "out: fake-sec");
        assert_eq!(masked_cut("out: plain", &values, true), "out: plain");
    }

    #[cfg(unix)]
    #[test]
    fn the_group_ends_with_the_shell() {
        let temp = tempfile::tempdir().unwrap();
        let shell = Shell {
            program: PathBuf::from("/bin/sh"),
            args: vec!["-c".to_string()],
            label: "/bin/sh".to_string(),
        };
        let start = Instant::now();
        let run = run_with(RunInput {
            command: "sleep 30 & echo $! > ../left.pid; echo started",
            event: "Stop",
            sample: "{}",
            vars: vec![("PATH".to_string(), "/usr/bin:/bin".to_string())],
            mask: Vec::new(),
            shell: &shell,
            temp: temp.path(),
            limit: Duration::from_secs(20),
        })
        .unwrap();
        assert!(
            start.elapsed() < Duration::from_secs(5),
            "{:?}",
            start.elapsed()
        );
        assert!(!run.still_open && !run.timed_out);
        assert!(run.stdout.contains("started"));
        let pid: i32 = std::fs::read_to_string(temp.path().join("left.pid"))
            .unwrap()
            .trim()
            .parse()
            .unwrap();
        let pid = nix::unistd::Pid::from_raw(pid);
        let gone = Instant::now();
        while nix::sys::signal::kill(pid, None).is_ok() && gone.elapsed() < Duration::from_secs(5) {
            std::thread::sleep(POLL);
        }
        assert!(
            nix::sys::signal::kill(pid, None).is_err(),
            "the background child still runs"
        );
    }
}
