//! The coverage report from a `cargo llvm-cov nextest --no-report` run.
//!
//! cargo-llvm-cov passes every test executable to one `llvm-cov export` command line, which
//! outgrew Windows' 32,767-character limit. This picks the same objects and hands them to
//! llvm-cov in a response file instead.

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Stdio;

use regex::Regex;

use crate::check::cmd;

/// Workspace package and target names, as cargo-llvm-cov matches executables against them.
/// Build scripts are left out, as cargo-llvm-cov leaves them out of the report by default.
pub fn target_names(metadata: &serde_json::Value) -> Vec<String> {
    let members: Vec<&str> = metadata["workspace_members"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|m| m.as_str())
        .collect();
    let mut names = Vec::new();
    for pkg in metadata["packages"].as_array().into_iter().flatten() {
        if !pkg["id"].as_str().is_some_and(|id| members.contains(&id)) {
            continue;
        }
        names.extend(pkg["name"].as_str().map(str::to_string));
        for t in pkg["targets"].as_array().into_iter().flatten() {
            let build_script = t["kind"]
                .as_array()
                .is_some_and(|k| k.iter().any(|k| k == "custom-build"));
            if !build_script {
                names.extend(t["name"].as_str().map(str::to_string));
            }
        }
    }
    names.sort();
    names.dedup();
    names
}

/// `^(lib)?(<name>)(-<hash>)?$` over file stems; a `-` in a name also matches `_`.
pub fn name_pattern(names: &[String]) -> Regex {
    let alts: Vec<String> = names
        .iter()
        .map(|n| {
            n.split('-')
                .map(regex::escape)
                .collect::<Vec<_>>()
                .join("(-|_)")
        })
        .collect();
    Regex::new(&format!("^(lib)?({})(-[0-9a-f]+)?$", alts.join("|")))
        .expect("target names make a valid pattern")
}

/// Instrumented executables under a profile directory (`target/llvm-cov-target/debug`), sorted.
pub fn object_files(profile_dir: &Path, names: &Regex, windows: bool) -> Vec<PathBuf> {
    let build = profile_dir.join("build");
    let mut out = Vec::new();
    walk(profile_dir, &build, names, windows, &mut out);
    // Byte order, as cargo-llvm-cov sorts them.
    out.sort_by(|a, b| a.as_os_str().cmp(b.as_os_str()));
    out
}

fn walk(dir: &Path, build: &Path, names: &Regex, windows: bool, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_dir() {
            if descend(&path, build) {
                walk(&path, build, names, windows, out);
            }
        } else if stem(&path).is_some_and(|s| names.is_match(s)) && is_object(&path, windows) {
            out.push(path);
        }
    }
}

fn descend(dir: &Path, build: &Path) -> bool {
    if dir.parent() == Some(build) {
        // A package directory, whatever its name.
        return true;
    }
    if dir.ends_with("incremental") || dir.ends_with(".fingerprint") || dir.ends_with("fingerprint")
    {
        return false;
    }
    if dir.starts_with(build) && dir.ends_with("out") {
        // `build/<unit>/<hash>/out` holds compiled units; a unit with `run` is a build script run.
        let Some(unit) = dir.parent() else {
            return false;
        };
        return unit.parent().and_then(Path::parent) == Some(build) && !unit.join("run").exists();
    }
    true
}

fn stem(path: &Path) -> Option<&str> {
    let mut name = path.file_name()?;
    while let Some(s) = Path::new(name).file_stem() {
        if s == name {
            break;
        }
        name = s;
    }
    name.to_str()
}

fn is_object(path: &Path, windows: bool) -> bool {
    let ext = path.extension().unwrap_or_default();
    if ext == "d" || ext == "rlib" || ext == "rmeta" {
        return false;
    }
    if windows && !(ext.eq_ignore_ascii_case("exe") || ext.eq_ignore_ascii_case("dll")) {
        return false;
    }
    fs::metadata(path).is_ok_and(|meta| meta.is_file() && (windows || executable(&meta)))
}

#[cfg(unix)]
fn executable(meta: &fs::Metadata) -> bool {
    use std::os::unix::fs::PermissionsExt as _;
    meta.permissions().mode() & 0o111 != 0
}

#[cfg(not(unix))]
fn executable(_: &fs::Metadata) -> bool {
    true
}

