//! `cargo xtask lsp`: installs and checks the pinned language servers.

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

use peroun_lsp::languages;
use peroun_lsp::table::{Row, find_program};

use crate::check::{Outcome, cmd, run as run_command};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Installer {
    Npm,
    Dotnet,
    Rustup,
    System,
}

#[derive(Debug)]
pub struct Install {
    pub group: &'static str,
    pub installer: Installer,
    pub package: &'static str,
    pub version: &'static str,
}

pub const INSTALLS: &[Install] = &[
    Install {
        group: "python",
        installer: Installer::Npm,
        package: "basedpyright",
        version: "1.40.2",
    },
    Install {
        group: "typescript",
        installer: Installer::Npm,
        package: "typescript-language-server",
        version: "6.1.0",
    },
    Install {
        group: "typescript",
        installer: Installer::Npm,
        package: "typescript",
        version: "6.0.3",
    },
    Install {
        group: "html",
        installer: Installer::Npm,
        package: "vscode-langservers-extracted",
        version: "4.10.0",
    },
    Install {
        group: "css",
        installer: Installer::Npm,
        package: "vscode-langservers-extracted",
        version: "4.10.0",
    },
    Install {
        group: "json",
        installer: Installer::Npm,
        package: "vscode-langservers-extracted",
        version: "4.10.0",
    },
    Install {
        group: "csharp",
        installer: Installer::Dotnet,
        package: "csharp-ls",
        version: "0.16.0",
    },
    // versions are rust-toolchain.toml's channel; rust-src lets the server resolve `std`
    Install {
        group: "rust",
        installer: Installer::Rustup,
        package: "rust-analyzer",
        version: "1.100.1",
    },
    Install {
        group: "rust",
        installer: Installer::Rustup,
        package: "rust-src",
        version: "1.100.1",
    },
    // comes with the system's compiler tools or package manager, so nothing pins it
    Install {
        group: "cpp",
        installer: Installer::System,
        package: "clangd",
        version: "system",
    },
];

pub fn run(root: &Path, args: &[&str]) -> Result<(), String> {
    let (install, names) = match args {
        ["--install", rest @ ..] => (true, rest),
        rest => (false, rest),
    };
    let rows = languages::rows();
    let groups = chosen_groups(&rows, names)?;
    if install {
        for row in rows.iter().filter(|r| groups.contains(&r.group)) {
            install_group(root, row)?;
        }
        return Ok(());
    }
    let mut failed = Vec::new();
    for row in rows.iter().filter(|r| groups.contains(&r.group)) {
        match check_group(root, row) {
            Ok(secs) => println!("{}: passed in {secs} s", row.group),
            Err(why) => {
                println!("{}: failed: {why}", row.group);
                failed.push(row.group);
            }
        }
    }
    if failed.is_empty() {
        Ok(())
    } else {
        Err(format!("language checks failed: {}", failed.join(", ")))
    }
}

fn chosen_groups(rows: &[Row], names: &[&str]) -> Result<Vec<&'static str>, String> {
    let known: Vec<&'static str> = rows.iter().map(|r| r.group).collect();
    if names == ["all"] {
        return Ok(known);
    }
    if names.is_empty() {
        return Err(format!(
            "name the language groups to check or install ({}), or all",
            known.join(", ")
        ));
    }
    let unknown: Vec<&str> = names
        .iter()
        .copied()
        .filter(|n| !known.contains(n))
        .collect();
    if !unknown.is_empty() {
        return Err(format!(
            "unknown language group: {}; known: {}",
            unknown.join(", "),
            known.join(", ")
        ));
    }
    Ok(known.into_iter().filter(|g| names.contains(g)).collect())
}

fn entries(group: &str) -> impl Iterator<Item = &'static Install> + '_ {
    INSTALLS.iter().filter(move |e| e.group == group)
}

fn server_dir(root: &Path, group: &str) -> PathBuf {
    root.join("target").join("lsp-servers").join(group)
}

fn command(mut c: Command) -> Result<(), String> {
    match run_command(&mut c) {
        Outcome::Fail(msg) => Err(msg),
        _ => Ok(()),
    }
}

fn make_dir(dir: &Path) -> Result<String, String> {
    fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    Ok(dir.to_string_lossy().into_owned())
}

