use std::collections::HashMap;
use std::path::{Path, PathBuf};

use peroun_paths::{Env, Os, ShellProgram, user_shell};

fn env_with(os: Os, vars: &[(&str, &str)], path: Vec<PathBuf>) -> Env {
    Env {
        os,
        home: PathBuf::from("/home/fake-user"),
        vars: vars
            .iter()
            .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
            .collect::<HashMap<_, _>>(),
        path,
    }
}

fn shell_for(env: &Env, files: &[PathBuf], executables: &[PathBuf]) -> ShellProgram {
    user_shell(
        env,
        |p: &Path| files.iter().any(|f| f == p),
        |p: &Path| executables.iter().any(|f| f == p),
    )
}

fn program(path: impl Into<PathBuf>, args: &[&str]) -> ShellProgram {
    ShellProgram {
        program: path.into(),
        args: args.iter().map(|a| (*a).to_string()).collect(),
    }
}

#[cfg(unix)]
fn unix_os(name: &str) -> Os {
    if name == "macos" {
        Os::Macos
    } else {
        Os::Linux
    }
}

#[cfg_attr(windows, allow(dead_code))]
fn paths(items: &[&str]) -> Vec<PathBuf> {
    items.iter().map(PathBuf::from).collect()
}

#[cfg(unix)]
#[test]
fn unix_uses_the_shell_variable() {
    let shells = paths(&[
        "/bin/sh",
        "/bin/zsh",
        "/bin/bash",
        "/usr/local/bin/fish",
        "/usr/bin/ksh",
        "/bin/tcsh",
        "/opt/bin/xsh",
    ]);
    for os in ["macos", "linux"] {
        let cases: [(&str, &[&str]); 7] = [
            ("/bin/zsh", &["-l"]),
            ("/usr/local/bin/fish", &["-l"]),
            ("/opt/bin/xsh", &[]),
            ("/bin/bash", &["-l"]),
            ("/usr/bin/ksh", &["-l"]),
            ("/bin/tcsh", &["-l"]),
            ("/bin/sh", &[]),
        ];
        for (shell, args) in cases {
            let env = env_with(unix_os(os), &[("SHELL", shell)], vec![]);
            assert_eq!(
                shell_for(&env, &shells, &shells),
                program(shell, args),
                "SHELL={shell} on {os}"
            );
        }
    }
}

#[cfg(unix)]
#[test]
fn unix_falls_back_to_sh() {
    let sh = program("/bin/sh", &[]);
    let files = paths(&["/bin/sh", "zsh", "/opt/fake/not-exec-zsh"]);
    let executables = paths(&["/bin/sh", "zsh"]);
    for os in ["macos", "linux"] {
        let missing = env_with(unix_os(os), &[], vec![]);
        assert_eq!(
            shell_for(&missing, &files, &executables),
            sh,
            "missing on {os}"
        );

        let relative = env_with(unix_os(os), &[("SHELL", "zsh")], vec![]);
        assert_eq!(
            shell_for(&relative, &files, &executables),
            sh,
            "relative on {os}"
        );

        let not_exec = env_with(unix_os(os), &[("SHELL", "/opt/fake/not-exec-zsh")], vec![]);
        assert_eq!(
            shell_for(&not_exec, &files, &executables),
            sh,
            "not executable on {os}"
        );
    }
}

#[test]
fn windows_prefers_pwsh() {
    let base = std::env::temp_dir().join("peroun-fake-windows");
    let (a, b, c) = (base.join("a"), base.join("b"), base.join("c"));
    let folders = vec![a.clone(), b.clone(), c.clone()];

    let present = vec![
        a.join("powershell.exe"),
        b.join("pwsh.exe"),
        c.join("pwsh.exe"),
    ];
    let env = env_with(Os::Windows, &[], folders.clone());
    assert_eq!(
        shell_for(&env, &present, &present),
        program(b.join("pwsh.exe"), &[])
    );

    let present = vec![b.join("powershell.exe"), c.join("powershell.exe")];
    assert_eq!(
        shell_for(&env, &present, &present),
        program(b.join("powershell.exe"), &[])
    );

    let comspec = base.join("fake-cmd.exe");
    let comspec_text = comspec.to_string_lossy().into_owned();
    let present = vec![comspec.clone()];
    let env = env_with(Os::Windows, &[("COMSPEC", &comspec_text)], folders.clone());
    assert_eq!(shell_for(&env, &present, &present), program(comspec, &[]));

    let default = program(r"C:\Windows\System32\cmd.exe", &[]);
    assert_eq!(shell_for(&env, &[], &[]), default, "COMSPEC names no file");

    let env = env_with(Os::Windows, &[], folders);
    assert_eq!(shell_for(&env, &[], &[]), default, "nothing at all");
}
