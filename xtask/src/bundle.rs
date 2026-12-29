//! Prepares what a release bundle ships besides the app binary: the agent sidecar with the one
//! runtime package it needs, and the keychain helpers.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::check::{Outcome, cmd, run, target_dir, without_ansi};

/// Where `tauri.release.conf.json` picks the staged files up.
pub const STAGE_DIR: &str = "target/bundle-prep";

const SDK: &str = "@anthropic-ai/claude-agent-sdk";

/// The keychain helper binaries of `peroun-secrets` that ship beside the app.
pub const HELPERS: [&str; 2] = ["peroun-key", "peroun-mcp-env"];

/// The helper an agent's hook in a terminal runs to ask for the owner's attention.
pub const NOTIFY_HELPER: &str = "peroun-notify";

/// The reader program, built in its own invocation so the app never builds Parquet.
pub const READER: &str = "peroun-reader";

/// The app's dependency tree (`cargo tree -p peroun -e features`) holds no Parquet reader: no
/// `parquet` package, no `peroun-tables` feature `parquet` or `reader`, no reader package.
pub fn app_tree_has_no_parquet(tree: &str) -> Result<(), String> {
    for line in tree.lines() {
        let line = without_ansi(line);
        let entry = line.trim_start_matches(|c: char| "│├└─ \t".contains(c));
        let mut words = entry.split_whitespace();
        let (name, second, third) = (words.next(), words.next(), words.next());
        let feature = second == Some("feature");
        let tainted = match name {
            Some("parquet") => true,
            Some(n) if n == READER => true,
            Some("peroun-tables") => feature && matches!(third, Some("\"parquet\"" | "\"reader\"")),
            _ => false,
        };
        if tainted {
            return Err(format!("the app's tree holds Parquet: {}", entry.trim()));
        }
    }
    Ok(())
}

fn check_app_tree(root: &Path, triple: &str) -> Result<(), String> {
    let tree = output(
        root,
        "cargo",
        &[
            "tree", "-p", "peroun", "-e", "features", "--locked", "--target", triple, "--color",
            "never", "--prefix", "none",
        ],
    )?;
    app_tree_has_no_parquet(&tree)
}

/// Builds the UI and the sidecar, stages the sidecar and builds the helpers for `triple`.
pub fn prepare(root: &Path, triple: Option<&str>) -> Result<(), String> {
    let triple = match triple {
        Some(t) => t.to_string(),
        None => match std::env::var("TAURI_ENV_TARGET_TRIPLE") {
            Ok(t) if !t.is_empty() => t,
            _ => host_triple(root)?,
        },
    };
    let release = std::env::var("TAURI_ENV_DEBUG").as_deref() != Ok("true");
    check_app_tree(root, &triple)?;
    step(npm(root, &["run", "build", "--workspace", "app/ui"]))?;
    step(npm(root, &["run", "build", "--workspace", "sidecar"]))?;
    let stage = root.join(STAGE_DIR);
    let files = stage_sidecar(root, &stage.join("sidecar"))?;
    println!("staged the sidecar: {files} files");
    let built = build_helpers(root, &triple, release)?;
    let suffix = if triple.contains("windows") {
        ".exe"
    } else {
        ""
    };
    for name in HELPERS {
        let helper = built.join(format!("{name}{suffix}"));
        let dest = stage.join(format!("{name}-{triple}{suffix}"));
        fs::copy(&helper, &dest).map_err(|e| format!("{}: {e}", helper.display()))?;
        println!("staged {}", dest.display());
    }
    for name in [NOTIFY_HELPER, READER] {
        let built = build_reader(root, name, &triple, release)?.join(format!("{name}{suffix}"));
        let dest = stage.join(format!("{name}-{triple}{suffix}"));
        fs::copy(&built, &dest).map_err(|e| format!("{}: {e}", built.display()))?;
        println!("staged {}", dest.display());
    }
    Ok(())
}

/// Builds one program on its own; returns the folder that holds it.
fn build_reader(root: &Path, name: &str, triple: &str, release: bool) -> Result<PathBuf, String> {
    let mut args = vec!["build", "--locked", "-p", name, "--target", triple];
    if release {
        args.push("--release");
    }
    step(run(&mut cmd(root, "cargo", &args)))?;
    Ok(built_dir(&target_dir(root), triple, release))
}

/// Where cargo puts a `--target` build under the build folder `target`.
fn built_dir(target: &Path, triple: &str, release: bool) -> PathBuf {
    target
        .join(triple)
        .join(if release { "release" } else { "debug" })
}

fn step(outcome: Outcome) -> Result<(), String> {
    match outcome {
        Outcome::Fail(msg) => Err(msg),
        Outcome::Pass | Outcome::Skipped(_) => Ok(()),
    }
}

fn npm(root: &Path, args: &[&str]) -> Outcome {
    run(&mut cmd(root, "npm", args))
}

