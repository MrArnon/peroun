//! Release 1.1 across the lanes: source control steps over a real repository and a local bare
//! remote, the system Trash, file links in known folders and sign-out through the built sidecar,
//! each in temporary folders and homes.

#[path = "../../../crates/peroun-git/tests/scm_support/mod.rs"]
mod scm_support;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use peroun_agents::resolve::Launch;
use peroun_edit::files::{SystemTrash, Trash};
use peroun_git::step::StepCancel;
use peroun_lib::agents::signin::sign_out_with;
use peroun_lib::editor::DiffSide;
use peroun_lib::editor::consent::FakeConsent;
use peroun_lib::editor::git::git_file_diff_side_with;
use peroun_lib::editor::scm::{
    FailCode, GitStep, HunkStep, StepDeps, git_commit_with, git_discard_with, git_hunk_with,
    git_push_with, git_repo_state_with,
};
use peroun_lib::{AgentHost, OpenAction, ResolvedPaths, SidecarSpec, entry_facts, open_action};
use peroun_lib::{PathRefusal, resolve_path};
use scm_support::{Sandbox, hook};
use serde_json::{Value, json};

fn with<T>(
    s: &Sandbox,
    repo: &Path,
    consent: &FakeConsent,
    trash: &dyn Trash,
    f: impl FnOnce(&StepDeps<'_>) -> T,
) -> T {
    let known = vec![repo.to_path_buf()];
    let cancel = StepCancel::default();
    let deps = StepDeps {
        known: &known,
        git: &s.git,
        consent,
        trash,
        cancel: &cancel,
    };
    f(&deps)
}

fn cwd(repo: &Path) -> String {
    repo.to_string_lossy().into_owned()
}

fn unique(stem: &str) -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    format!("peroun-fake-{stem}-{}-{nanos}", std::process::id())
}

fn done(result: Result<GitStep, String>, what: &str) -> Option<String> {
    match result {
        Ok(GitStep::Done { summary, .. }) => summary,
        Ok(GitStep::Failed { reason, output, .. }) => panic!("{what} failed: {reason}\n{output}"),
        Ok(GitStep::Cancelled) => panic!("{what} was cancelled"),
        Err(e) => panic!("{what} was refused: {e}"),
    }
}

fn failed(
    result: Result<GitStep, String>,
    what: &str,
) -> (FailCode, String, Option<String>, String) {
    match result {
        Ok(GitStep::Failed {
            code,
            reason,
            hook,
            output,
        }) => (code, reason, hook, output),
        Ok(other) => panic!("{what}: expected a failure, got {other:?}"),
        Err(e) => panic!("{what}: refused before git ran: {e}"),
    }
}

fn counts(s: &Sandbox, repo: &Path) -> (u32, u32) {
    let consent = FakeConsent::answering(false);
    let state = with(s, repo, &consent, &SystemTrash, |d| {
        git_repo_state_with(d, &cwd(repo))
    })
    .expect("the state reads");
    (state.ahead, state.behind)
}

