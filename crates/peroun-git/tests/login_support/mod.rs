// A fake login shell whose PATH alone holds a tool, for a Peroun opened from the Dock or Finder.
#![allow(dead_code)]

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use peroun_paths::{Env, Os};

pub const TOOL: &str = "fake-login-only-tool";
pub const TOOL_SAID: &str = "the login-only tool ran";
pub const PROBE: Duration = Duration::from_secs(10);

const FIND_COMMAND: &str = r#"cmd=""
while [ $# -gt 0 ]; do
  if [ "$1" = "-c" ]; then cmd="$2"; break; fi
  shift
done
[ -n "$cmd" ] || exit 1
"#;

fn script(path: &Path, body: &str) {
    use std::os::unix::fs::PermissionsExt;
    fs::write(path, format!("#!/bin/sh\n{body}")).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

/// The fake login shell, with the tool in a folder only its PATH names.
pub fn login_shell(root: &Path) -> PathBuf {
    let tools = root.join("login-only-tools");
    fs::create_dir_all(&tools).unwrap();
    script(&tools.join(TOOL), &format!("echo '{TOOL_SAID}'\n"));
    let shell = root.join("fake-login-shell");
    script(
        &shell,
        &format!(
            "{FIND_COMMAND}PATH='{}:/usr/bin:/bin'\nexport PATH\nexec /bin/sh -c \"$cmd\"\n",
            tools.display()
        ),
    );
    shell
}

pub fn failing_shell(root: &Path) -> PathBuf {
    let shell = root.join("failing-login-shell");
    script(&shell, "exit 1\n");
    shell
}

/// The environment of a launch from the Dock: the system's minimal PATH and no terminal.
pub fn launch_env(shell: &Path, home: &Path, extra: &[(&str, &str)]) -> Env {
    let mut vars = HashMap::from([("SHELL".to_string(), shell.to_string_lossy().into_owned())]);
    for (k, v) in extra {
        vars.insert((*k).to_string(), (*v).to_string());
    }
    Env {
        os: if cfg!(target_os = "macos") {
            Os::Macos
        } else {
            Os::Linux
        },
        home: home.to_path_buf(),
        vars,
        path: ["/usr/bin", "/bin", "/usr/sbin", "/sbin"]
            .iter()
            .map(PathBuf::from)
            .collect(),
    }
}

/// A pre-commit hook that runs the login-only tool, as a hook manager would.
pub fn tool_hook(repo: &Path) {
    let hooks = repo.join(".git").join("hooks");
    fs::create_dir_all(&hooks).unwrap();
    script(&hooks.join("pre-commit"), &format!("{TOOL}\n"));
}
