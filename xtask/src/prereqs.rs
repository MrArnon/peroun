use std::path::Path;
use std::process::Stdio;

use crate::check::cmd;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Os {
    Macos,
    Windows,
    Linux,
}

impl Os {
    pub fn current() -> Self {
        if cfg!(target_os = "macos") {
            Self::Macos
        } else if cfg!(windows) {
            Self::Windows
        } else {
            Self::Linux
        }
    }
}

pub struct Tool {
    pub name: &'static str,
    pub probe: &'static [&'static str],
    pub required: bool,
    pub install: fn(Os) -> &'static str,
}

pub const TOOLS: &[Tool] = &[
    Tool {
        name: "git",
        probe: &["git", "--version"],
        required: true,
        install: |os| match os {
            Os::Macos => "xcode-select --install",
            Os::Windows => "winget install --id Git.Git",
            Os::Linux => "sudo apt-get install git",
        },
    },
    Tool {
        name: "cargo",
        probe: &["cargo", "--version"],
        required: true,
        install: |os| match os {
            Os::Macos => "brew install rustup && rustup default stable",
            Os::Windows => "winget install --id Rustlang.Rustup",
            Os::Linux => "curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh",
        },
    },
    Tool {
        name: "rustfmt",
        probe: &["cargo", "fmt", "--version"],
        required: true,
        install: |_| "rustup component add rustfmt",
    },
    Tool {
        name: "clippy",
        probe: &["cargo", "clippy", "--version"],
        required: true,
        install: |_| "rustup component add clippy",
    },
    Tool {
        name: "cargo-nextest",
        probe: &["cargo", "nextest", "--version"],
        required: true,
        install: |_| "cargo install --locked cargo-nextest",
    },
    Tool {
        name: "cargo-llvm-cov",
        probe: &["cargo", "llvm-cov", "--version"],
        required: true,
        install: |_| "rustup component add llvm-tools-preview && cargo install --locked cargo-llvm-cov",
    },
    Tool {
        name: "cargo-deny",
        probe: &["cargo", "deny", "--version"],
        required: true,
        install: |_| "cargo install --locked cargo-deny",
    },
    Tool {
        name: "cargo-machete",
        probe: &["cargo", "machete", "--version"],
        required: true,
        install: |_| "cargo install --locked cargo-machete",
    },
    Tool {
        name: "taplo",
        probe: &["taplo", "--version"],
        required: true,
        install: |os| match os {
            Os::Macos => "brew install taplo",
            _ => "cargo install --locked taplo-cli",
        },
    },
    Tool {
        name: "typos",
        probe: &["typos", "--version"],
        required: true,
        install: |os| match os {
            Os::Macos => "brew install typos-cli",
            _ => "cargo install --locked typos-cli",
        },
    },
    Tool {
        name: "actionlint",
        probe: &["actionlint", "--version"],
        required: true,
        install: |os| match os {
            Os::Macos => "brew install actionlint",
            _ => "go install github.com/rhysd/actionlint/cmd/actionlint@latest",
        },
    },
    Tool {
        name: "node",
        probe: &["node", "--version"],
        required: true,
        install: |os| match os {
            Os::Macos => "brew install node",
            Os::Windows => "winget install --id OpenJS.NodeJS.LTS",
            Os::Linux => "install Node.js 22 or newer from https://nodejs.org",
        },
    },
    Tool {
        name: "npm",
        probe: &["npm", "--version"],
        required: true,
        install: |_| "installed with Node.js",
    },
    Tool {
        name: "docker",
        probe: &["docker", "--version"],
        required: false,
        install: |os| match os {
            Os::Macos => "brew install colima docker && colima start",
            Os::Windows => "winget install --id Docker.DockerDesktop",
            Os::Linux => "see https://docs.docker.com/engine/install/",
        },
    },
];

const LINUX_PACKAGES: &str = "libwebkit2gtk-4.1-dev libgtk-3-dev librsvg2-dev libssl-dev \
                              libayatana-appindicator3-dev";

fn present(probe: &[&str]) -> bool {
    let Some((name, args)) = probe.split_first() else {
        return false;
    };
    cmd(Path::new("."), name, args)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

/// Prints missing tools with install commands; fails when a required one is missing.
pub fn report(root: &Path) -> Result<(), String> {
    let os = Os::current();
    let mut missing = 0;
    for tool in TOOLS {
        if present(tool.probe) {
            println!("ok        {}", tool.name);
        } else if tool.required {
            missing += 1;
            println!("MISSING   {}: {}", tool.name, (tool.install)(os));
        } else {
            println!("optional  {}: {}", tool.name, (tool.install)(os));
        }
    }
    if os == Os::Linux && !present(&["pkg-config", "--exists", "webkit2gtk-4.1", "gtk+-3.0"]) {
        missing += 1;
        println!("MISSING   Tauri system libraries: sudo apt-get install {LINUX_PACKAGES}");
    }
    if root.join("node_modules").is_dir() {
        println!("ok        node_modules");
    } else {
        missing += 1;
        println!("MISSING   node_modules: npm ci");
    }
    if missing == 0 {
        Ok(())
    } else {
        Err(format!("{missing} prerequisite(s) missing"))
    }
}