// A commit the repository's hook refuses, then the push its `pre-push` refuses, then the push
// that lands on the bare remote.
fn commit_then_push(s: &Sandbox, bare: &Path, repo: &Path, hooks: &Path) {
    let consent = FakeConsent::answering(false);
    let step = |f: &dyn Fn(&StepDeps<'_>) -> Result<GitStep, String>| {
        with(s, repo, &consent, &SystemTrash, |d| f(d))
    };
    fs::write(repo.join("notes.txt"), "fake notes\n").unwrap();
    s.ok(repo, &["add", "-A"]);
    let before = s.head(repo);

    hook(
        hooks,
        "pre-commit",
        "echo 'fake pre-commit says no' >&2\nexit 1",
    );
    let (code, reason, named, output) = failed(
        step(&|d| git_commit_with(d, &cwd(repo), "Fake notes\n", false)),
        "pre-commit",
    );
    assert_eq!(code, FailCode::Hook, "{reason}");
    assert_eq!(named.as_deref(), Some("pre-commit"));
    assert!(reason.contains("pre-commit"), "{reason}");
    assert!(output.contains("fake pre-commit says no"), "{output}");
    assert_eq!(s.head(repo), before, "a refused commit makes none");

    hook(hooks, "pre-commit", "exit 0");
    let said = done(
        step(&|d| git_commit_with(d, &cwd(repo), "Fake notes\n", false)),
        "commit",
    )
    .expect("a commit names what it made");
    let short = s.ok(repo, &["rev-parse", "--short", "HEAD"]);
    assert!(
        said.contains(&short) && said.contains("Fake notes"),
        "{said}"
    );
    assert_eq!(counts(s, repo), (1, 0), "one commit to push");

    hook(
        hooks,
        "pre-push",
        "echo 'fake pre-push says no' >&2\nexit 1",
    );
    let (code, reason, named, output) =
        failed(step(&|d| git_push_with(d, &cwd(repo), None)), "pre-push");
    assert_eq!(code, FailCode::Hook, "{reason}");
    assert_eq!(
        named.as_deref(),
        Some("pre-push"),
        "the answer names the hook"
    );
    assert!(reason.contains("pre-push"), "{reason}");
    assert!(output.contains("fake pre-push says no"), "{output}");
    assert_ne!(s.remote_ref(bare, "main"), Some(s.head(repo)));
    assert_eq!(counts(s, repo), (1, 0), "still to push");

    hook(hooks, "pre-push", "exit 0");
    done(step(&|d| git_push_with(d, &cwd(repo), None)), "push");
    assert_eq!(s.remote_ref(bare, "main"), Some(s.head(repo)));
    assert_eq!(counts(s, repo), (0, 0), "the counts read 0 and 0");
}

#[test]
fn commit_and_push_with_a_failing_hook_end_to_end() {
    let s = Sandbox::new();
    let (bare, repo) = s.tracked();
    let hooks = repo.join(".git").join("hooks");
    commit_then_push(&s, &bare, &repo, &hooks);
}

#[cfg(windows)]
#[test]
fn windows_commit_with_a_hook_end_to_end() {
    let s = Sandbox::new();
    let (bare, repo) = s.tracked();
    let hooks = repo.join(".git").join("hooks");
    commit_then_push(&s, &bare, &repo, &hooks);

    // A hook that writes beside the repository runs through git's own shell.
    let marker = s.root.join("fake-hook-ran.txt");
    let script = format!(
        "printf ran > '{}'\nexit 0",
        marker.to_string_lossy().replace('\\', "/")
    );
    hook(&hooks, "pre-commit", &script);
    fs::write(repo.join("more.txt"), "fake more\r\n").unwrap();
    s.ok(&repo, &["add", "-A"]);
    let consent = FakeConsent::answering(false);
    let said = with(&s, &repo, &consent, &SystemTrash, |d| {
        done(
            git_commit_with(d, &cwd(&repo), "Fake more\r\n", false),
            "commit",
        )
    })
    .expect("a commit names what it made");
    assert!(said.contains("Fake more"), "{said}");
    assert_eq!(fs::read_to_string(&marker).unwrap(), "ran");
    assert_eq!(counts(&s, &repo), (1, 0));
}

fn thirty(changed: &[(usize, &str)]) -> String {
    (1..=30)
        .map(|n| {
            changed
                .iter()
                .find(|(at, _)| *at == n)
                .map_or_else(|| format!("fake line {n}\n"), |(_, t)| format!("{t}\n"))
        })
        .collect()
}

fn side_ids(s: &Sandbox, repo: &Path, side: DiffSide) -> Vec<String> {
    let known = vec![repo.to_path_buf()];
    let diff = git_file_diff_side_with(&cwd(repo), "notes.txt", side, &known, &s.git)
        .expect("the side diff answers");
    serde_json::to_value(diff).unwrap()["hunks"]
        .as_array()
        .map(|hunks| {
            hunks
                .iter()
                .map(|h| h["id"].as_str().expect("a hunk has an id").to_string())
                .collect()
        })
        .unwrap_or_default()
}

