use std::path::PathBuf;

use peroun_lib::{Quoting, Runs, quoting_for};
use peroun_paths::Os;

const UNIX: [Os; 2] = [Os::Macos, Os::Linux];

const AGENT_UNIX: &str = "/home/fake/.local/bin/claude";
const AGENT_WINDOWS: &str = "C:/Users/fake/.local/bin/claude.exe";

fn word(q: Quoting) -> String {
    format!("{q:?}").to_lowercase()
}

fn quoting(program: &str, os: Os, runs: Runs) -> String {
    word(quoting_for(&PathBuf::from(program), os, runs))
}

fn shell(program: &str, os: Os) -> String {
    quoting(program, os, Runs::Shell)
}

fn agent(program: &str, os: Os) -> String {
    quoting(program, os, Runs::Agent)
}

#[test]
fn the_core_reports_the_quoting() {
    let unix_cases = [
        ("/bin/sh", "posix"),
        ("/bin/bash", "posix"),
        ("/usr/local/bin/bash", "posix"),
        ("/bin/zsh", "posix"),
        ("/opt/homebrew/bin/zsh", "posix"),
        ("/bin/dash", "posix"),
        ("/bin/ksh", "posix"),
        ("/usr/bin/mksh", "posix"),
        ("/bin/ash", "posix"),
        ("/opt/homebrew/bin/fish", "fish"),
        ("/usr/bin/fish", "fish"),
        ("/usr/local/bin/pwsh", "powershell"),
        ("/opt/fake/powershell", "powershell"),
        ("/bin/tcsh", "plain"),
        ("/bin/csh", "plain"),
        ("/home/fake/.cargo/bin/nu", "plain"),
        ("/fake/bin/xonsh", "plain"),
        (AGENT_UNIX, "plain"),
    ];
    for os in UNIX {
        for (program, want) in unix_cases {
            assert_eq!(shell(program, os), want, "{program} on {os:?}");
        }
    }

    let windows_cases = [
        ("C:/Program Files/PowerShell/7/pwsh.exe", "powershell"),
        (
            "C:/Windows/System32/WindowsPowerShell/v1.0/powershell.exe",
            "powershell",
        ),
        ("C:/Windows/System32/cmd.exe", "cmd"),
        ("C:/Program Files/Git/bin/bash.exe", "plain"),
        ("C:/Windows/System32/wsl.exe", "plain"),
        (AGENT_WINDOWS, "plain"),
    ];
    for (program, want) in windows_cases {
        assert_eq!(shell(program, Os::Windows), want, "{program} on Windows");
    }

    for os in UNIX {
        for program in [
            AGENT_UNIX,
            "/bin/zsh",
            "/bin/sh",
            "/opt/homebrew/bin/fish",
            "/usr/local/bin/pwsh",
            "/bin/tcsh",
        ] {
            assert_eq!(agent(program, os), "posix", "agent {program} on {os:?}");
        }
    }
    for program in [
        AGENT_WINDOWS,
        "C:/Program Files/PowerShell/7/pwsh.exe",
        "C:/Windows/System32/WindowsPowerShell/v1.0/powershell.exe",
        "C:/Windows/System32/cmd.exe",
        "C:/Program Files/Git/bin/bash.exe",
    ] {
        assert_eq!(
            agent(program, Os::Windows),
            "dquote",
            "agent {program} on Windows"
        );
    }
}

#[cfg(windows)]
#[test]
fn the_core_reports_the_quoting_for_native_windows_paths() {
    let cases = [
        (r"C:\Program Files\PowerShell\7\pwsh.exe", "powershell"),
        (
            r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe",
            "powershell",
        ),
        (r"C:\Windows\System32\cmd.exe", "cmd"),
        (r"C:\Program Files\Git\bin\bash.exe", "plain"),
        (r"C:\fake\home\.local\bin\claude.exe", "plain"),
    ];
    for (program, want) in cases {
        assert_eq!(shell(program, Os::Windows), want, "{program}");
        assert_eq!(agent(program, Os::Windows), "dquote", "agent {program}");
    }
}
