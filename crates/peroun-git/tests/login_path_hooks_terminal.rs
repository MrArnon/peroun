// The login shell is only read on Unix.
#![cfg(unix)]

mod login_support;
mod scm_support;

use std::fs;

use peroun_git::commit::commit;
use peroun_git::step::StepCancel;
use scm_support::{Sandbox, not_done};

#[test]
fn a_launch_from_a_terminal_keeps_the_terminal_path_for_hooks() {
    let s = Sandbox::new();
    let repo = s.repo("repo");
    s.commit_file(&repo, "a.txt", "a\n", "first");
    let shell = login_support::login_shell(&s.root);
    peroun_paths::shell::start_programs_path(
        login_support::launch_env(&shell, &s.root.join("home"), &[("TERM", "xterm-256color")]),
        login_support::PROBE,
    );
    login_support::tool_hook(&repo);
    let before = s.head(&repo);
    fs::write(repo.join("b.txt"), "b\n").unwrap();
    s.ok(&repo, &["add", "-A"]);
    let output = not_done(commit(
        &s.git,
        &repo,
        "second\n",
        false,
        &StepCancel::default(),
    ));
    assert!(!output.contains(login_support::TOOL_SAID), "{output}");
    assert_eq!(s.head(&repo), before);
}
