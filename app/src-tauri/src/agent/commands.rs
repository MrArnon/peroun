use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use peroun_git::EnsureRepo;
use peroun_paths::Env;
use serde::Deserialize;
use serde_json::Value;

use super::host::{AgentHost, LiveSession, SidecarSpec, StartRequest};
use crate::commands::{temp_roots, usable_repos};

/// What the webview sends to start a session. `init_git` can only turn repository creation off.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentStartRequest {
    #[serde(flatten)]
    pub start: StartRequest,
    #[serde(default)]
    pub init_git: bool,
}

fn refused_folders() -> Vec<PathBuf> {
    let mut refused = temp_roots();
    let env = Env::current();
    if env.has_home() {
        refused.push(env.home);
    }
    refused.extend(std::env::home_dir());
    refused
}

/// Creates a repository in `cwd` when it has none, returning the chat notice to show, if any.
pub fn git_init_notice(cwd: &str, init_git: bool) -> Option<String> {
    if !init_git {
        return None;
    }
    let result = if usable_repos(&[cwd.to_string()], &temp_roots()).is_empty() {
        EnsureRepo::Skipped("this folder is excluded".to_string())
    } else {
        peroun_git::ensure_repo(Path::new(cwd), &refused_folders())
    };
    match result {
        EnsureRepo::Existing => None,
        EnsureRepo::Created => Some(format!("Created a git repository in {cwd}")),
        EnsureRepo::Skipped(reason) => Some(format!(
            "Did not create a git repository in {cwd}: {reason}"
        )),
    }
}

/// Dev path of the compiled sidecar; a bundled build supplies its own.
pub fn script_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("sidecar")
        .join("dist")
        .join("main.js")
}

fn sidecar_spec(env: &Env, script: PathBuf) -> SidecarSpec {
    SidecarSpec {
        node: peroun_paths::find_node(env),
        searched: env.path.clone(),
        script,
        env: std::env::join_paths(&env.path)
            .map(|p| vec![("PATH".to_string(), p.to_string_lossy().into_owned())])
            .unwrap_or_default(),
    }
}

pub fn build_host(
    env: &Env,
    script: PathBuf,
    emit: impl Fn(&str, Value) + Send + Sync + 'static,
) -> (AgentHost, Option<PathBuf>) {
    let host = AgentHost::new(sidecar_spec(env, script), emit);
    (host, peroun_paths::find_claude(env))
}

type Built = (AgentHost, Option<PathBuf>);

/// Builds the host on first use, because merging the login shell's PATH can take a moment.
pub struct AgentState {
    make: Mutex<Option<Box<dyn FnOnce() -> Built + Send>>>,
    built: OnceLock<Built>,
}

impl AgentState {
    pub fn new(make: impl FnOnce() -> Built + Send + 'static) -> AgentState {
        AgentState {
            make: Mutex::new(Some(Box::new(make))),
            built: OnceLock::new(),
        }
    }

    fn get(&self) -> &Built {
        self.built.get_or_init(|| {
            let make = self
                .make
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .take();
            make.map_or_else(|| unreachable!("the host is built once"), |f| f())
        })
    }

    /// Starts a session, first creating a repository in its folder when `init_git` allows it.
    pub fn start(
        &self,
        req: StartRequest,
        settings: Option<Value>,
        init_git: bool,
    ) -> Result<String, String> {
        let (host, claude) = self.get();
        let claude = claude
            .as_deref()
            .ok_or("Claude Code not found; install it and make sure it is on your PATH")?;
        let cwd = req.cwd.clone();
        host.start_with(req, claude, settings, || git_init_notice(&cwd, init_git))
    }

    pub fn host(&self) -> &AgentHost {
        &self.get().0
    }

    pub fn list(&self) -> Vec<LiveSession> {
        self.built.get().map(|b| b.0.list()).unwrap_or_default()
    }

    pub fn history(&self, key: &str) -> Result<Vec<Value>, String> {
        match self.built.get() {
            Some(b) => b.0.history(key),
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
        }
    }

    #[test]
    fn spec_records_where_it_looked() {
        let dir = PathBuf::from("/nowhere/bin");
        let spec = sidecar_spec(&env(vec![dir.clone()]), PathBuf::from("main.js"));
        assert_eq!(spec.node, None);
        assert_eq!(spec.searched, vec![dir.clone()]);
        assert_eq!(
            spec.env,
            vec![("PATH".to_string(), dir.to_string_lossy().into_owned())]
        );
    }

    #[test]
    fn script_path_points_at_the_sidecar_build() {
        assert!(script_path().ends_with("sidecar/dist/main.js"));
    }

    #[test]
    fn start_without_claude_is_a_clear_error() {
        let state =
            AgentState::new(|| build_host(&env(vec![]), PathBuf::from("main.js"), |_, _| {}));
        let err = state.start(request(), None, true).unwrap_err();
        assert!(err.contains("Claude Code not found"), "{err}");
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
