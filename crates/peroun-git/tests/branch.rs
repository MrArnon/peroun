mod scm_support;

use std::fs;
use std::path::Path;

use peroun_git::branch::{self, Branch, MAX_BRANCH_BYTES, MAX_BRANCHES_SHOWN};
use peroun_git::state::{self, Operation};
use peroun_git::step::StepCancel;
use scm_support::{Sandbox, done, not_done};

fn short(s: &Sandbox, repo: &Path) -> String {
    s.ok(repo, &["rev-parse", "--short", "HEAD"])
}

fn find<'a>(list: &'a [Branch], name: &str, remote: bool) -> Option<&'a Branch> {
    list.iter().find(|b| {
        b.remote == remote
            && (b.name == name || (remote && b.name.rsplit_once('/').map(|(_, n)| n) == Some(name)))
    })
}

#[test]
fn repo_state_reads_branch_upstream_and_counts() {
    let s = Sandbox::new();
    let (bare, repo) = s.tracked();
    s.advance_remote(&bare, "main", 1);
    s.commit_file(&repo, "l1.txt", "1\n", "local one");
    s.commit_file(&repo, "l2.txt", "2\n", "local two\n\nwith a body");
    s.ok(&repo, &["fetch", "-q", "origin"]);

    let st = state::read(&s.git, &repo).unwrap();
    assert!(st.repo && !st.unborn);
    assert_eq!(st.branch.as_deref(), Some("main"));
    assert_eq!(st.head, Some(short(&s, &repo)));
    assert_eq!(st.upstream.as_deref(), Some("origin/main"));
    assert_eq!((st.ahead, st.behind), (2, 1), "ahead and behind swapped");
    assert_eq!(st.remotes, vec!["origin".to_string()]);
    assert!(st.operation.is_none());
    assert_eq!(
        st.last_message.as_deref().map(str::trim_end),
        Some("local two\n\nwith a body")
    );
    assert!(st.merge_message.is_none());

    s.ok(&repo, &["switch", "-q", "-c", "no-upstream"]);
    let st = state::read(&s.git, &repo).unwrap();
    assert_eq!(st.branch.as_deref(), Some("no-upstream"));
    assert!(st.upstream.is_none());
    assert_eq!((st.ahead, st.behind), (0, 0));

    let outside = s.root.join("not-a-repo");
    fs::create_dir_all(&outside).unwrap();
    let st = state::read(&s.git, &outside).unwrap();
    assert!(!st.repo);
}

#[test]
fn repo_state_names_an_operation_in_progress() {
    let s = Sandbox::new();
    let repo = s.repo("repo");
    s.commit_file(&repo, "o.txt", "base\n", "base");
    s.ok(&repo, &["switch", "-q", "-c", "other"]);
    s.commit_file(&repo, "o.txt", "theirs\n", "theirs");
    s.ok(&repo, &["switch", "-q", "main"]);
    s.commit_file(&repo, "o.txt", "ours\n", "ours");
    let merge = s.run(&repo, &["merge", "--no-edit", "other"]);
    assert!(!merge.status.success(), "the merge should conflict");

    let st = state::read(&s.git, &repo).unwrap();
    assert!(matches!(st.operation, Some(Operation::Merge)));
    let prepared = st.merge_message.expect("git's prepared message");
    assert!(prepared.contains("Merge branch 'other'"), "{prepared}");
    s.ok(&repo, &["merge", "--abort"]);
    assert!(state::read(&s.git, &repo).unwrap().operation.is_none());

    let pick = s.run(&repo, &["cherry-pick", "other"]);
    assert!(!pick.status.success(), "the cherry-pick should conflict");
    let st = state::read(&s.git, &repo).unwrap();
    assert!(matches!(st.operation, Some(Operation::CherryPick)));
    s.ok(&repo, &["cherry-pick", "--abort"]);

    let rebase = s.run(&repo, &["rebase", "other"]);
    assert!(!rebase.status.success(), "the rebase should conflict");
    let st = state::read(&s.git, &repo).unwrap();
    assert!(matches!(st.operation, Some(Operation::Rebase)));
    s.ok(&repo, &["rebase", "--abort"]);
}

#[test]
fn detached_and_unborn_heads() {
    let s = Sandbox::new();
    let repo = s.repo("repo");
    s.commit_file(&repo, "a.txt", "a\n", "first");
    s.commit_file(&repo, "b.txt", "b\n", "second");
    s.ok(&repo, &["switch", "-q", "--detach", "HEAD~1"]);
    let st = state::read(&s.git, &repo).unwrap();
    assert!(st.repo && !st.unborn);
    assert!(st.branch.is_none());
    assert_eq!(st.head, Some(short(&s, &repo)));
    assert_eq!(st.last_message.as_deref().map(str::trim_end), Some("first"));

    let fresh = s.repo("fresh");
    let st = state::read(&s.git, &fresh).unwrap();
    assert!(st.repo && st.unborn);
    assert_eq!(st.branch.as_deref(), Some("main"));
    assert!(st.head.is_none() && st.last_message.is_none() && st.upstream.is_none());
    assert_eq!((st.ahead, st.behind), (0, 0));
}

