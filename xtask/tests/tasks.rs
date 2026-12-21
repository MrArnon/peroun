use std::fs;
use std::path::{Path, PathBuf};

use tempfile::TempDir;
use xtask::{Status, TaskError, TaskFile, load_tasks, render_progress};

fn write_task(
    dir: &Path,
    file: &str,
    id: &str,
    plan: &str,
    status: &str,
    deps: &[&str],
    test_commit: Option<&str>,
    feat_commit: Option<&str>,
) -> PathBuf {
    let quote = |c: Option<&str>| c.map_or("null".to_string(), |v| format!("\"{v}\""));
    let text = format!(
        "---\nid: {id}\ntitle: \"Title of {id}\"\nplan: {plan}\nstatus: {status}\ndepends_on: [{}]\ntest_commit: {}\nfeat_commit: {}\n---\n\n# {id}\n\nBody text.\n",
        deps.join(", "),
        quote(test_commit),
        quote(feat_commit),
    );
    let path = dir.join(file);
    fs::write(&path, text).unwrap();
    path
}

fn task(id: &str, title: &str, plan: &str, status: Status, deps: &[&str], file: &str) -> TaskFile {
    TaskFile {
        id: id.to_string(),
        title: title.to_string(),
        plan: plan.to_string(),
        status,
        depends_on: deps.iter().map(|d| d.to_string()).collect(),
        test_commit: None,
        feat_commit: None,
        path: PathBuf::from("docs/tasks").join(file),
    }
}

#[test]
fn loads_valid_tasks() {
    let tmp = TempDir::new().unwrap();
    let first = write_task(
        tmp.path(),
        "P1-T01.md",
        "P1-T01",
        "plan-1-foundation",
        "done",
        &[],
        Some("aaa111"),
        Some("bbb222"),
    );
    let second = write_task(
        tmp.path(),
        "P1-T02.md",
        "P1-T02",
        "plan-1-foundation",
        "in-progress",
        &["P1-T01", "P1-S1"],
        None,
        None,
    );
    write_task(
        tmp.path(),
        "P1-S1.md",
        "P1-S1",
        "plan-1-foundation",
        "planned",
        &[],
        None,
        None,
    );

    let tasks = load_tasks(tmp.path()).unwrap();
    assert_eq!(tasks.len(), 3);

    let t1 = tasks.iter().find(|t| t.id == "P1-T01").unwrap();
    assert_eq!(t1.title, "Title of P1-T01");
    assert_eq!(t1.plan, "plan-1-foundation");
    assert_eq!(t1.status, Status::Done);
    assert!(t1.depends_on.is_empty());
    assert_eq!(t1.test_commit.as_deref(), Some("aaa111"));
    assert_eq!(t1.feat_commit.as_deref(), Some("bbb222"));
    assert_eq!(t1.path, first);

    let t2 = tasks.iter().find(|t| t.id == "P1-T02").unwrap();
    assert_eq!(t2.status, Status::InProgress);
    assert_eq!(
        t2.depends_on,
        vec!["P1-T01".to_string(), "P1-S1".to_string()]
    );
    assert_eq!(t2.test_commit, None);
    assert_eq!(t2.feat_commit, None);
    assert_eq!(t2.path, second);

    let s1 = tasks.iter().find(|t| t.id == "P1-S1").unwrap();
    assert_eq!(s1.status, Status::Planned);
}