/// A response file with one `-object <path>` pair per executable, quoted for llvm-cov's
/// tokenizer on that OS.
pub fn response_file(objects: &[PathBuf], windows: bool) -> String {
    let mut out = String::new();
    for o in objects {
        let p = o.to_string_lossy();
        let quoted = if windows {
            // Backslashes stay literal unless they precede a quote; paths never end in one.
            format!("\"{p}\"")
        } else {
            format!("\"{}\"", p.replace('\\', "\\\\").replace('"', "\\\""))
        };
        out.push_str("-object\n");
        out.push_str(&quoted);
        out.push('\n');
    }
    out
}

/// Arguments for the summary export; their length does not grow with the number of objects.
pub fn export_args(profdata: &Path, response: &Path) -> Vec<OsString> {
    let mut profile = OsString::from("-instr-profile=");
    profile.push(profdata);
    let mut objects = OsString::from("@");
    objects.push(response);
    vec![
        "export".into(),
        "-format=text".into(),
        "-summary-only".into(),
        profile,
        objects,
    ]
}

/// Merges the run's profiles and returns llvm-cov's JSON summary over the workspace's objects.
pub fn export_summary(root: &Path) -> Result<String, String> {
    let metadata = read(
        cmd(
            root,
            "cargo",
            &["metadata", "--no-deps", "--format-version", "1", "--locked"],
        ),
        "cargo metadata",
    )?;
    let metadata: serde_json::Value =
        serde_json::from_str(&metadata).map_err(|e| format!("cargo metadata JSON: {e}"))?;
    let target = metadata["target_directory"]
        .as_str()
        .ok_or("cargo metadata has no target_directory")?;
    let cov_dir = Path::new(target).join("llvm-cov-target");
    let tools = llvm_tools_dir(root)?;
    let windows = cfg!(windows);

    let mut profraws: Vec<PathBuf> = fs::read_dir(&cov_dir)
        .map_err(|e| format!("{}: {e}", cov_dir.display()))?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "profraw"))
        .collect();
    if profraws.is_empty() {
        return Err(format!("no .profraw files in {}", cov_dir.display()));
    }
    profraws.sort();
    let list = cov_dir.join("coverage-profraw-list");
    let listed: String = profraws
        .iter()
        .map(|p| format!("{}\n", p.display()))
        .collect();
    fs::write(&list, listed).map_err(|e| format!("{}: {e}", list.display()))?;
    let profdata = cov_dir.join("coverage.profdata");
    let mut merge = std::process::Command::new(tools.join(exe("llvm-profdata")));
    merge
        .args(["merge", "-sparse", "-f"])
        .arg(&list)
        .arg("-o")
        .arg(&profdata)
        .stdout(Stdio::null());
    if let crate::check::Outcome::Fail(msg) = crate::check::run(&mut merge) {
        return Err(msg);
    }

    let names = name_pattern(&target_names(&metadata));
    let objects = object_files(&cov_dir.join("debug"), &names, windows);
    if objects.is_empty() {
        return Err(format!(
            "no instrumented executables in {}",
            cov_dir.display()
        ));
    }
    let response = cov_dir.join("coverage-objects.rsp");
    fs::write(&response, response_file(&objects, windows))
        .map_err(|e| format!("{}: {e}", response.display()))?;
    let mut export = std::process::Command::new(tools.join(exe("llvm-cov")));
    export.args(export_args(&profdata, &response));
    read(export, "llvm-cov export")
}

/// The rustup `llvm-tools` directory of the pinned toolchain.
fn llvm_tools_dir(root: &Path) -> Result<PathBuf, String> {
    let libdir = read(
        cmd(root, "rustc", &["--print", "target-libdir"]),
        "rustc --print target-libdir",
    )?;
    let bin = Path::new(libdir.trim())
        .parent()
        .ok_or("rustc printed no target-libdir")?
        .join("bin");
    if bin.join(exe("llvm-cov")).is_file() {
        Ok(bin)
    } else {
        Err(format!(
            "llvm-cov is missing from {}; run `rustup component add llvm-tools-preview`",
            bin.display()
        ))
    }
}

fn exe(name: &str) -> String {
    format!("{name}{}", std::env::consts::EXE_SUFFIX)
}

fn read(mut c: std::process::Command, what: &str) -> Result<String, String> {
    c.stderr(Stdio::inherit());
    let out = c
        .output()
        .map_err(|e| format!("could not start {what}: {e}"))?;
    if !out.status.success() {
        return Err(format!("{what} exited with {}", out.status));
    }
    String::from_utf8(out.stdout).map_err(|e| format!("{what} printed non-UTF-8 output: {e}"))
}