#[test]
fn stage_a_hunk_by_its_shown_id_end_to_end() {
    let s = Sandbox::new();
    let repo = s.repo("repo");
    s.commit_file(&repo, "notes.txt", &thirty(&[]), "first");
    for (key, value) in [("diff.noprefix", "true"), ("diff.relative", "true")] {
        s.ok(&repo, &["config", key, value]);
    }
    fs::write(
        repo.join("notes.txt"),
        thirty(&[(3, "fake line three, edited"), (26, "fake line 26, edited")]),
    )
    .unwrap();

    let shown = side_ids(&s, &repo, DiffSide::Unstaged);
    assert_eq!(shown.len(), 2, "two hunks shown: {shown:?}");
    assert!(side_ids(&s, &repo, DiffSide::Staged).is_empty());

    let consent = FakeConsent::answering(false);
    let stage = |index: usize, id: &str| {
        with(&s, &repo, &consent, &SystemTrash, |d| {
            git_hunk_with(d, &cwd(&repo), "notes.txt", index, id, HunkStep::Stage)
        })
    };
    let (code, ..) = failed(stage(1, &shown[0]), "another hunk's id");
    assert_eq!(code, FailCode::Changed);
    assert!(
        side_ids(&s, &repo, DiffSide::Staged).is_empty(),
        "nothing staged"
    );

    done(stage(1, &shown[1]), "stage the second hunk");
    let staged = s.ok(
        &repo,
        &["diff", "--cached", "--no-prefix", "--", "notes.txt"],
    );
    assert!(staged.contains("+fake line 26, edited"), "{staged}");
    assert!(!staged.contains("fake line three"), "{staged}");
    assert_eq!(
        side_ids(&s, &repo, DiffSide::Staged),
        vec![shown[1].clone()]
    );
    assert_eq!(
        side_ids(&s, &repo, DiffSide::Unstaged),
        vec![shown[0].clone()]
    );

    let (code, ..) = failed(stage(1, &shown[1]), "the staged hunk again");
    assert_eq!(code, FailCode::Changed, "no second hunk is left");
    assert!(consent.asked().is_empty(), "staging asks nothing");
}

#[test]
fn a_discard_uses_the_system_trash_end_to_end() {
    if std::env::var("PEROUN_SYSTEM_TRASH_TESTS").as_deref() != Ok("1") {
        eprintln!(
            "a_discard_uses_the_system_trash_end_to_end skipped: PEROUN_SYSTEM_TRASH_TESTS is not \
             1; the system Trash is used only in the Linux gate's container and on the hosted \
             runners"
        );
        return;
    }
    let s = Sandbox::new();
    let repo = s.repo("repo");
    let name = format!("{}.txt", unique("discard"));
    s.commit_file(&repo, &name, "fake committed\n", "first");
    let file = repo.join(&name);
    fs::write(&file, "fake edited\n").unwrap();
    let paths = vec![name.clone()];

    let no = FakeConsent::answering(false);
    let answer = with(&s, &repo, &no, &SystemTrash, |d| {
        git_discard_with(d, &cwd(&repo), &paths)
    });
    assert!(matches!(answer, Ok(GitStep::Cancelled)), "{answer:?}");
    assert_eq!(fs::read_to_string(&file).unwrap(), "fake edited\n");

    let yes = FakeConsent::answering(true);
    done(
        with(&s, &repo, &yes, &SystemTrash, |d| {
            git_discard_with(d, &cwd(&repo), &paths)
        }),
        "discard",
    );
    let asked = yes.asked();
    assert_eq!(asked.len(), 1, "{asked:?}");
    assert!(
        asked[0].starts_with(&format!("Discard changes to {name}?")),
        "{asked:?}"
    );
    assert!(
        asked[0].contains("The current file goes to the Trash"),
        "{asked:?}"
    );
    assert_eq!(fs::read_to_string(&file).unwrap(), "fake committed\n");
    assert_eq!(
        s.ok(&repo, &["status", "--porcelain"]),
        "",
        "the work tree is restored"
    );
    match trash_holds(&name, &file) {
        Some(found) => assert!(found, "the system Trash does not hold {name}"),
        None => eprintln!("the system Trash is not readable here; only the restore is checked"),
    }
}

