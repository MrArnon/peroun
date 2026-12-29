mod scm_support;

use std::fs;
use std::path::Path;
#[cfg(unix)]
use std::time::{Duration, Instant};

use peroun_git::commit::commit;
use peroun_git::step::{HookStep, StepCancel, hooks_present};
use scm_support::{Sandbox, done, fixture_list, hook, not_done};

fn staged(s: &Sandbox, repo: &Path, file: &str, text: &str) {
    fs::write(repo.join(file), text).unwrap();
    s.ok(repo, &["add", "-A"]);
}

fn one_commit(s: &Sandbox) -> std::path::PathBuf {
    let repo = s.repo("repo");
    s.commit_file(&repo, "a.txt", "a\n", "first");
    repo
}

#[test]
fn commit_sends_the_message_on_stdin() {
    let s = Sandbox::new();
    let repo = one_commit(&s);
    staged(&s, &repo, "b.txt", "b\n");
    let message = "-leading dash with \"double\" and 'single' quotes\n\n\
                   # a line starting with a hash\n\
                   body with $(not run) ; `nor this` && | > here\n";
    done(commit(
        &s.git,
        &repo,
        message,
        false,
        &StepCancel::default(),
    ));
    let body = s.ok(&repo, &["log", "-1", "--format=%B"]);
    assert_eq!(body, message.trim_end());
    assert_eq!(s.ok(&repo, &["rev-list", "--count", "HEAD"]), "2");
    #[cfg(unix)]
    for call in s.calls() {
        for arg in &call.args {
            assert!(
                !arg.contains("leading dash") && !arg.contains("not run"),
                "the message reached an argument: {:?}",
                call.args
            );
        }
    }
}

#[test]
fn amend_replaces_the_last_commit() {
    let s = Sandbox::new();
    let repo = one_commit(&s);
    let first = s.head(&repo);
    s.commit_file(&repo, "b.txt", "b\n", "second");
    staged(&s, &repo, "c.txt", "c\n");
    done(commit(
        &s.git,
        &repo,
        "second, amended\n",
        true,
        &StepCancel::default(),
    ));
    assert_eq!(s.ok(&repo, &["rev-list", "--count", "HEAD"]), "2");
    assert_eq!(s.ok(&repo, &["rev-parse", "HEAD~1"]), first);
    assert_eq!(
        s.ok(&repo, &["log", "-1", "--format=%B"]),
        "second, amended"
    );
    let files = s.ok(&repo, &["ls-tree", "--name-only", "HEAD"]);
    assert!(
        files.contains("b.txt") && files.contains("c.txt"),
        "{files}"
    );
}

fn failing_pre_commit_case(s: &Sandbox, repo: &Path, hooks: &Path) {
    let script = fixture_list("preCommitFails", "hookScript");
    hook(hooks, "pre-commit", &script.join("\n"));
    let before = s.head(repo);
    staged(s, repo, "b.txt", "b\n");
    assert_eq!(
        hooks_present(&s.git, repo, HookStep::Commit),
        vec!["pre-commit".to_string()]
    );
    let output = not_done(commit(
        &s.git,
        repo,
        "blocked\n",
        false,
        &StepCancel::default(),
    ));
    let mut at = 0;
    for line in ["out line 1", "err line 1", "out line 2", "err line 2"] {
        let found = output[at..].find(line);
        assert!(
            found.is_some(),
            "{line:?} missing or out of order in {output:?}"
        );
        at += found.unwrap() + line.len();
    }
    assert_eq!(s.head(repo), before, "the commit was made");
}

#[test]
fn hooks_run_and_their_failure_is_named() {
    let s = Sandbox::new();
    let repo = one_commit(&s);
    assert!(hooks_present(&s.git, &repo, HookStep::Commit).is_empty());
    #[cfg(unix)]
    {
        let idle = repo.join(".git").join("hooks").join("commit-msg");
        fs::write(&idle, "#!/bin/sh\nexit 1\n").unwrap();
    }
    failing_pre_commit_case(&s, &repo, &repo.join(".git").join("hooks"));

    let other = s.repo("through-hooks-path");
    s.commit_file(&other, "a.txt", "a\n", "first");
    hook(&other.join(".git").join("hooks"), "commit-msg", "exit 1");
    let elsewhere = s.root.join("elsewhere-hooks");
    fs::create_dir_all(&elsewhere).unwrap();
    s.ok(
        &other,
        &["config", "core.hooksPath", &elsewhere.to_string_lossy()],
    );
    failing_pre_commit_case(&s, &other, &elsewhere);

    fs::remove_file(elsewhere.join("pre-commit")).unwrap();
    done(commit(
        &s.git,
        &other,
        "passes now\n",
        false,
        &StepCancel::default(),
    ));
}