#[test]
fn collects_all_errors() {
    let tmp = TempDir::new().unwrap();
    write_task(
        tmp.path(),
        "a.md",
        "P1-T01",
        "plan-1",
        "todo",
        &[],
        None,
        None,
    );
    write_task(
        tmp.path(),
        "b.md",
        "P1-T01",
        "plan-1",
        "todo",
        &[],
        None,
        None,
    );
    write_task(
        tmp.path(),
        "c.md",
        "P1-T03",
        "plan-1",
        "todo",
        &["P9-T09"],
        None,
        None,
    );
    write_task(
        tmp.path(),
        "d.md",
        "bogus",
        "plan-1",
        "todo",
        &[],
        None,
        None,
    );
    fs::write(tmp.path().join("e.md"), "no front matter here\n").unwrap();

    let errors = load_tasks(tmp.path()).unwrap_err();

    assert!(errors.contains(&TaskError::DuplicateId("P1-T01".to_string())));
    assert!(errors.contains(&TaskError::UnknownDependency {
        id: "P1-T03".to_string(),
        dep: "P9-T09".to_string(),
    }));
    assert!(errors.contains(&TaskError::BadIdFormat("bogus".to_string())));
    assert!(
        errors.iter().any(
            |e| matches!(e, TaskError::Parse { path, .. } if *path == tmp.path().join("e.md"))
        )
    );
}

#[test]
fn rejects_bad_id() {
    for bad in [
        "P1-T1", "p1-t01", "P1-T001", "P1-S10", "T01", "P-T01", "P1-X01",
    ] {
        let tmp = TempDir::new().unwrap();
        write_task(tmp.path(), "one.md", bad, "plan-1", "todo", &[], None, None);
        let errors = load_tasks(tmp.path()).unwrap_err();
        assert_eq!(
            errors,
            vec![TaskError::BadIdFormat(bad.to_string())],
            "id {bad}"
        );
    }

    for good in ["P1-T01", "P12-T99", "P3-S1"] {
        let tmp = TempDir::new().unwrap();
        write_task(
            tmp.path(),
            "one.md",
            good,
            "plan-1",
            "todo",
            &[],
            None,
            None,
        );
        assert!(load_tasks(tmp.path()).is_ok(), "id {good}");
    }
}

#[test]
fn unknown_dependency() {
    let tmp = TempDir::new().unwrap();
    write_task(
        tmp.path(),
        "a.md",
        "P1-T01",
        "plan-1",
        "todo",
        &[],
        None,
        None,
    );
    write_task(
        tmp.path(),
        "b.md",
        "P1-T02",
        "plan-1",
        "todo",
        &["P1-T01", "P1-T99"],
        None,
        None,
    );

    let errors = load_tasks(tmp.path()).unwrap_err();

    assert_eq!(
        errors,
        vec![TaskError::UnknownDependency {
            id: "P1-T02".to_string(),
            dep: "P1-T99".to_string(),
        }]
    );
}

#[test]
fn dependency_cycle() {
    let tmp = TempDir::new().unwrap();
    write_task(
        tmp.path(),
        "a.md",
        "P1-T01",
        "plan-1",
        "todo",
        &["P1-T02"],
        None,
        None,
    );
    write_task(
        tmp.path(),
        "b.md",
        "P1-T02",
        "plan-1",
        "todo",
        &["P1-T03"],
        None,
        None,
    );
    write_task(
        tmp.path(),
        "c.md",
        "P1-T03",
        "plan-1",
        "todo",
        &["P1-T01"],
        None,
        None,
    );
    write_task(
        tmp.path(),
        "d.md",
        "P1-T04",
        "plan-1",
        "todo",
        &["P1-T01"],
        None,
        None,
    );

    let errors = load_tasks(tmp.path()).unwrap_err();

    let cycle = errors
        .iter()
        .find_map(|e| match e {
            TaskError::DependencyCycle(ids) => Some(ids.clone()),
            _ => None,
        })
        .expect("a DependencyCycle error");
    for id in ["P1-T01", "P1-T02", "P1-T03"] {
        assert!(
            cycle.contains(&id.to_string()),
            "cycle {cycle:?} lacks {id}"
        );
    }
    assert!(!cycle.contains(&"P1-T04".to_string()));
}

