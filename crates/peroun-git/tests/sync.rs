mod scm_support;

use std::path::Path;

use peroun_git::state;
use peroun_git::step::StepCancel;
use peroun_git::sync::{fetch, pull, push};
use scm_support::{Sandbox, done, not_done};

fn c() -> StepCancel {
    StepCancel::default()
}

fn remote_refs(s: &Sandbox, bare: &Path) -> String {
    s.ok(bare, &["for-each-ref", "--format=%(refname) %(objectname)"])
}

fn upstream(s: &Sandbox, repo: &Path) -> String {
    s.ok(
        repo,
        &[
            "rev-parse",
            "--abbrev-ref",
            "--symbolic-full-name",
            "@{upstream}",
        ],
    )
}

#[test]
fn push_pushes_to_the_upstream() {
    let s = Sandbox::new();
    let (bare, repo) = s.tracked();
    s.ok(&repo, &["config", "push.followTags", "true"]);
    let tip = s.commit_file(&repo, "b.txt", "b\n", "second");
    s.ok(&repo, &["tag", "-a", "-m", "a tag", "v0.0.1-fake"]);
    done(push(&s.git, &repo, None, &c()));
    assert_eq!(s.remote_ref(&bare, "main"), Some(tip));
    assert!(
        !remote_refs(&s, &bare).contains("refs/tags/"),
        "a tag was pushed"
    );

    s.ok(
        &repo,
        &["push", "-q", "origin", "HEAD:refs/heads/remote-name"],
    );
    s.ok(&repo, &["switch", "-q", "-c", "local-name"]);
    s.ok(
        &repo,
        &["branch", "-q", "--set-upstream-to=origin/remote-name"],
    );
    let tip = s.commit_file(&repo, "c.txt", "c\n", "third");
    done(push(&s.git, &repo, None, &c()));
    assert_eq!(s.remote_ref(&bare, "remote-name"), Some(tip));
    assert_eq!(s.remote_ref(&bare, "local-name"), None);

    #[cfg(unix)]
    {
        let pushes: Vec<_> = s
            .calls()
            .into_iter()
            .filter(|c| c.sub() == Some("push"))
            .collect();
        let last = pushes.last().expect("push ran through the given git");
        for arg in [
            "--no-follow-tags",
            "--recurse-submodules=no",
            "--end-of-options",
            "origin",
            "HEAD:refs/heads/remote-name",
        ] {
            assert!(last.args.iter().any(|a| a == arg), "{arg}: {:?}", last.args);
        }
        let options = last
            .args
            .iter()
            .position(|a| a == "--end-of-options")
            .unwrap();
        let remote = last.args.iter().position(|a| a == "origin").unwrap();
        assert!(options < remote, "{:?}", last.args);
    }
}

#[cfg(unix)]
fn is_force_word(arg: &str) -> bool {
    arg == "--force"
        || arg == "-f"
        || arg.starts_with("--force-with-lease")
        || arg.starts_with("--force-if-includes")
        || arg == "--mirror"
        || arg == "--delete"
        || arg == "-d"
        || arg == "--no-verify"
        || arg.starts_with('+')
}