// Whether the system Trash holds an item named `name`; None when no Trash is readable here.
#[cfg(target_os = "macos")]
fn trash_holds(name: &str, _original: &Path) -> Option<bool> {
    let home = std::env::var_os("HOME")?;
    let entries = fs::read_dir(Path::new(&home).join(".Trash")).ok()?;
    Some(
        entries
            .filter_map(Result::ok)
            .any(|e| e.file_name().to_string_lossy().contains(name)),
    )
}

#[cfg(all(unix, not(target_os = "macos")))]
fn trash_holds(name: &str, original: &Path) -> Option<bool> {
    use std::os::unix::fs::MetadataExt;

    let uid = fs::metadata(original.parent()?).ok()?.uid();
    let mut roots = Vec::new();
    match std::env::var_os("XDG_DATA_HOME").filter(|v| !v.is_empty()) {
        Some(data) => roots.push(PathBuf::from(data).join("Trash")),
        None => {
            if let Some(home) = std::env::var_os("HOME") {
                roots.push(Path::new(&home).join(".local/share/Trash"));
            }
        }
    }
    for top in original.ancestors().skip(1) {
        roots.push(top.join(format!(".Trash-{uid}")));
        roots.push(top.join(".Trash").join(uid.to_string()));
    }
    let mut readable = false;
    let mut found = false;
    for info in roots.iter().map(|r| r.join("info")) {
        let Ok(entries) = fs::read_dir(&info) else {
            continue;
        };
        readable = true;
        found |= entries.filter_map(Result::ok).any(|e| {
            fs::read_to_string(e.path()).is_ok_and(|t| {
                t.lines()
                    .any(|l| l.starts_with("Path=") && l.contains(name))
            })
        });
    }
    readable.then_some(found)
}

