use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use peroun_git::EnsureRepo;
use peroun_paths::Env;
use serde::Deserialize;
use serde_json::Value;

use peroun_agents::resolve::{Launch, Resolved, resolve};

use super::answers::ForkAnswer;
use super::connection_start::launch_env;
use super::host::{AgentHost, LiveSession, SidecarSpec, StartRequest, check_agent_start};
use crate::ProfileStore;
use crate::agents::settings::{ensure_consent, login_path, pathext};
use crate::agents::{AgentConsent, AgentsState};
use crate::commands::{temp_roots, usable_repos};
use crate::extensions::Consent;

const UNKNOWN_AGENT: &str = "Unknown agent";
const PROGRAM_NOT_FOUND: &str = "The agent program was not found";

pub const AGENT_NOT_FOUND: &str =
    "The agent CLI was not found; install it and make sure it is on your PATH";

pub fn agent_not_found_in(places: &[String]) -> String {
    format!(
        "The agent CLI was not found. Looked in: {}",
        places.join(", ")
    )
}

/// What the webview sends to start a session. `init_git` can only turn repository creation off.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentStartRequest {
    #[serde(flatten)]
    pub start: StartRequest,
    #[serde(default)]
    pub init_git: bool,
}

const UNIX_SYSTEM: [&str; 10] = [
    "/Applications",
    "/System",
    "/Library",
    "/usr",
    "/etc",
    "/opt",
    "/var",
    "/bin",
    "/sbin",
    "/private",
];
const WINDOWS_SYSTEM_VARS: [&str; 4] =
    ["WINDIR", "ProgramFiles", "ProgramFiles(x86)", "ProgramData"];

/// Folders a session start never turns into a repository.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitInitGuard {
    /// Never initialised, nor any folder above them.
    pub refused: Vec<PathBuf>,
    /// Never initialised, nor any folder above or inside them, unless inside a home folder.
    pub system: Vec<PathBuf>,
    pub homes: Vec<PathBuf>,
}

impl GitInitGuard {
    pub fn for_env(env: &Env) -> GitInitGuard {
        let homes: Vec<PathBuf> = env
            .has_home()
            .then(|| env.home.clone())
            .into_iter()
            .collect();
        let mut refused = temp_roots();
        refused.extend(homes.iter().cloned());
        GitInitGuard {
            refused,
            system: system_folders(env),
            homes,
        }
    }

    pub fn refuses(&self, dir: &str) -> bool {
        usable_repos(&[dir.to_string()], &temp_roots()).is_empty()
            || peroun_git::init_target(Path::new(dir), &self.refused, &self.system, &self.homes)
                .is_none()
    }
}

fn system_folders(env: &Env) -> Vec<PathBuf> {
    if env.os != peroun_paths::Os::Windows {
        return UNIX_SYSTEM.iter().map(PathBuf::from).collect();
    }
    let var = |name: &str| {
        env.vars
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .filter(|(_, v)| !v.is_empty())
            .map(|(_, v)| PathBuf::from(v))
    };
    let mut list: Vec<PathBuf> = WINDOWS_SYSTEM_VARS.iter().filter_map(|n| var(n)).collect();
    list.push(PathBuf::from(r"C:\Windows\Temp"));
    list
}

/// Creates a repository in `cwd` when it has none, returning the chat notice to show, if any.
/// Refused folders get no notice; a git failure gets one with a fixed reason.
pub fn git_init_notice(cwd: &str, init_git: bool) -> Option<String> {
    static GIT: OnceLock<Option<PathBuf>> = OnceLock::new();
    git_init_notice_with(cwd, init_git, || {
        GIT.get_or_init(|| peroun_git::git_program(&Env::current().path))
            .clone()
    })
}

/// [`git_init_notice`] with the git to run found by `find_git`, asked only when git would run.
pub fn git_init_notice_with(
    cwd: &str,
    init_git: bool,
    find_git: impl FnOnce() -> Option<PathBuf>,
) -> Option<String> {
    if !init_git {
        return None;
    }
    let mut guard = GitInitGuard::for_env(&Env::current());
    if let Some(home) = std::env::home_dir() {
        guard.refused.push(home.clone());
        guard.homes.push(home);
    }
    if guard.refuses(cwd) {
        return None;
    }
    let skipped = |reason: &str| {
        Some(format!(
            "Did not create a git repository in {cwd}: {reason}"
        ))
    };
    let Some(git) = find_git() else {
        return skipped(peroun_git::NO_GIT);
    };
    let Some(git) = git.to_str() else {
        return skipped(peroun_git::NO_GIT);
    };
    match peroun_git::ensure_repo_guarded(
        Path::new(cwd),
        &guard.refused,
        &guard.system,
        &guard.homes,
        git,
    ) {
        EnsureRepo::Existing => None,
        EnsureRepo::Skipped(reason) if reason == peroun_git::REFUSED => None,
        EnsureRepo::Created => Some(format!("Created a git repository in {cwd}")),
        EnsureRepo::Skipped(reason) => skipped(&reason),
    }
}