#[test]
fn push_never_forces() {
    let s = Sandbox::new();
    let (bare, repo) = s.tracked();
    s.ok(&repo, &["push", "-q", "origin", "HEAD:refs/heads/other"]);
    s.ok(
        &repo,
        &["push", "-q", "origin", "HEAD:refs/heads/remote-only"],
    );
    s.ok(&repo, &["fetch", "-q", "origin"]);
    s.ok(
        &repo,
        &["switch", "-q", "-c", "other", "--track", "origin/other"],
    );
    s.commit_file(&repo, "other.txt", "ahead\n", "other moves ahead");
    s.ok(&repo, &["switch", "-q", "main"]);
    s.advance_remote(&bare, "main", 1);
    s.commit_file(&repo, "mine.txt", "mine\n", "local work");
    s.ok(&repo, &["fetch", "-q", "origin"]);
    let before = remote_refs(&s, &bare);

    for (key, value) in [
        ("remote.origin.push", "+refs/heads/*:refs/heads/*"),
        ("remote.origin.mirror", "true"),
        ("push.default", "matching"),
    ] {
        s.ok(&repo, &["config", key, value]);
        not_done(push(&s.git, &repo, None, &c()));
        assert_eq!(
            remote_refs(&s, &bare),
            before,
            "the push changed the remote with {key}"
        );
        s.ok(&repo, &["config", "--unset", key]);
    }

    #[cfg(unix)]
    {
        let calls = s.calls();
        assert!(calls.iter().any(|c| c.sub() == Some("push")));
        for call in calls.iter().filter(|c| c.sub() == Some("push")) {
            assert!(
                !call.args.iter().any(|a| is_force_word(a)),
                "{:?}",
                call.args
            );
        }
    }
}

#[test]
fn publish_sets_the_upstream() {
    let s = Sandbox::new();
    let (bare, repo) = s.tracked();
    s.ok(&repo, &["switch", "-q", "-c", "sample-branch"]);
    let tip = s.commit_file(&repo, "s.txt", "s\n", "sample work");
    done(push(&s.git, &repo, None, &c()));
    assert_eq!(s.remote_ref(&bare, "sample-branch"), Some(tip));
    assert_eq!(upstream(&s, &repo), "origin/sample-branch");

    let second = s.bare("second.git");
    s.ok(
        &repo,
        &["remote", "add", "second", &second.to_string_lossy()],
    );
    s.ok(&repo, &["switch", "-q", "-c", "two-remotes"]);
    let tip = s.commit_file(&repo, "t.txt", "t\n", "two remotes");
    not_done(push(&s.git, &repo, None, &c()));
    not_done(push(&s.git, &repo, Some("no-such-remote"), &c()));
    assert_eq!(s.remote_ref(&bare, "two-remotes"), None);
    assert_eq!(s.remote_ref(&second, "two-remotes"), None);
    done(push(&s.git, &repo, Some("second"), &c()));
    assert_eq!(s.remote_ref(&second, "two-remotes"), Some(tip));
    assert_eq!(s.remote_ref(&bare, "two-remotes"), None);
    assert_eq!(upstream(&s, &repo), "second/two-remotes");

    #[cfg(unix)]
    {
        let publish = s
            .calls()
            .into_iter()
            .find(|c| c.sub() == Some("push") && c.args.iter().any(|a| a == "--set-upstream"))
            .expect("a publish ran through the given git");
        let tail: Vec<&str> = publish
            .args
            .iter()
            .rev()
            .take(3)
            .map(String::as_str)
            .collect();
        assert_eq!(
            tail,
            [
                "HEAD:refs/heads/sample-branch",
                "origin",
                "--end-of-options"
            ],
            "{:?}",
            publish.args
        );
    }
}

#[test]
fn a_rejected_push_says_why() {
    let s = Sandbox::new();
    let (bare, repo) = s.tracked();
    let theirs = s.advance_remote(&bare, "main", 1);
    s.commit_file(&repo, "mine.txt", "mine\n", "local work");
    s.ok(&repo, &["fetch", "-q", "origin"]);
    let output = not_done(push(&s.git, &repo, None, &c()));
    assert!(output.contains("[rejected]"), "{output}");
    assert!(output.contains("non-fast-forward"), "{output}");
    assert_eq!(s.remote_ref(&bare, "main"), Some(theirs));
}

#[test]
fn pull_fast_forwards_only() {
    let s = Sandbox::new();
    let (bare, repo) = s.tracked();
    s.ok(&repo, &["config", "pull.rebase", "true"]);
    s.ok(&repo, &["config", "pull.ff", "false"]);
    let theirs = s.advance_remote(&bare, "main", 1);
    done(pull(&s.git, &repo, &c()));
    assert_eq!(s.head(&repo), theirs, "not a fast-forward");
    let parents = s.ok(&repo, &["rev-list", "--parents", "-n", "1", "HEAD"]);
    assert_eq!(parents.split_whitespace().count(), 2, "{parents}");
}