#[test]
fn done_requires_feat_commit_only() {
    let tmp = TempDir::new().unwrap();
    write_task(
        tmp.path(),
        "a.md",
        "P1-T01",
        "plan-1",
        "done",
        &[],
        Some("abc123"),
        None,
    );
    let errors = load_tasks(tmp.path()).unwrap_err();
    assert_eq!(
        errors,
        vec![TaskError::DoneWithoutFeatCommit("P1-T01".to_string())]
    );

    let tmp = TempDir::new().unwrap();
    write_task(
        tmp.path(),
        "a.md",
        "P1-T01",
        "plan-1",
        "done",
        &[],
        None,
        Some("def456"),
    );
    let tasks = load_tasks(tmp.path()).unwrap();
    assert_eq!(tasks.len(), 1);
    assert_eq!(tasks[0].status, Status::Done);
    assert_eq!(tasks[0].test_commit, None);

    let tmp = TempDir::new().unwrap();
    write_task(
        tmp.path(),
        "a.md",
        "P1-T01",
        "plan-1",
        "done",
        &[],
        Some("abc123"),
        Some("def456"),
    );
    write_task(
        tmp.path(),
        "b.md",
        "P1-T02",
        "plan-1",
        "todo",
        &[],
        None,
        None,
    );
    assert!(load_tasks(tmp.path()).is_ok());
}

#[test]
fn ignores_readme() {
    let tmp = TempDir::new().unwrap();
    fs::write(
        tmp.path().join("README.md"),
        "# Tasks\n\n<!-- progress:start -->\n<!-- progress:end -->\n",
    )
    .unwrap();
    write_task(
        tmp.path(),
        "P1-T01.md",
        "P1-T01",
        "plan-1",
        "todo",
        &[],
        None,
        None,
    );

    let tasks = load_tasks(tmp.path()).unwrap();

    assert_eq!(tasks.len(), 1);
    assert_eq!(tasks[0].id, "P1-T01");
}

fn sample_tasks() -> Vec<TaskFile> {
    vec![
        task(
            "P2-T01",
            "Second plan task",
            "plan-2-core",
            Status::Done,
            &[],
            "P2-T01-core.md",
        ),
        task(
            "P1-T02",
            "Quality gate",
            "plan-1-foundation",
            Status::Todo,
            &["P1-T01", "P1-S1"],
            "P1-T02-gate.md",
        ),
        task(
            "P10-T01",
            "Late task",
            "plan-10-late",
            Status::Blocked,
            &["P2-T01"],
            "P10-T01-late.md",
        ),
        task(
            "P1-T01",
            "Skeleton",
            "plan-1-foundation",
            Status::Done,
            &[],
            "P1-T01-skeleton.md",
        ),
        task(
            "P1-S1",
            "Spike",
            "plan-1-foundation",
            Status::InProgress,
            &[],
            "P1-S1-spike.md",
        ),
    ]
}

#[test]
fn progress_table_sorted_and_counted() {
    let expected = "\
| Id | Title | Plan | Status | Depends on |
| --- | --- | --- | --- | --- |
| [P1-S1](P1-S1-spike.md) | Spike | plan-1-foundation | in-progress | — |
| [P1-T01](P1-T01-skeleton.md) | Skeleton | plan-1-foundation | done | — |
| [P1-T02](P1-T02-gate.md) | Quality gate | plan-1-foundation | todo | P1-T01, P1-S1 |
| [P10-T01](P10-T01-late.md) | Late task | plan-10-late | blocked | P2-T01 |
| [P2-T01](P2-T01-core.md) | Second plan task | plan-2-core | done | — |

- Plan 1: 1/3 done
- Plan 2: 1/1 done
- Plan 10: 0/1 done
";
    assert_eq!(render_progress(&sample_tasks()), expected);
}

#[test]
fn progress_render_is_deterministic() {
    let forward = sample_tasks();
    let mut reversed = sample_tasks();
    reversed.reverse();

    let first = render_progress(&forward);
    assert_eq!(first, render_progress(&forward));
    assert_eq!(first, render_progress(&reversed));
    assert!(first.ends_with('\n'));
}