/// Dev path of the compiled sidecar, in the source tree.
pub fn script_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("sidecar")
        .join("dist")
        .join("main.js")
}

/// The sidecar shipped in the app's resources when there is one, else the dev build.
pub fn sidecar_script(resource_dir: Option<&Path>) -> PathBuf {
    resource_dir
        .map(|dir| plain_path(&dir.join("sidecar").join("main.js")))
        .filter(|p| p.is_file())
        .unwrap_or_else(script_path)
}

// Node resolves ES modules poorly from verbatim `\\?\` paths.
fn plain_path(path: &Path) -> PathBuf {
    let text = path.to_string_lossy();
    match text.strip_prefix(r"\\?\") {
        Some(rest) if !rest.starts_with(r"UNC\") => PathBuf::from(rest),
        _ => path.to_path_buf(),
    }
}

/// The agent `id` names, once its program may run: `consent` asks before a first run. `fresh`
/// reads the login shell's PATH again.
pub(crate) fn consented_launch(
    agents: &AgentsState,
    consent: &dyn AgentConsent,
    id: &str,
    fresh: bool,
) -> Result<Launch, String> {
    consented_launch_on(agents, consent, id, &login_path(fresh))
}

/// As [`consented_launch`], the program resolved on `path`.
pub fn consented_launch_on(
    agents: &AgentsState,
    consent: &dyn AgentConsent,
    id: &str,
    path: &OsStr,
) -> Result<Launch, String> {
    let resolved = {
        let settings = agents
            .settings
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        resolve(&settings, id, path, pathext())
    };
    match resolved {
        Resolved::Ready(launch) => Ok(launch),
        Resolved::NeedsConsent(launch) => {
            ensure_consent(agents, &launch, consent)?;
            Ok(launch)
        }
        Resolved::NotFound { hint } if hint.is_empty() => Err(PROGRAM_NOT_FOUND.to_string()),
        Resolved::NotFound { hint } => Err(format!("{PROGRAM_NOT_FOUND}; install it with {hint}")),
        Resolved::Refused { reason } => Err(reason),
        Resolved::Unknown => Err(UNKNOWN_AGENT.to_string()),
    }
}

/// Starts another agent's session: resolves `req.agent_id`, asks before its program first runs,
/// then hands the launch to the host.
pub fn start_request(
    host: &AgentHost,
    agents: &AgentsState,
    consent: &dyn AgentConsent,
    req: StartRequest,
) -> Result<String, String> {
    start_request_in(host, agents, None, consent, req, &login_path(false))
}

/// As [`start_request`], the program resolved on `path` and a connection read from `profiles`.
pub fn start_request_in(
    host: &AgentHost,
    agents: &AgentsState,
    profiles: Option<&ProfileStore>,
    consent: &dyn AgentConsent,
    req: StartRequest,
    path: &OsStr,
) -> Result<String, String> {
    let id = req.agent_id.clone().ok_or(UNKNOWN_AGENT)?;
    check_agent_start(&req)?;
    let env = launch_env(profiles, &req)?;
    let launch = consented_launch_on(agents, consent, &id, path)?;
    host.start_agent_in(req, &launch, env.as_ref())
}

fn sidecar_spec(env: &Env, script: PathBuf) -> SidecarSpec {
    let path = std::env::join_paths(&env.path)
        .map(|p| p.to_string_lossy().into_owned())
        .ok();
    let mut vars = peroun_paths::shell::login_env_for(&env.path).unwrap_or_default();
    // A terminal launch already carries the owner's environment; the profile only fills gaps.
    if peroun_paths::launched_from_terminal(env) {
        vars.retain(|(name, _)| !env.vars.contains_key(name));
    }
    match (path, vars.iter_mut().find(|(k, _)| k == "PATH")) {
        (Some(path), Some(entry)) => entry.1 = path,
        (Some(path), None) => vars.push(("PATH".to_string(), path)),
        (None, _) => vars.retain(|(k, _)| k != "PATH"),
    }
    SidecarSpec {
        node: peroun_paths::find_node(env),
        searched: env.path.clone(),
        script,
        env: vars,
    }
}

pub fn build_host(
    env: &Env,
    script: PathBuf,
    emit: impl Fn(&str, Value) + Send + Sync + 'static,
) -> (AgentHost, Option<PathBuf>) {
    let host = AgentHost::new(sidecar_spec(env, script), emit).with_env(env.clone());
    (host, peroun_paths::find_claude(env))
}

type Built = (AgentHost, Option<PathBuf>);

/// Builds the host on first use, because merging the login shell's PATH can take a moment.
pub struct AgentState {
    make: Mutex<Option<Box<dyn FnOnce() -> Built + Send>>>,
    built: OnceLock<Built>,
    // A Node program chosen before the host was built, taken on its next use.
    next_node: Mutex<Option<PathBuf>>,
}

impl AgentState {
    pub fn new(make: impl FnOnce() -> Built + Send + 'static) -> AgentState {
        AgentState {
            make: Mutex::new(Some(Box::new(make))),
            built: OnceLock::new(),
            next_node: Mutex::new(None),
        }
    }

    fn get(&self) -> &Built {
        let built = self.built.get_or_init(|| {
            let make = self
                .make
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .take();
            make.map_or_else(|| unreachable!("the host is built once"), |f| f())
        });
        // A path kept before the build is refused, and dropped, if a sidecar already runs.
        if let Some(node) = self.next_node_guard().take() {
            built.0.set_node(&node);
        }
        built
    }

    fn next_node_guard(&self) -> std::sync::MutexGuard<'_, Option<PathBuf>> {
        self.next_node
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// The Node program for the next sidecar; false while one runs.
    pub fn set_node(&self, path: &Path) -> bool {
        match self.built.get() {
            Some((host, _)) => host.set_node(path),
            None => {
                *self.next_node_guard() = Some(path.to_path_buf());
                true
            }
        }
    }

    /// Chat turns running now; 0 before the host is built.
    pub fn running_count(&self) -> u32 {
        self.built.get().map_or(0, |b| b.0.running_count())
    }

    /// Starts a session, first creating a repository in its folder when `init_git` allows it.
    pub fn start(
        &self,
        req: StartRequest,
        settings: Option<Value>,
        config_dir: Option<PathBuf>,
        init_git: bool,
    ) -> Result<String, String> {
        if req.agent_id.is_some() {
            return Err(crate::NOT_AVAILABLE.to_string());
        }
        let (host, claude) = self.get();
        let claude = claude.as_deref().ok_or(AGENT_NOT_FOUND)?;
        let cwd = req.cwd.clone();
        host.start_in(req, claude, settings, config_dir, || {
            git_init_notice(&cwd, init_git)
        })
    }

    pub fn host(&self) -> &AgentHost {
        &self.get().0
    }

    pub fn fork(
        &self,
        key: &str,
        uuid: &str,
        rewind: bool,
        consent: &dyn Consent,
        settings: Option<Value>,
        config_dir: Option<PathBuf>,
    ) -> Result<ForkAnswer, String> {
        let (host, claude) = self.get();
        let claude = claude.as_deref().ok_or(AGENT_NOT_FOUND)?;
        host.fork_in(key, uuid, rewind, consent, claude, settings, config_dir)
    }

    pub fn list(&self) -> Vec<LiveSession> {
        self.built.get().map(|b| b.0.list()).unwrap_or_default()
    }

    pub fn history(&self, key: &str) -> Result<Vec<Value>, String> {
        match self.built.get() {
            Some(b) => b.0.page_history(key),
            None => Err(format!("unknown session {key}")),
        }
    }

    pub fn shutdown(&self) {
        if let Some((host, _)) = self.built.get() {
            host.shutdown();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn env(path: Vec<PathBuf>) -> Env {
        Env {
            os: peroun_paths::Os::Linux,
            home: PathBuf::from("/nonexistent-home"),
            vars: HashMap::new(),
            path,
        }
    }

    fn request() -> StartRequest {
        StartRequest {
            cwd: "/tmp".into(),
            resume_id: None,
            permission_mode: None,
            profile_id: None,
            agent_id: None,
        }
    }

    #[test]
    fn spec_records_where_it_looked() {
        let dir = PathBuf::from("/nowhere/bin");
        let spec = sidecar_spec(&env(vec![dir.clone()]), PathBuf::from("main.js"));
        // A runner's own system Node may be found; nothing comes from the empty folder.
        assert!(spec.node.as_ref().is_none_or(|n| !n.starts_with(&dir)));
        assert_eq!(spec.searched, vec![dir.clone()]);
        assert_eq!(
            spec.env,
            vec![("PATH".to_string(), dir.to_string_lossy().into_owned())]
        );
    }

    #[cfg(unix)]
    #[test]
    fn spec_carries_the_login_environment_with_the_merged_path() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let shell = dir.path().join("fake-login-shell");
        let body = "#!/bin/sh\nexec /usr/bin/env -i PATH=/fake/login/bin:/usr/bin:/bin \
FAKE_LOGIN_ONLY=fake-value /bin/sh -c \"$3\"\n";
        std::fs::write(&shell, body).unwrap();
        std::fs::set_permissions(&shell, std::fs::Permissions::from_mode(0o755)).unwrap();
        let mut start = env(vec![PathBuf::from("/fake/app/bin")]);
        start
            .vars
            .insert("SHELL".into(), shell.to_string_lossy().into_owned());
        let (merged, _) = peroun_paths::with_login_shell(start, std::time::Duration::from_secs(5));
        let spec = sidecar_spec(&merged, PathBuf::from("main.js"));
        let get = |name: &str| {
            spec.env
                .iter()
                .find(|(k, _)| k == name)
                .map(|(_, v)| v.as_str())
        };
        assert_eq!(get("FAKE_LOGIN_ONLY"), Some("fake-value"));
        let path = std::env::join_paths(&merged.path).unwrap();
        assert_eq!(get("PATH"), path.to_str());
        assert!(
            path.to_str()
                .unwrap()
                .starts_with("/fake/app/bin:/fake/login/bin")
        );
        assert_eq!(spec.env.iter().filter(|(k, _)| k == "PATH").count(), 1);
    }

    #[cfg(unix)]
    #[test]
    fn a_terminal_launch_keeps_its_own_values() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let shell = dir.path().join("fake-login-shell");
        let body = "#!/bin/sh\nexec /usr/bin/env -i PATH=/fake/login/bin:/usr/bin:/bin \
FAKE_SHARED=fake-profile FAKE_LOGIN_ONLY=fake-value /bin/sh -c \"$3\"\n";
        std::fs::write(&shell, body).unwrap();
        std::fs::set_permissions(&shell, std::fs::Permissions::from_mode(0o755)).unwrap();
        let mut start = env(vec![PathBuf::from("/fake/term/bin")]);
        for (name, value) in [
            ("SHELL", shell.to_string_lossy().into_owned()),
            ("TERM", "xterm-256color".to_string()),
            ("FAKE_SHARED", "fake-terminal".to_string()),
        ] {
            start.vars.insert(name.into(), value);
        }
        let (merged, _) = peroun_paths::with_login_shell(start, std::time::Duration::from_secs(5));
        let spec = sidecar_spec(&merged, PathBuf::from("main.js"));
        let get = |name: &str| {
            spec.env
                .iter()
                .find(|(k, _)| k == name)
                .map(|(_, v)| v.as_str())
        };
        assert_eq!(get("FAKE_SHARED"), None);
        assert_eq!(get("FAKE_LOGIN_ONLY"), Some("fake-value"));
        let path = std::env::join_paths(&merged.path).unwrap();
        assert_eq!(get("PATH"), path.to_str());
    }

    #[test]
    fn script_path_points_at_the_sidecar_build() {
        assert!(script_path().ends_with("sidecar/dist/main.js"));
    }

    #[test]
    fn bundled_sidecar_wins_over_the_dev_build() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(sidecar_script(Some(dir.path())), script_path());
        assert_eq!(sidecar_script(None), script_path());
        let bundled = dir.path().join("sidecar").join("main.js");
        std::fs::create_dir_all(bundled.parent().unwrap()).unwrap();
        std::fs::write(&bundled, "").unwrap();
        assert_eq!(sidecar_script(Some(dir.path())), bundled);
    }

    #[test]
    fn verbatim_prefixes_are_dropped_except_for_shares() {
        assert_eq!(
            plain_path(Path::new(r"\\?\C:\Program Files\Peroun\sidecar\main.js")),
            PathBuf::from(r"C:\Program Files\Peroun\sidecar\main.js")
        );
        let share = Path::new(r"\\?\UNC\host\share\main.js");
        assert_eq!(plain_path(share), share);
        assert_eq!(
            plain_path(Path::new("/opt/main.js")),
            PathBuf::from("/opt/main.js")
        );
    }

    #[test]
    fn start_without_claude_is_a_clear_error() {
        let state =
            AgentState::new(|| build_host(&env(vec![]), PathBuf::from("main.js"), |_, _| {}));
        let err = state.start(request(), None, None, true).unwrap_err();
        assert_eq!(err, AGENT_NOT_FOUND);
        assert!(state.list().is_empty());
        assert!(state.host().list().is_empty());
        state.shutdown();
    }

    #[test]
    fn shutdown_before_first_use_is_harmless() {
        let state =
            AgentState::new(|| build_host(&env(vec![]), PathBuf::from("main.js"), |_, _| {}));
        state.shutdown();
        assert!(state.list().is_empty());
    }
}

