use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::{Worktree, WorktreeRequest, WorktreeRule, branch_name, slugify};

const WORKTREES_DIR: [&str; 2] = [".claude", "worktrees"];

fn run(program: &str, args: &[String], dir: &Path) -> Result<String, String> {
    let mut command = Command::new(program);
    command.args(args).current_dir(dir);
    peroun_paths::shell::use_programs_path(&mut command, crate::run::LOGIN_PATH_WAIT);
    let out = command
        .output()
        .map_err(|e| format!("`{program}` could not run: {e}"))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        let stdout = String::from_utf8_lossy(&out.stdout);
        let detail = [stderr.trim(), stdout.trim()]
            .into_iter()
            .find(|s| !s.is_empty())
            .unwrap_or("no output");
        return Err(format!(
            "`{program} {}` failed ({}): {detail}",
            args.join(" "),
            out.status
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

fn git(dir: &Path, args: &[&str]) -> Result<String, String> {
    let args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
    run("git", &args, dir)
}

fn run_command(cmd: &[String], dir: &Path) -> Result<String, String> {
    let (program, args) = cmd.split_first().ok_or("command is empty")?;
    run(program, args, dir)
}

fn worktrees_root(repo: &Path) -> PathBuf {
    WORKTREES_DIR
        .iter()
        .fold(repo.to_path_buf(), |p, s| p.join(s))
}

fn exclude_worktrees(repo: &Path) -> Result<(), String> {
    let rel = git(repo, &["rev-parse", "--git-path", "info/exclude"])?;
    let file = repo.join(rel);
    let entry = ".claude/worktrees/";
    let current = match fs::read_to_string(&file) {
        Ok(s) => s,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(format!("cannot read {}: {e}", file.display())),
    };
    if current.lines().any(|l| l.trim() == entry) {
        return Ok(());
    }
    if let Some(dir) = file.parent() {
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let mut f = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&file)
        .map_err(|e| format!("cannot update {}: {e}", file.display()))?;
    let prefix = if current.is_empty() || current.ends_with('\n') {
        ""
    } else {
        "\n"
    };
    writeln!(f, "{prefix}{entry}").map_err(|e| e.to_string())
}

pub fn create(req: &WorktreeRequest, rule: &WorktreeRule) -> Result<Worktree, String> {
    let slug = req.slug.as_str();
    if slug.is_empty() || slug != slugify(slug) {
        return Err(format!(
            "invalid worktree name `{slug}`: use lowercase letters, digits and '-'"
        ));
    }
    let branch = branch_name(rule, req)?;
    git(&req.repo, &["check-ref-format", "--branch", &branch])
        .map_err(|e| format!("invalid branch name {branch}: {e}"))?;
    let path = worktrees_root(&req.repo).join(slug);
    if path.exists() {
        return Err(format!("path {} already exists", path.display()));
    }
    let taken = git(
        &req.repo,
        &[
            "rev-parse",
            "--verify",
            "--quiet",
            &format!("refs/heads/{branch}"),
        ],
    )
    .is_ok();
    if taken {
        return Err(format!("branch {branch} already exists"));
    }

    if let Some(cmd) = &rule.fetch_command {
        run_command(cmd, &req.repo).map_err(|e| format!("fetch command: {e}"))?;
    }
    let base = match &rule.base_command {
        Some(cmd) => run_command(cmd, &req.repo).map_err(|e| format!("base command: {e}"))?,
        None => "HEAD".to_string(),
    };
    if base.is_empty() {
        return Err("base command printed nothing".to_string());
    }

    if base.starts_with('-') {
        return Err(format!("base `{base}` must not start with '-'"));
    }
    let path_arg = path.to_string_lossy().into_owned();
    git(
        &req.repo,
        &[
            "worktree", "add", "-q", "-b", &branch, "--", &path_arg, &base,
        ],
    )?;
    exclude_worktrees(&req.repo)?;
    let base = git(&path, &["rev-parse", "HEAD"]).unwrap_or(base);
    Ok(Worktree { path, branch, base })
}

pub fn list(repo: &Path) -> Result<Vec<Worktree>, String> {
    let out = git(repo, &["worktree", "list", "--porcelain"])?;
    let root = worktrees_root(repo);
    let root = root.canonicalize().unwrap_or(root);
    let mut found = Vec::new();
    let mut current: Option<Worktree> = None;
    for line in out.lines().chain(std::iter::once("")) {
        let line = line.trim_end_matches('\r');
        if let Some(p) = line.strip_prefix("worktree ") {
            current = Some(Worktree {
                path: PathBuf::from(p),
                branch: String::new(),
                base: String::new(),
            });
        } else if let Some(h) = line.strip_prefix("HEAD ") {
            if let Some(w) = current.as_mut() {
                w.base = h.to_string();
            }
        } else if let Some(b) = line.strip_prefix("branch ") {
            if let Some(w) = current.as_mut() {
                w.branch = b.strip_prefix("refs/heads/").unwrap_or(b).to_string();
            }
        } else if line.is_empty()
            && let Some(w) = current.take()
        {
            let real = w.path.canonicalize().unwrap_or_else(|_| w.path.clone());
            if real.starts_with(&root) {
                found.push(w);
            }
        }
    }
    Ok(found)
}

pub fn remove(path: &Path, force: bool) -> Result<(), String> {
    let parent = path.parent().filter(|p| p.is_dir()).unwrap_or(path);
    let path_arg = path.to_string_lossy().into_owned();
    let mut args = vec!["worktree", "remove"];
    if force {
        args.push("--force");
    }
    args.extend(["--", &path_arg]);
    git(parent, &args).map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::default_rule;

    fn req(slug: &str) -> WorktreeRequest {
        WorktreeRequest {
            repo: PathBuf::from("/nonexistent-repo"),
            slug: slug.to_string(),
            ticket: None,
        }
    }

    #[test]
    fn rejects_bad_slugs_before_touching_git() {
        for bad in ["", "-x", "a b", "A", "a/b", "..", "a.", "con:", "a\tb"] {
            let err = create(&req(bad), &default_rule()).unwrap_err();
            assert!(err.contains("invalid worktree name"), "{bad}: {err}");
        }
    }

    #[test]
    fn rejects_bad_branch_before_side_effects() {
        let tmp = tempfile::TempDir::new().unwrap();
        let repo = tmp.path();
        git(repo, &["init", "-q"]).unwrap();
        let rule = WorktreeRule {
            branch_template: "-{slug}".to_string(),
            fetch_command: Some(vec![
                "git".into(),
                "config".into(),
                "x.y".into(),
                "1".into(),
            ]),
            ..default_rule()
        };
        let request = WorktreeRequest {
            repo: repo.to_path_buf(),
            ..req("ok")
        };
        let err = create(&request, &rule).unwrap_err();
        assert!(err.contains("invalid branch name"), "{err}");
        assert!(git(repo, &["config", "x.y"]).is_err(), "fetch ran");
        let exclude = fs::read_to_string(repo.join(".git/info/exclude")).unwrap_or_default();
        assert!(!exclude.contains(".claude"));
    }

    #[test]
    fn base_starting_with_dash_is_rejected() {
        let tmp = tempfile::TempDir::new().unwrap();
        let repo = tmp.path();
        git(repo, &["init", "-q"]).unwrap();
        let mut config = fs::OpenOptions::new()
            .append(true)
            .open(repo.join(".git/config"))
            .unwrap();
        writeln!(config, "[x]\n\tbase = -bad").unwrap();
        let rule = WorktreeRule {
            base_command: Some(vec![
                "git".into(),
                "config".into(),
                "--get".into(),
                "x.base".into(),
            ]),
            ..default_rule()
        };
        let request = WorktreeRequest {
            repo: repo.to_path_buf(),
            ..req("ok")
        };
        let err = create(&request, &rule).unwrap_err();
        assert!(err.contains("must not start with '-'"), "{err}");
        assert!(!repo.join(".claude").exists());
    }
}
