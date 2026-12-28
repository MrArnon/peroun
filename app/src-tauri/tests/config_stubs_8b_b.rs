mod config_common;

use std::sync::atomic::Ordering;

use config_common::*;
use peroun_config::hooks::HookShell;
use peroun_lib::config::run::hook_shell;
use peroun_lib::config::samples::{sample_sessions_with, session_sample_with};
use peroun_lib::config::types::{ConfigDeps, NoKeys, Written};
use serde_json::Value;

const NOT_AVAILABLE: &str = "Not available yet";

fn quiet(_: &Written) {}

#[test]
fn lane_b_stubs() {
    let w = World::new();
    #[cfg(unix)]
    {
        use peroun_lib::config::types::TEXT_SHELL_REFUSED;
        for kind in [HookShell::Default, HookShell::Bash] {
            let shell = hook_shell(&w.env, kind).unwrap();
            assert_eq!(shell.program, std::path::PathBuf::from("/bin/sh"));
            assert_eq!(shell.args, vec!["-c".to_string()]);
            assert_eq!(shell.label, "/bin/sh");
        }
        assert_eq!(
            hook_shell(&w.env, HookShell::PowerShell).err(),
            Some(TEXT_SHELL_REFUSED)
        );
    }
    #[cfg(windows)]
    {
        use peroun_lib::config::run::TEXT_NO_WINDOWS_RUN;
        for kind in [HookShell::Default, HookShell::Bash, HookShell::PowerShell] {
            assert_eq!(hook_shell(&w.env, kind).err(), Some(TEXT_NO_WINDOWS_RUN));
        }
    }

    let deps = ConfigDeps {
        env: &w.env,
        known: &w.known,
        state: &w.state,
        viewer: &w.viewer,
        consent: &w.consent,
        live: &[],
        announce: &quiet,
        now_ms: w.now.load(Ordering::SeqCst),
        keys: &NoKeys,
    };
    assert!(
        sample_sessions_with(&deps, "cfg-1/fake-key")
            .unwrap()
            .is_empty()
    );
    let history = |_: &str| -> Result<Vec<Value>, String> { Ok(Vec::new()) };
    assert_eq!(
        session_sample_with(&deps, &history, "cfg-1/fake-key", "k-fake-1").err(),
        Some(NOT_AVAILABLE.to_string())
    );
}