fn make_refs(s: &Sandbox, repo: &Path, refs: &[String]) {
    let head = s.head(repo);
    let input: String = refs
        .iter()
        .map(|r| format!("create {r} {head}\n"))
        .collect();
    let out = s.run_input(repo, &["update-ref", "--stdin"], &input);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn branches_are_listed_and_capped() {
    assert_eq!(MAX_BRANCHES_SHOWN, 200);
    assert_eq!(MAX_BRANCH_BYTES, 255);
    let s = Sandbox::new();
    let bare = s.bare("remote.git");
    let repo = s.repo("repo");
    s.commit_file(&repo, "a.txt", "a\n", "first");
    s.ok(&repo, &["remote", "add", "origin", &bare.to_string_lossy()]);
    let mut refs: Vec<String> = (0..150)
        .map(|i| format!("refs/heads/local-{i:03}"))
        .collect();
    refs.extend((0..49).map(|i| format!("refs/remotes/origin/remote-{i:03}")));
    refs.push("refs/remotes/origin/main".to_string());
    make_refs(&s, &repo, &refs);
    s.ok(
        &repo,
        &[
            "symbolic-ref",
            "refs/remotes/origin/HEAD",
            "refs/remotes/origin/main",
        ],
    );

    let list = branch::list(&s.git, &repo).unwrap();
    assert_eq!(list.branches.len(), 200);
    assert!(!list.truncated);
    let current: Vec<&Branch> = list.branches.iter().filter(|b| b.current).collect();
    assert_eq!(current.len(), 1);
    assert_eq!(current[0].name, "main");
    assert!(!current[0].remote);
    assert_eq!(list.branches.iter().filter(|b| b.remote).count(), 49);
    assert!(find(&list.branches, "remote-000", true).is_some());
    assert!(find(&list.branches, "local-149", false).is_some());
    assert!(
        find(&list.branches, "main", true).is_none(),
        "a remote branch with a local one"
    );
    assert!(find(&list.branches, "HEAD", true).is_none());

    make_refs(&s, &repo, &["refs/remotes/origin/remote-049".to_string()]);
    let list = branch::list(&s.git, &repo).unwrap();
    assert_eq!(list.branches.len(), 200);
    assert!(list.truncated);

    // Loose refs this long pass the Windows path limit.
    #[cfg(not(windows))]
    {
        let long = s.repo("long-names");
        s.commit_file(&long, "a.txt", "a\n", "first");
        let fits = format!("{}/{}", "a".repeat(200), "b".repeat(54));
        let past = format!("{}/{}", "a".repeat(200), "c".repeat(55));
        assert_eq!((fits.len(), past.len()), (255, 256));
        make_refs(
            &s,
            &long,
            &[format!("refs/heads/{fits}"), format!("refs/heads/{past}")],
        );
        let list = branch::list(&s.git, &long).unwrap();
        assert!(list.branches.iter().any(|b| b.name == fits));
        assert!(!list.branches.iter().any(|b| b.name == past));
        assert!(!list.truncated);
    }
}

#[test]
fn remote_branches_switch_with_track() {
    let s = Sandbox::new();
    let (bare, repo) = s.tracked();
    let pusher = s.clone_of(&bare, "pusher");
    let tip = s.commit_file(&pusher, "f.txt", "f\n", "feature work");
    s.ok(
        &pusher,
        &["push", "-q", "origin", "HEAD:refs/heads/feature"],
    );
    s.ok(&repo, &["fetch", "-q", "origin"]);

    let list = branch::list(&s.git, &repo).unwrap();
    let main = find(&list.branches, "main", false).unwrap();
    assert_eq!(main.upstream.as_deref(), Some("origin/main"));
    let feature = find(&list.branches, "feature", true).expect("the remote branch is listed");
    done(branch::switch(
        &s.git,
        &repo,
        feature,
        &StepCancel::default(),
    ));
    assert_eq!(s.ok(&repo, &["symbolic-ref", "--short", "HEAD"]), "feature");
    assert_eq!(
        s.ok(&repo, &["rev-parse", "--abbrev-ref", "feature@{upstream}"]),
        "origin/feature"
    );
    assert_eq!(s.head(&repo), tip);
}

#[test]
fn switch_refuses_over_local_changes_with_git_s_output() {
    let s = Sandbox::new();
    let repo = s.repo("repo");
    s.commit_file(&repo, "o.txt", "base\n", "base");
    s.ok(&repo, &["switch", "-q", "-c", "other"]);
    s.commit_file(&repo, "o.txt", "other\n", "other");
    s.ok(&repo, &["switch", "-q", "main"]);
    fs::write(repo.join("o.txt"), "mine, unsaved\n").unwrap();

    let list = branch::list(&s.git, &repo).unwrap();
    let other = find(&list.branches, "other", false).unwrap();
    let output = not_done(branch::switch(&s.git, &repo, other, &StepCancel::default()));
    let expected = &scm_support::fixture_lines("switchOverLocalChanges")[0];
    assert!(output.contains(expected.as_str()), "{output}");
    assert!(output.contains("o.txt"), "{output}");
    assert_eq!(s.ok(&repo, &["symbolic-ref", "--short", "HEAD"]), "main");
    assert_eq!(
        fs::read_to_string(repo.join("o.txt")).unwrap(),
        "mine, unsaved\n"
    );
}