fn install_group(root: &Path, row: &Row) -> Result<(), String> {
    let group = row.group;
    for entry in entries(group) {
        let started = Instant::now();
        let dir = server_dir(root, group);
        match entry.installer {
            Installer::Npm => {
                let dir = make_dir(&dir)?;
                let spec = format!("{}@{}", entry.package, entry.version);
                let args = [
                    "install",
                    "--prefix",
                    &dir,
                    "--no-audit",
                    "--no-fund",
                    &spec,
                ];
                command(cmd(root, "npm", &args))?;
            }
            Installer::Dotnet => {
                let stored = dir
                    .join(".store")
                    .join(entry.package.to_ascii_lowercase())
                    .join(entry.version);
                if !stored.is_dir() {
                    let dir = make_dir(&dir)?;
                    let args = [
                        "tool",
                        "install",
                        "--tool-path",
                        &dir,
                        entry.package,
                        "--version",
                        entry.version,
                    ];
                    command(cmd(root, "dotnet", &args))?;
                }
            }
            Installer::Rustup => {
                let pinned = pinned_toolchain(root)?;
                if pinned != entry.version {
                    return Err(format!(
                        "{group}: {} is pinned to toolchain {}, but rust-toolchain.toml has {pinned}",
                        entry.package, entry.version
                    ));
                }
                let args = ["component", "add", "--toolchain", &pinned, entry.package];
                command(cmd(root, "rustup", &args))?
            }
            Installer::System => {
                print_system_version(row)?;
                continue;
            }
        }
        println!(
            "{group}: installed {} {} in {} s",
            entry.package,
            entry.version,
            started.elapsed().as_secs()
        );
    }
    Ok(())
}

fn current_path() -> OsString {
    std::env::var_os("PATH").unwrap_or_default()
}

fn print_system_version(row: &Row) -> Result<(), String> {
    let pathext = std::env::var_os("PATHEXT");
    let program = find_program(row, &current_path(), pathext.as_deref()).ok_or_else(|| {
        format!(
            "{}: no server on the PATH; install it with `{}`",
            row.group, row.hint
        )
    })?;
    let out = Command::new(&program)
        .arg("--version")
        .output()
        .map_err(|e| format!("{}: {e}", program.display()))?;
    let version = String::from_utf8_lossy(&out.stdout);
    let version = version.lines().next().unwrap_or_default().trim();
    println!("{}: {} {version}", row.group, program.display());
    Ok(())
}

fn pinned_toolchain(root: &Path) -> Result<String, String> {
    let file = root.join("rust-toolchain.toml");
    let text = fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?;
    let table: toml::Table = text
        .parse()
        .map_err(|e| format!("{}: {e}", file.display()))?;
    table
        .get("toolchain")
        .and_then(|t| t.get("channel"))
        .and_then(|c| c.as_str())
        .map(str::to_owned)
        .ok_or_else(|| format!("{}: no toolchain channel", file.display()))
}

fn rustup_which(root: &Path, program: &str) -> Option<PathBuf> {
    let out = cmd(root, "rustup", &["which", program]).output().ok()?;
    if !out.status.success() {
        return None;
    }
    let path = PathBuf::from(String::from_utf8_lossy(&out.stdout).trim());
    path.parent().map(Path::to_path_buf)
}

/// The folders holding the group's installed programs, in the order they go on the `PATH`.
fn program_dirs(root: &Path, row: &Row) -> Vec<PathBuf> {
    let dir = server_dir(root, row.group);
    let mut dirs = Vec::new();
    for entry in entries(row.group) {
        match entry.installer {
            Installer::Npm => dirs.push(dir.join("node_modules").join(".bin")),
            Installer::Dotnet => dirs.push(dir.clone()),
            Installer::Rustup => {
                for found in row.programs.iter().filter_map(|p| rustup_which(root, p)) {
                    if !dirs.contains(&found) {
                        dirs.push(found);
                    }
                }
            }
            Installer::System => {}
        }
    }
    dirs
}

fn check_group(root: &Path, row: &Row) -> Result<u64, String> {
    let started = Instant::now();
    let mut dirs = program_dirs(root, row);
    dirs.extend(std::env::split_paths(&current_path()));
    let path = std::env::join_paths(dirs).map_err(|e| format!("PATH: {e}"))?;
    let pathext = std::env::var_os("PATHEXT");
    if find_program(row, &path, pathext.as_deref()).is_none() {
        return Err(format!(
            "server not installed; run cargo xtask lsp --install {}",
            row.group
        ));
    }
    let filter = format!("binary(lang_{})", row.group);
    let args = [
        "nextest",
        "run",
        "-p",
        "peroun-lsp",
        "--run-ignored",
        "only",
        "-E",
        &filter,
    ];
    let mut c = cmd(root, "cargo", &args);
    c.env("PATH", &path);
    command(c)?;
    Ok(started.elapsed().as_secs())
}