fn host_triple(root: &Path) -> Result<String, String> {
    let out = cmd(root, "rustc", &["-vV"])
        .output()
        .map_err(|e| format!("could not start rustc: {e}"))?;
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .find_map(|l| l.strip_prefix("host: "))
        .map(str::to_string)
        .ok_or_else(|| "rustc -vV printed no host triple".to_string())
}

/// Returns the folder that holds the built helpers.
fn build_helpers(root: &Path, triple: &str, release: bool) -> Result<PathBuf, String> {
    let mut args = vec!["build", "--locked", "-p", "peroun-secrets"];
    for name in HELPERS {
        args.extend(["--bin", name]);
    }
    args.extend(["--target", triple]);
    if release {
        args.push("--release");
    }
    step(run(&mut cmd(root, "cargo", &args)))?;
    Ok(built_dir(&target_dir(root), triple, release))
}

/// Copies the compiled sidecar and the SDK package into `out`, replacing what was there.
/// The SDK's per-platform packages are left out: the app runs the user's own `claude`.
/// Returns the number of files copied.
pub fn stage_sidecar(root: &Path, out: &Path) -> Result<usize, String> {
    if out.exists() {
        fs::remove_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;
    }
    let dist = root.join("sidecar/dist");
    if !dist.join("main.js").is_file() {
        return Err(format!(
            "{} is missing; run `npm run build --workspace sidecar`",
            dist.join("main.js").display()
        ));
    }
    let mut count = copy_tree(&dist, out, &|p| {
        p.extension().is_some_and(|e| e == "js")
            && p.file_name().is_some_and(|n| n != "mock-backend.js")
    })?;
    let manifest = serde_json::json!({
        "name": "peroun-sidecar",
        "version": sidecar_version(root)?,
        "private": true,
        "type": "module",
    });
    write(&out.join("package.json"), &format!("{manifest:#}\n"))?;
    count += 1;
    let sdk = [root.join("sidecar/node_modules"), root.join("node_modules")]
        .into_iter()
        .map(|d| d.join(SDK))
        .find(|d| d.join("package.json").is_file())
        .ok_or_else(|| format!("{SDK} is not installed; run `npm ci`"))?;
    count += copy_tree(&sdk, &out.join("node_modules").join(SDK), &|_| true)?;
    Ok(count)
}

fn sidecar_version(root: &Path) -> Result<String, String> {
    let path = root.join("sidecar/package.json");
    let text = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let manifest: serde_json::Value =
        serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
    manifest["version"]
        .as_str()
        .map(str::to_string)
        .ok_or_else(|| format!("{} has no version", path.display()))
}

fn write(path: &Path, text: &str) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))
}

fn copy_tree(from: &Path, to: &Path, keep: &dyn Fn(&Path) -> bool) -> Result<usize, String> {
    let mut count = 0;
    let entries = fs::read_dir(from).map_err(|e| format!("{}: {e}", from.display()))?;
    for entry in entries {
        let entry = entry.map_err(|e| format!("{}: {e}", from.display()))?;
        let path = entry.path();
        let kind = entry
            .file_type()
            .map_err(|e| format!("{}: {e}", path.display()))?;
        let dest = to.join(entry.file_name());
        if kind.is_dir() {
            if entry.file_name() != "node_modules" {
                count += copy_tree(&path, &dest, keep)?;
            }
        } else if kind.is_file() && keep(&path) {
            fs::create_dir_all(to).map_err(|e| format!("{}: {e}", to.display()))?;
            fs::copy(&path, &dest).map_err(|e| format!("{}: {e}", path.display()))?;
            count += 1;
        }
    }
    Ok(count)
}

/// Runs a program and returns its stdout, for commands whose output is the result.
pub fn output(root: &Path, program: &str, args: &[&str]) -> Result<String, String> {
    let out = Command::new(crate::check::program(program))
        .args(args)
        .current_dir(root)
        .output()
        .map_err(|e| format!("could not start {program}: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "`{program} {}` failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn staged_programs_come_from_the_build_folder() {
        let target = Path::new("/mnt/peroun-target");
        assert_eq!(
            built_dir(target, "x86_64-unknown-linux-gnu", true),
            target.join("x86_64-unknown-linux-gnu").join("release")
        );
        assert_eq!(
            built_dir(target, "aarch64-apple-darwin", false),
            target.join("aarch64-apple-darwin").join("debug")
        );
    }

    #[test]
    fn a_coloured_tree_is_read() {
        let clean = "peroun v0.13.0 (/fake/app)\n\x1b[2m├── \x1b[0mserde v1.0.228\n";
        assert_eq!(app_tree_has_no_parquet(clean), Ok(()));
        for tainted in [
            "\x1b[2m│   ├── \x1b[0mparquet v57.3.3\n",
            "\x1b[2m│   └── \x1b[0mperoun-reader v0.13.0 (/fake/crates/peroun-reader)\n",
            "\x1b[2m├── \x1b[0mperoun-tables feature \"reader\"\n",
            "parquet feature \"snap\"\n",
        ] {
            let tree = format!("{clean}{tainted}");
            assert!(app_tree_has_no_parquet(&tree).is_err(), "{tainted:?}");
        }
    }
}
