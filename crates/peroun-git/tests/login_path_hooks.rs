// The login shell is only read on Unix.
#![cfg(unix)]

mod login_support;
mod scm_support;

use std::fs;

use peroun_git::commit::commit;
use peroun_git::step::StepCancel;
use scm_support::{Sandbox, done};

#[test]
fn a_hook_finds_a_tool_only_the_login_path_holds() {
    let s = Sandbox::new();
    let repo = s.repo("repo");
    s.commit_file(&repo, "a.txt", "a\n", "first");
    let shell = login_support::login_shell(&s.root);
    peroun_paths::shell::start_programs_path(
        login_support::launch_env(&shell, &s.root.join("home"), &[]),
        login_support::PROBE,
    );
    login_support::tool_hook(&repo);
    fs::write(repo.join("b.txt"), "b\n").unwrap();
    s.ok(&repo, &["add", "-A"]);
    let out = done(commit(
        &s.git,
        &repo,
        "second\n",
        false,
        &StepCancel::default(),
    ));
    assert!(
        out.output.contains(login_support::TOOL_SAID),
        "{}",
        out.output
    );
    assert_eq!(s.ok(&repo, &["rev-list", "--count", "HEAD"]), "2");
}