#[test]
fn a_diverged_pull_says_so() {
    let s = Sandbox::new();
    let (bare, repo) = s.tracked();
    s.ok(&repo, &["config", "pull.rebase", "true"]);
    s.advance_remote(&bare, "main", 1);
    let mine = s.commit_file(&repo, "mine.txt", "mine\n", "local work");
    let output = not_done(pull(&s.git, &repo, &c()));
    assert!(output.contains("Not possible to fast-forward"), "{output}");
    assert_eq!(s.head(&repo), mine);
    let st = state::read(&s.git, &repo).unwrap();
    assert!(
        st.operation.is_none(),
        "a merge or rebase was left in progress"
    );
    assert_eq!(st.behind, 1);
}

#[test]
fn fetch_updates_the_counts() {
    let s = Sandbox::new();
    let (bare, repo) = s.tracked();
    s.advance_remote(&bare, "main", 2);
    assert_eq!(state::read(&s.git, &repo).unwrap().behind, 0);
    let fetch_head = repo.join(s.ok(&repo, &["rev-parse", "--git-path", "FETCH_HEAD"]));
    let _ = std::fs::remove_file(&fetch_head);
    done(fetch(&s.git, &repo, &c()));
    let st = state::read(&s.git, &repo).unwrap();
    assert_eq!((st.ahead, st.behind), (0, 2));
    assert!(!fetch_head.exists(), "FETCH_HEAD was written");

    let second = s.bare("second.git");
    s.ok(
        &repo,
        &[
            "push",
            "-q",
            &second.to_string_lossy(),
            "HEAD:refs/heads/main",
        ],
    );
    s.ok(
        &repo,
        &["remote", "add", "second", &second.to_string_lossy()],
    );
    let theirs = s.advance_remote(&second, "main", 1);
    let ours = s.advance_remote(&bare, "main", 1);
    s.ok(&repo, &["switch", "-q", "-c", "lone"]);
    done(fetch(&s.git, &repo, &c()));
    assert_eq!(
        s.ok(&repo, &["rev-parse", "refs/remotes/second/main"]),
        theirs
    );
    assert_eq!(
        s.ok(&repo, &["rev-parse", "refs/remotes/origin/main"]),
        ours
    );
}

#[cfg(unix)]
fn sign_in_line(output: &str) -> bool {
    [
        "could not read Username",
        "could not read Password",
        "terminal prompts disabled",
        "Permission denied (publickey)",
        "Host key verification failed",
        "/dev/tty",
    ]
    .iter()
    .any(|l| output.contains(l))
}

#[cfg(unix)]
fn quick(what: &str, run: impl FnOnce() -> String) -> String {
    let start = std::time::Instant::now();
    let output = run();
    assert!(
        start.elapsed() < std::time::Duration::from_secs(30),
        "{what} waited {:?}",
        start.elapsed()
    );
    output
}

#[cfg(unix)]
#[test]
fn a_needed_prompt_fails_with_the_sign_in_line() {
    let s = Sandbox::new();
    let repo = s.repo("repo");
    s.commit_file(&repo, "a.txt", "a\n", "first");
    s.ok(
        &repo,
        &["remote", "add", "origin", &scm_support::refusing_server()],
    );
    let output = quick("push", || not_done(push(&s.git, &repo, None, &c())));
    assert!(output.contains("could not read Username"), "{output}");
    assert!(sign_in_line(&output));
    s.ok(&repo, &["config", "branch.main.remote", "origin"]);
    s.ok(&repo, &["config", "branch.main.merge", "refs/heads/main"]);
    for (what, output) in [
        (
            "fetch",
            quick("fetch", || not_done(fetch(&s.git, &repo, &c()))),
        ),
        (
            "pull",
            quick("pull", || not_done(pull(&s.git, &repo, &c()))),
        ),
        (
            "push",
            quick("push", || not_done(push(&s.git, &repo, None, &c()))),
        ),
    ] {
        assert!(sign_in_line(&output), "{what}: {output}");
    }
}