#[cfg(windows)]
fn trash_holds(name: &str, original: &Path) -> Option<bool> {
    let text = original.to_string_lossy().into_owned();
    let text = text.strip_prefix(r"\\?\").unwrap_or(&text).to_string();
    let drive = text.get(..2).filter(|d| d.ends_with(':'))?;
    let bin = PathBuf::from(format!(r"{drive}\$Recycle.Bin"));
    let wide: Vec<u8> = name.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let mut readable = false;
    let mut found = false;
    for folder in fs::read_dir(&bin).ok()?.filter_map(Result::ok) {
        let Ok(entries) = fs::read_dir(folder.path()) else {
            continue;
        };
        readable = true;
        found |= entries.filter_map(Result::ok).any(|e| {
            e.file_name().to_string_lossy().starts_with("$I")
                && fs::read(e.path()).is_ok_and(|b| b.windows(wide.len()).any(|w| w == wide))
        });
    }
    readable.then_some(found)
}

fn canonical(path: &Path) -> PathBuf {
    let real = fs::canonicalize(path).unwrap();
    let text = real.to_string_lossy().into_owned();
    text.strip_prefix(r"\\?\")
        .map_or_else(|| real.clone(), PathBuf::from)
}

fn write(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

#[test]
fn a_link_outside_the_session_in_a_known_folder_opens_end_to_end() {
    let tmp = tempfile::tempdir().unwrap();
    let base = canonical(tmp.path());
    let session = base.join("fake-session");
    let other = base.join("fake-known");
    let elsewhere = base.join("fake-elsewhere");
    let plan = other.join("notes").join("plan.md");
    write(&session.join("src").join("main.rs"), "fake main\n");
    write(&plan, "fake plan\n");
    write(&elsewhere.join("report.md"), "fake report\n");
    let known = vec![session.clone(), other.clone()];
    let links = ResolvedPaths::new(16);
    let session_text = cwd(&session);
    let ask = |path: &str| {
        resolve_path(
            &links,
            [session_text.as_str()],
            &known,
            Some(base.as_path()),
            &session_text,
            path,
        )
    };

    assert_eq!(
        links.check(&cwd(&plan)),
        Err(PathRefusal::NotResolved),
        "nothing opens before the reply shows it"
    );
    let shown = ask(&cwd(&plan))
        .expect("the session folder is live")
        .expect("a path in the second known folder resolves");
    assert_eq!(canonical(Path::new(&shown)), canonical(&plan));

    let (real, root) = links
        .check_with_root(&shown)
        .expect("the remembered path opens");
    assert_eq!(
        canonical(&root),
        canonical(&other),
        "found in the second folder"
    );
    // As the open command decides: on the plain path, without a verbatim prefix.
    let real = canonical(&real);
    let meta = fs::metadata(&real).unwrap();
    assert_eq!(
        open_action(&real, entry_facts(&real, &meta)),
        OpenAction::Open,
        "a Markdown file opens with its app"
    );

    let relative = format!("..{}fake-known/notes/plan.md", std::path::MAIN_SEPARATOR);
    assert_eq!(
        ask(&relative),
        Ok(None),
        "a relative path stays in the session"
    );
    assert_eq!(
        ask(&cwd(&elsewhere.join("report.md"))),
        Ok(None),
        "outside every known folder it stays text"
    );
    assert_eq!(
        links.check(&cwd(&elsewhere.join("report.md"))),
        Err(PathRefusal::NotResolved)
    );

    fs::remove_file(&plan).unwrap();
    assert_eq!(links.check(&shown), Err(PathRefusal::NotFound));
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(elsewhere.join("report.md"), &plan).unwrap();
        assert_eq!(
            links.check(&shown),
            Err(PathRefusal::Outside),
            "a link swapped in after the reply does not open"
        );
    }
}

fn node() -> PathBuf {
    let path = std::env::var_os("PATH").expect("PATH is not set");
    std::env::split_paths(&path)
        .map(|d| d.join(if cfg!(windows) { "node.exe" } else { "node" }))
        .find(|c| c.is_file())
        .expect("node not found on PATH")
}

fn repo_root() -> PathBuf {
    canonical(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
}

// The sidecar built from its sources into a folder under the repository, so its imports resolve
// from the repository's own packages.
fn built_sidecar(root: &Path) -> tempfile::TempDir {
    let target = PathBuf::from(env!("CARGO_TARGET_TMPDIR"));
    let base = if canonical_or(&target).starts_with(root) {
        target
    } else {
        root.join("target").join("tmp")
    };
    fs::create_dir_all(&base).unwrap();
    let out = tempfile::Builder::new()
        .prefix("peroun-e2e-sidecar-")
        .tempdir_in(&base)
        .unwrap();
    // The built files are ES modules; say so, so node does not guess and reparse them.
    fs::write(out.path().join("package.json"), r#"{"type":"module"}"#).unwrap();
    let tsc = root.join("node_modules/typescript/bin/tsc");
    assert!(tsc.is_file(), "run `npm ci` in the repository root first");
    let built = Command::new(node())
        .arg(&tsc)
        .arg("-p")
        .arg(root.join("sidecar/tsconfig.json"))
        .arg("--outDir")
        .arg(out.path())
        .args(["--sourceMap", "false"])
        .output()
        .expect("node runs");
    assert!(
        built.status.success(),
        "the sidecar does not build: {}{}",
        String::from_utf8_lossy(&built.stdout),
        String::from_utf8_lossy(&built.stderr)
    );
    out
}

// The host's view of the agent's environment: only the isolated variables, never the owner's.
fn host_env(home: &Path, vars: &[(String, String)]) -> peroun_paths::Env {
    let current = peroun_paths::Env::current();
    let name = |k: &str| {
        if cfg!(windows) {
            k.to_uppercase()
        } else {
            k.to_string()
        }
    };
    let mut kept: std::collections::HashMap<String, String> =
        vars.iter().map(|(k, v)| (name(k), v.clone())).collect();
    if cfg!(windows) {
        for key in ["SYSTEMROOT", "WINDIR"] {
            if let Some(value) = current.vars.get(key) {
                kept.entry(key.to_string()).or_insert_with(|| value.clone());
            }
        }
    }
    peroun_paths::Env {
        os: current.os,
        home: home.to_path_buf(),
        vars: kept,
        path: current.path,
    }
}

fn canonical_or(path: &Path) -> PathBuf {
    fs::canonicalize(path).map_or_else(|_| path.to_path_buf(), |p| canonical(&p))
}

fn agent(root: &Path, name: &str, initialize: Value, log: &Path) -> Launch {
    let scenario = root.join(format!("{name}.json"));
    let body = json!({
        "initialize": initialize,
        "answers": { "logout": {} },
        "log": log.to_string_lossy(),
    });
    fs::write(&scenario, body.to_string()).unwrap();
    let script = repo_root().join("sidecar/tests/fake-account-agent.mjs");
    let args = vec![
        script.to_string_lossy().into_owned(),
        scenario.to_string_lossy().into_owned(),
    ];
    Launch {
        agent_id: format!("custom-{name}"),
        name: name.to_string(),
        program: node(),
        args,
    }
}

fn logouts(log: &Path) -> usize {
    fs::read_to_string(log)
        .unwrap_or_default()
        .lines()
        .filter_map(|l| serde_json::from_str::<Value>(l).ok())
        .filter(|v| v["received"]["method"] == "logout")
        .count()
}

#[test]
fn sign_out_through_the_sidecar_end_to_end() {
    let root = repo_root();
    let sidecar = built_sidecar(&root);
    let tmp = tempfile::tempdir().unwrap();
    let base = canonical(tmp.path());
    let home = base.join("home");
    fs::create_dir_all(&home).unwrap();
    let env: Vec<(String, String)> = peroun_test_tools::isolated_agent_env_with(
        &base.join("agent"),
        peroun_test_tools::IsolationOptions { key: false },
    )
    .into_iter()
    .map(|(k, v)| (k, v.to_string_lossy().into_owned()))
    .collect();
    let agent_env = host_env(&home, &env);
    let host = AgentHost::new(
        SidecarSpec {
            node: Some(node()),
            searched: vec![],
            script: sidecar.path().join("main.js"),
            env,
        },
        |_, _| {},
    )
    .with_request_timeout(Duration::from_secs(30))
    .with_env(agent_env);

    let log = base.join("received.jsonl");
    let declared = json!({
        "protocolVersion": 1,
        "agentInfo": { "name": "fake-account-agent", "version": "0.0.0" },
        "agentCapabilities": { "auth": { "logout": {}, "status": {} } },
        "authMethods": [],
    });
    let launch = agent(&base, "fake-declared", declared, &log);
    let described = host
        .describe_agent(&launch, &home)
        .expect("the sidecar describes the fake agent");
    assert_eq!(described["logout"], true, "{described}");

    let no = FakeConsent::answering(false);
    let answer = sign_out_with(&host, &no, &launch, &home).expect("a sign-out answers");
    assert_eq!(
        serde_json::to_value(answer).unwrap(),
        json!({ "supported": true, "done": false })
    );
    assert_eq!(logouts(&log), 0, "nothing reaches the agent without a yes");
    let asked = no.asked();
    assert_eq!(asked.len(), 1, "{asked:?}");
    assert!(asked[0].contains("fake-declared"), "{asked:?}");

    let yes = FakeConsent::answering(true);
    let answer = sign_out_with(&host, &yes, &launch, &home).expect("a sign-out answers");
    assert_eq!(
        serde_json::to_value(answer).unwrap(),
        json!({ "supported": true, "done": true })
    );
    assert_eq!(logouts(&log), 1, "the agent was asked to sign out once");

    let plain_log = base.join("plain.jsonl");
    let plain = json!({ "protocolVersion": 1, "agentCapabilities": {}, "authMethods": [] });
    let undeclared = agent(&base, "fake-plain", plain, &plain_log);
    let described = host
        .describe_agent(&undeclared, &home)
        .expect("the sidecar describes the fake agent");
    assert_eq!(described["logout"], false, "{described}");
    let yes = FakeConsent::answering(true);
    let answer = sign_out_with(&host, &yes, &undeclared, &home).expect("a sign-out answers");
    assert_eq!(
        serde_json::to_value(answer).unwrap(),
        json!({ "supported": false, "done": false })
    );
    assert!(
        yes.asked().is_empty(),
        "an agent that cannot sign out asks nothing"
    );
    assert_eq!(logouts(&plain_log), 0);
    host.shutdown();
}
