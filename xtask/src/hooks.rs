use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

const TYPES: [&str; 10] = [
    "feat", "fix", "docs", "test", "refactor", "perf", "build", "ci", "chore", "revert",
];
const MAX_SUMMARY: usize = 72;
const SCISSORS: &str = "# ------------------------ >8 ------------------------";

pub fn check_commit_msg(msg: &str) -> Result<(), String> {
    let lines: Vec<&str> = msg
        .lines()
        .map(|l| l.trim_end_matches('\r'))
        .take_while(|l| *l != SCISSORS)
        .filter(|l| !l.starts_with('#'))
        .collect();
    let first = lines
        .iter()
        .find(|l| !l.trim().is_empty())
        .ok_or("the commit message is empty")?;

    if first.starts_with("Merge ") || first.starts_with("Revert \"") {
        return Ok(());
    }

    check_subject(first)?;

    let signed = lines.iter().any(|l| {
        l.strip_prefix("Signed-off-by:")
            .is_some_and(|who| !who.trim().is_empty())
    });
    if !signed {
        return Err("missing `Signed-off-by:` trailer; commit with `git commit -s`".into());
    }
    Ok(())
}

fn check_subject(first: &str) -> Result<(), String> {
    let usage = format!(
        "the first line must be `type(scope): summary` with type one of: {}",
        TYPES.join(" ")
    );
    let (head, summary) = first.split_once(": ").ok_or_else(|| usage.clone())?;
    let kind = match head.split_once('(') {
        Some((kind, scope)) => {
            let scope = scope.strip_suffix(')').ok_or_else(|| usage.clone())?;
            if scope.is_empty() || scope.contains(['(', ')', ' ']) {
                return Err(usage);
            }
            kind
        }
        None => head,
    };
    let kind = kind.strip_suffix('!').unwrap_or(kind);
    if !TYPES.contains(&kind) {
        return Err(format!("unknown type `{kind}`; {usage}"));
    }
    let summary = summary.trim();
    if summary.is_empty() {
        return Err(usage);
    }
    let len = summary.chars().count();
    if len > MAX_SUMMARY {
        return Err(format!(
            "the summary is {len} characters; the limit is {MAX_SUMMARY}"
        ));
    }
    Ok(())
}

pub fn hooks_dir(root: &Path) -> io::Result<PathBuf> {
    let out = Command::new("git")
        .args(["rev-parse", "--git-path", "hooks"])
        .current_dir(root)
        .output()?;
    if !out.status.success() {
        return Err(io::Error::other("not a git repository"));
    }
    let dir = PathBuf::from(String::from_utf8_lossy(&out.stdout).trim());
    Ok(if dir.is_absolute() {
        dir
    } else {
        root.join(dir)
    })
}

pub fn install_hooks(root: &Path) -> io::Result<Vec<PathBuf>> {
    let dir = hooks_dir(root)?;
    fs::create_dir_all(&dir)?;
    let hooks = [
        ("pre-commit", "#!/bin/sh\nexec cargo xtask check --fast\n"),
        (
            "commit-msg",
            "#!/bin/sh\nexec cargo xtask commit-msg \"$1\"\n",
        ),
    ];
    let mut written = Vec::new();
    for (name, body) in hooks {
        let path = dir.join(name);
        fs::write(&path, body)?;
        make_executable(&path)?;
        written.push(path);
    }
    Ok(written)
}

#[cfg(unix)]
fn make_executable(path: &Path) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o755))
}

#[cfg(not(unix))]
fn make_executable(_path: &Path) -> io::Result<()> {
    Ok(())
}