#[cfg(unix)]
fn fake_ssh(dir: &Path) -> std::path::PathBuf {
    let denied = &scm_support::fixture_lines("sshPermissionDenied")[0];
    let host = &scm_support::fixture_lines("sshHostKeyFailed")[0];
    let asked = scm_support::fixture_lines("sshPassphraseAsked");
    let body = format!(
        "mode=$(cat {mode})\n\
         case \"$mode\" in\n\
         denied) echo {denied} >&2 ;;\n\
         hostkey) echo {host} >&2 ;;\n\
         tty)\n\
         if (: </dev/tty) 2>/dev/null; then echo 'fake ssh had a terminal' >&2; exit 255; fi\n\
         echo {asked0} >&2\n\
         echo {asked2} >&2 ;;\n\
         esac\n\
         exit 255",
        mode = scm_support::sh(&dir.join("mode").to_string_lossy()),
        denied = scm_support::sh(denied),
        host = scm_support::sh(host),
        asked0 = scm_support::sh(&asked[0]),
        asked2 = scm_support::sh(&asked[2]),
    );
    scm_support::hook(dir, "fake-ssh", &body)
}

#[cfg(unix)]
#[test]
fn ssh_failures_fail_with_the_sign_in_line() {
    let tools = tempfile::tempdir().unwrap();
    let ssh = fake_ssh(tools.path());
    let s = Sandbox::with_env(&[("GIT_SSH_COMMAND", &ssh.to_string_lossy())]);
    let repo = s.repo("repo");
    s.commit_file(&repo, "a.txt", "a\n", "first");
    s.ok(&repo, &["config", "ssh.variant", "simple"]);
    s.ok(
        &repo,
        &[
            "remote",
            "add",
            "origin",
            "ssh://fake-host.invalid/sample.git",
        ],
    );
    for (mode, expected) in [
        ("denied", "Permission denied (publickey)"),
        ("hostkey", "Host key verification failed"),
        ("tty", "/dev/tty"),
    ] {
        std::fs::write(tools.path().join("mode"), mode).unwrap();
        for (what, output) in [
            (
                "push",
                quick("push", || not_done(push(&s.git, &repo, None, &c()))),
            ),
            (
                "fetch",
                quick("fetch", || not_done(fetch(&s.git, &repo, &c()))),
            ),
        ] {
            assert!(output.contains(expected), "{mode} {what}: {output}");
            assert!(sign_in_line(&output), "{mode} {what}: {output}");
            assert!(
                !output.contains("fake ssh had a terminal"),
                "{mode} {what}: {output}"
            );
        }
    }
}

#[cfg(unix)]
#[test]
fn network_steps_have_no_terminal() {
    let s = Sandbox::new();
    let (bare, repo) = s.tracked();
    s.commit_file(&repo, "b.txt", "b\n", "second");
    done(push(&s.git, &repo, None, &c()));
    s.advance_remote(&bare, "main", 1);
    done(fetch(&s.git, &repo, &c()));
    done(pull(&s.git, &repo, &c()));
    let calls = s.calls();
    for step in ["push", "fetch", "pull"] {
        let runs: Vec<_> = calls.iter().filter(|c| c.sub() == Some(step)).collect();
        assert!(!runs.is_empty(), "{step} never ran through the given git");
        for run in runs {
            assert!(!run.stdin_tty, "{step} had a terminal on standard input");
            assert!(!run.dev_tty, "{step} could open the terminal");
            assert_eq!(run.askpass_require, "never", "{step}");
            assert_eq!(run.terminal_prompt, "0", "{step}");
        }
    }
}