#[cfg(test)]
mod state_tests {
    use super::*;
    use crate::extensions::ConsentRequest;

    struct Refuse;

    impl Consent for Refuse {
        fn confirm(&self, _: &ConsentRequest) -> bool {
            false
        }
    }

    const UUID: &str = "0f8e3a52-1c2d-4b6e-9a7f-0123456789ab";

    fn idle_host() -> AgentHost {
        let spec = SidecarSpec {
            node: None,
            searched: Vec::new(),
            script: PathBuf::from("no-sidecar.mjs"),
            env: Vec::new(),
        };
        AgentHost::new(spec, |_, _| {})
    }

    #[test]
    fn history_before_the_host_is_built_knows_no_session() {
        let state = AgentState::new(|| unreachable!("history must not build the host"));
        assert_eq!(state.history("s-1").unwrap_err(), "unknown session s-1");
        assert!(state.list().is_empty());
    }

    #[test]
    fn forking_needs_the_agent_cli() {
        let state = AgentState::new(|| (idle_host(), None));
        let err = state
            .fork("s-1", UUID, false, &Refuse, None, None)
            .unwrap_err();
        assert_eq!(err, AGENT_NOT_FOUND);
        assert_eq!(state.history("s-1").unwrap_err(), "unknown session s-1");
    }