#[cfg(unix)]
#[test]
fn no_step_overrides_hooks_path() {
    use peroun_git::{branch, sync};
    let s = Sandbox::new();
    let (_bare, repo) = s.tracked();
    let hooks = s.root.join("custom-hooks");
    let marks = s.root.join("marks.txt");
    for name in ["pre-commit", "commit-msg", "pre-push", "post-checkout"] {
        hook(
            &hooks,
            name,
            &format!("echo {name} >> '{}'", marks.display()),
        );
    }
    s.ok(
        &repo,
        &["config", "core.hooksPath", &hooks.to_string_lossy()],
    );
    let c = StepCancel::default();
    staged(&s, &repo, "b.txt", "b\n");
    done(commit(&s.git, &repo, "second\n", false, &c));
    done(commit(&s.git, &repo, "second, amended\n", true, &c));
    done(sync::push(&s.git, &repo, None, &c));
    done(branch::create(&s.git, &repo, "side", &c));
    done(sync::push(&s.git, &repo, None, &c));
    let list = branch::list(&s.git, &repo).unwrap();
    let main = list
        .branches
        .iter()
        .find(|b| b.name == "main" && !b.remote)
        .unwrap();
    done(branch::switch(&s.git, &repo, main, &c));
    done(sync::fetch(&s.git, &repo, &c));
    done(sync::pull(&s.git, &repo, &c));

    let ran = fs::read_to_string(&marks).unwrap();
    for name in ["pre-commit", "commit-msg", "pre-push", "post-checkout"] {
        assert!(ran.contains(name), "{name} did not run: {ran}");
    }
    let calls = s.calls();
    assert!(calls.iter().any(|c| c.sub() == Some("commit")));
    for call in &calls {
        for arg in &call.args {
            assert!(
                !arg.to_ascii_lowercase().contains("hookspath") && arg != "--no-verify",
                "{:?}",
                call.args
            );
        }
        if call.sub() == Some("commit") {
            assert!(!call.args.iter().any(|a| a == "-n"), "{:?}", call.args);
        }
    }
}

#[cfg(unix)]
#[test]
fn stop_ends_a_running_hook() {
    let s = Sandbox::new();
    let repo = one_commit(&s);
    let hook_pid = s.root.join("hook.pid");
    let child_pid = s.root.join("child.pid");
    hook(
        &repo.join(".git").join("hooks"),
        "pre-commit",
        &format!(
            "echo $$ > '{}'\nsleep 60 &\necho $! > '{}'\nwait",
            hook_pid.display(),
            child_pid.display()
        ),
    );
    staged(&s, &repo, "b.txt", "b\n");
    let before = s.head(&repo);
    let cancel = StepCancel::default();
    let (git, top, c) = (s.git.clone(), repo.clone(), cancel.clone());
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(commit(&git, &top, "never\n", false, &c));
    });
    let start = Instant::now();
    while !(child_pid.exists() && !fs::read_to_string(&child_pid).unwrap().trim().is_empty()) {
        assert!(
            start.elapsed() < Duration::from_secs(30),
            "the hook never started"
        );
        std::thread::sleep(Duration::from_millis(50));
    }
    cancel.cancel();
    let out = rx
        .recv_timeout(Duration::from_secs(30))
        .expect("the step ended after Stop")
        .expect("the step answers");
    assert!(out.cancelled && !out.success, "{}", out.output);
    for pid in [&hook_pid, &child_pid] {
        let pid = fs::read_to_string(pid).unwrap().trim().to_string();
        let start = Instant::now();
        while alive(&pid) {
            assert!(
                start.elapsed() < Duration::from_secs(10),
                "{pid} still runs"
            );
            std::thread::sleep(Duration::from_millis(100));
        }
    }
    assert_eq!(s.head(&repo), before);
}

#[cfg(unix)]
fn alive(pid: &str) -> bool {
    std::process::Command::new("kill")
        .args(["-0", pid])
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}