    struct NeverAsked;

    impl AgentConsent for NeverAsked {
        fn ask_start(&self, _: &str, _: &Path, _: &Path) -> bool {
            panic!("consent was asked for a start that is refused")
        }
        fn ask_add(&self, _: &str, _: bool, _: bool) -> bool {
            false
        }
        fn pick_program(&self) -> Option<PathBuf> {
            None
        }
    }

    #[test]
    fn refused_starts_ask_no_consent() {
        let dir = tempfile::tempdir().unwrap();
        let settings = peroun_agents::settings::AgentSettings {
            custom: vec![peroun_agents::settings::CustomAgent {
                id: "custom-1".to_string(),
                name: "Fake agent".to_string(),
                program: std::env::current_exe().unwrap(),
                args: Vec::new(),
            }],
            next_custom: 1,
            ..Default::default()
        };
        let agents = AgentsState {
            folder: dir.path().to_path_buf(),
            settings: Mutex::new(settings),
            notice: Mutex::new(None),
        };
        let work = dir.path().to_string_lossy().into_owned();
        let missing = dir.path().join("missing").to_string_lossy().into_owned();
        let host = idle_host();
        for (cwd, resume) in [
            ("//host/x", None),
            (work.as_str(), Some("-x")),
            (&missing, None),
        ] {
            let req = StartRequest {
                cwd: cwd.to_string(),
                resume_id: resume.map(str::to_string),
                permission_mode: None,
                profile_id: None,
                agent_id: Some("custom-1".to_string()),
            };
            assert!(
                start_request(&host, &agents, &NeverAsked, req).is_err(),
                "{cwd}"
            );
        }
        assert!(host.list().is_empty());
    }

    #[test]
    fn forking_an_unknown_session_is_refused() {
        let state = AgentState::new(|| (idle_host(), Some(PathBuf::from("/fake/bin/agent"))));
        let err = state
            .fork("s-9", UUID, true, &Refuse, None, None)
            .unwrap_err();
        assert_eq!(err, "unknown session s-9");
        assert!(state.host().list().is_empty());
    }
}
