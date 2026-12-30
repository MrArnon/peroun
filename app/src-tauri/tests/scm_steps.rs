use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[cfg(unix)]
use peroun_config::mask::MASK;
use peroun_edit::files::{FileError, Trash};
use peroun_git::stage::MAX_STEP_PATHS;
use peroun_git::step::StepCancel;
use peroun_lib::editor::DiffSide;
use peroun_lib::editor::consent::EditConsent;
use peroun_lib::editor::git::git_file_diff_side_with;
use peroun_lib::editor::scm::{
    FailCode, GitStep, HunkStep, StepDeps, git_discard_with, git_hunk_with, git_stage_with,
    git_unstage_with,
};
use serde_json::Value;
use tempfile::TempDir;

const FOLDERS: &str = "Stage or discard folders file by file from the list";
const SMALLER: &str = "Stage these in smaller groups";
const SUBMODULE: &str = "Discard a submodule's changes inside it";
const CHANGED: &str = "This file changed since it was shown; look again";
const FILE_ACTIONS: &str = "Use the file's own actions";
const BUSY: &str = "Git is busy in this repository; try again";
#[cfg(unix)]
const LINK_REFUSED: &str = "Peroun cannot move this link to the Trash here";
#[cfg(unix)]
const JWT: &str = "eyJGQUtFIjoiMCJ9.eyJGQUtFIjoiMCJ9.RkFLRV9TSUdOQVRVUkU";
#[cfg(unix)]
const BEARER_VALUE: &str = "fake-bearer-value-0001";
const UNSET: [&str; 7] = [
    "GIT_ASKPASS",
    "SSH_ASKPASS",
    "GIT_SSH",
    "GIT_SSH_COMMAND",
    "GIT_DIR",
    "GIT_WORK_TREE",
    "GIT_INDEX_FILE",
];

#[derive(Debug, Clone, PartialEq)]
enum Event {
    Ask {
        names: Vec<String>,
        kept: Vec<String>,
        hunk: bool,
    },
    Trashed(PathBuf),
    Refused(PathBuf),
    Other(&'static str),
}

type Log = Arc<Mutex<Vec<Event>>>;

struct Asker {
    log: Log,
    answer: bool,
}

impl EditConsent for Asker {
    fn confirm_delete(&self, _name: &str, _folder_items: Option<(u32, bool)>) -> bool {
        self.log.lock().unwrap().push(Event::Other("delete"));
        false
    }

    fn confirm_discard(&self, names: &[String], kept: &[String], hunk: bool) -> bool {
        self.log.lock().unwrap().push(Event::Ask {
            names: names.to_vec(),
            kept: kept.to_vec(),
            hunk,
        });
        self.answer
    }

    fn confirm_run(&self, _title: &str, _text: &str) -> bool {
        self.log.lock().unwrap().push(Event::Other("run"));
        false
    }
}

#[derive(Clone, Copy)]
#[cfg_attr(not(unix), allow(dead_code))]
enum Refusal {
    NoTrash,
    Io,
    CrossDevice,
}

// Moves what it is given into its own folder and records the path, or refuses from a call on.
struct FakeTrash {
    dir: PathBuf,
    log: Log,
    refuse_from: Option<usize>,
    refusal: Refusal,
    calls: AtomicUsize,
    stored: Mutex<Vec<(PathBuf, PathBuf)>>,
}

impl Trash for FakeTrash {
    fn delete(&self, path: &Path) -> Result<(), FileError> {
        let n = self.calls.fetch_add(1, Ordering::SeqCst) + 1;
        if self.refuse_from.is_some_and(|from| n >= from) {
            self.log
                .lock()
                .unwrap()
                .push(Event::Refused(path.to_path_buf()));
            return Err(match self.refusal {
                Refusal::NoTrash => FileError::NoTrash,
                Refusal::Io => FileError::Io,
                Refusal::CrossDevice => FileError::CrossDevice,
            });
        }
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        let to = self.dir.join(format!("{n:04}-{name}"));
        fs::rename(path, &to).map_err(|_| FileError::Io)?;
        self.log
            .lock()
            .unwrap()
            .push(Event::Trashed(path.to_path_buf()));
        self.stored.lock().unwrap().push((path.to_path_buf(), to));
        Ok(())
    }
}

impl FakeTrash {
    fn stored(&self, original: &Path) -> PathBuf {
        self.stored
            .lock()
            .unwrap()
            .iter()
            .find(|(from, _)| from == original)
            .map(|(_, to)| to.clone())
            .unwrap_or_else(|| panic!("{} was never trashed", original.display()))
    }
}

fn git_program() -> PathBuf {
    peroun_git::git_program(&peroun_paths::Env::current().path).expect("git not found")
}

// Git for Windows does not take verbatim `\\?\` paths.
fn plain(path: PathBuf) -> PathBuf {
    let text = path.to_string_lossy().into_owned();
    text.strip_prefix(r"\\?\").map_or(path, PathBuf::from)
}

fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

fn strings(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| s.to_string()).collect()
}

struct Rig {
    _tmp: TempDir,
    base: PathBuf,
    repo: PathBuf,
    home: PathBuf,
    real_git: PathBuf,
    // What the steps get: on Unix a wrapper that gives git the temporary home.
    git: PathBuf,
    known: Vec<PathBuf>,
    log: Log,
}

impl Rig {
    fn new() -> Rig {
        let tmp = tempfile::tempdir().unwrap();
        let base = plain(fs::canonicalize(tmp.path()).unwrap());
        let home = base.join("home");
        let repo = base.join("demo-repo");
        fs::create_dir_all(home.join(".config")).unwrap();
        fs::write(home.join(".gitconfig"), "").unwrap();
        fs::create_dir_all(&repo).unwrap();
        fs::create_dir_all(base.join("fake-trash")).unwrap();
        let real_git = git_program();
        let git = wrap(&real_git, &home, &base.join("fake-bin"), None);
        let rig = Rig {
            _tmp: tmp,
            base,
            repo: repo.clone(),
            home,
            real_git,
            git,
            known: vec![repo],
            log: Arc::new(Mutex::new(Vec::new())),
        };
        rig.sh(&["init", "-q", "-b", "main"]);
        for (key, value) in [
            ("user.name", "Fake Person"),
            ("user.email", "fake@example.invalid"),
            ("commit.gpgsign", "false"),
            ("core.autocrlf", "false"),
        ] {
            rig.sh(&["config", key, value]);
        }
        rig
    }

    fn command(&self, dir: &Path) -> Command {
        let mut cmd = Command::new(&self.real_git);
        cmd.current_dir(dir)
            .env("HOME", &self.home)
            .env("USERPROFILE", &self.home)
            .env("XDG_CONFIG_HOME", self.home.join(".config"))
            .env("GIT_CONFIG_GLOBAL", self.home.join(".gitconfig"))
            .env("GIT_CONFIG_NOSYSTEM", "1");
        for name in UNSET {
            cmd.env_remove(name);
        }
        cmd
    }

    fn sh_in(&self, dir: &Path, args: &[&str]) -> String {
        let out = self.command(dir).args(args).output().expect("git runs");
        assert!(
            out.status.success(),
            "git {args:?} failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout).into_owned()
    }

    fn sh(&self, args: &[&str]) -> String {
        self.sh_in(&self.repo, args)
    }

    fn write(&self, rel: &str, body: impl AsRef<[u8]>) {
        let path = self.repo.join(rel);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(path, body).unwrap();
    }

    fn read(&self, rel: &str) -> String {
        fs::read_to_string(self.repo.join(rel)).unwrap()
    }

    fn commit_all(&self) {
        self.sh(&["add", "-A"]);
        self.sh(&["commit", "-q", "-m", "synthetic commit"]);
    }

    fn staged(&self) -> Vec<String> {
        let mut names: Vec<String> = self
            .sh(&["diff", "--cached", "--no-color", "--name-only", "-z"])
            .split('\0')
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .collect();
        names.sort();
        names
    }

    fn index_entry(&self, rel: &str) -> String {
        self.sh(&["ls-files", "-s", "--", rel]).trim().to_string()
    }

    fn cwd(&self) -> String {
        text(&self.repo)
    }

    fn asker(&self, answer: bool) -> Asker {
        Asker {
            log: self.log.clone(),
            answer,
        }
    }

    fn trash(&self) -> FakeTrash {
        self.refusing_trash(None, Refusal::Io)
    }

    fn refusing_trash(&self, refuse_from: Option<usize>, refusal: Refusal) -> FakeTrash {
        FakeTrash {
            dir: self.base.join("fake-trash"),
            log: self.log.clone(),
            refuse_from,
            refusal,
            calls: AtomicUsize::new(0),
            stored: Mutex::new(Vec::new()),
        }
    }

    fn events(&self) -> Vec<Event> {
        self.log.lock().unwrap().clone()
    }

    fn clear(&self) {
        self.log.lock().unwrap().clear();
    }

    fn deps<'a>(
        &'a self,
        consent: &'a Asker,
        trash: &'a FakeTrash,
        cancel: &'a StepCancel,
    ) -> StepDeps<'a> {
        self.deps_with(&self.git, consent, trash, cancel)
    }

    fn deps_with<'a>(
        &'a self,
        git: &'a Path,
        consent: &'a Asker,
        trash: &'a FakeTrash,
        cancel: &'a StepCancel,
    ) -> StepDeps<'a> {
        StepDeps {
            known: &self.known,
            git,
            consent,
            trash,
            cancel,
        }
    }

    // A git that answers `sub` with the given lines and exit code; every other call is git's.
    #[cfg(unix)]
    fn fake_git(&self, sub: &str, lines: &[&str], code: i32) -> PathBuf {
        let dir = self.base.join(format!("fake-bin-{sub}"));
        fs::create_dir_all(&dir).unwrap();
        let said = dir.join("said.txt");
        fs::write(
            &said,
            lines.iter().map(|l| format!("{l}\n")).collect::<String>(),
        )
        .unwrap();
        wrap(&self.real_git, &self.home, &dir, Some((sub, &said, code)))
    }
}

#[cfg(unix)]
fn wrap(git: &Path, home: &Path, dir: &Path, fake: Option<(&str, &Path, i32)>) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    fs::create_dir_all(dir).unwrap();
    let script = dir.join("git");
    let mut body = format!(
        "#!/bin/sh\nHOME='{home}'\nXDG_CONFIG_HOME='{home}/.config'\nGIT_CONFIG_GLOBAL='{home}/.gitconfig'\n\
         GIT_CONFIG_NOSYSTEM=1\nexport HOME XDG_CONFIG_HOME GIT_CONFIG_GLOBAL GIT_CONFIG_NOSYSTEM\n\
         unset GIT_ASKPASS SSH_ASKPASS GIT_SSH GIT_SSH_COMMAND\n",
        home = home.display(),
    );
    if let Some((sub, said, code)) = fake {
        // A patch on standard input is read first, so the writer never meets a closed pipe.
        let drain = if sub == "apply" {
            "cat > /dev/null; "
        } else {
            ""
        };
        body.push_str(&format!(
            "for a in \"$@\"; do if [ \"$a\" = '{sub}' ]; then {drain}cat '{said}' >&2; exit {code}; fi; done\n",
            said = said.display(),
        ));
    }
    body.push_str(&format!("exec '{}' \"$@\"\n", git.display()));
    fs::write(&script, body).unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
    script
}

#[cfg(windows)]
fn wrap(git: &Path, _home: &Path, _dir: &Path, _fake: Option<(&str, &Path, i32)>) -> PathBuf {
    git.to_path_buf()
}

fn code_name(code: &FailCode) -> &'static str {
    match code {
        FailCode::SignIn => "signIn",
        FailCode::Diverged => "diverged",
        FailCode::Rejected => "rejected",
        FailCode::Hook => "hook",
        FailCode::Busy => "busy",
        FailCode::Timeout => "timeout",
        FailCode::Changed => "changed",
        FailCode::Other => "other",
    }
}

fn describe(step: &GitStep) -> String {
    match step {
        GitStep::Done { summary, output } => format!("done {summary:?}: {output}"),
        GitStep::Failed {
            code,
            reason,
            hook,
            output,
        } => format!("failed {} {reason:?} {hook:?}: {output}", code_name(code)),
        GitStep::Cancelled => "cancelled".to_string(),
    }
}

fn done(what: &str, result: Result<GitStep, String>) {
    match result {
        Ok(GitStep::Done { .. }) => {}
        Ok(other) => panic!("{what}: {}", describe(&other)),
        Err(e) => panic!("{what}: {e}"),
    }
}

// A refusal is either an error or a failed step; its line either way.
fn refusal(what: &str, result: Result<GitStep, String>) -> String {
    match result {
        Err(e) => e,
        Ok(GitStep::Failed { reason, .. }) => reason,
        Ok(other) => panic!("{what} was accepted: {}", describe(&other)),
    }
}

// The code, reason and output of a failed step.
fn failed(what: &str, result: Result<GitStep, String>) -> (&'static str, String, String) {
    match result {
        Ok(GitStep::Failed {
            code,
            reason,
            output,
            ..
        }) => (code_name(&code), reason, output),
        Ok(other) => panic!("{what} did not fail: {}", describe(&other)),
        Err(e) => panic!("{what} answered an error, not a failed step: {e}"),
    }
}

fn numbered(n: u32, changed: &[u32]) -> String {
    (1..=n)
        .map(|i| {
            if changed.contains(&i) {
                format!("CHANGED {i}\n")
            } else {
                format!("line {i}\n")
            }
        })
        .collect()
}

fn hunk_id(rig: &Rig, cwd: &str, rel: &str, index: usize) -> String {
    let diff = git_file_diff_side_with(cwd, rel, DiffSide::Unstaged, &rig.known, &rig.git)
        .unwrap_or_else(|e| panic!("diff of {rel}: {e}"));
    diff.hunks
        .get(index)
        .unwrap_or_else(|| panic!("{rel} has no hunk {index}"))
        .id
        .clone()
}

fn copies_in(dir: &Path) -> Vec<String> {
    let mut found = Vec::new();
    for entry in fs::read_dir(dir).unwrap() {
        let entry = entry.unwrap();
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.contains("(before discard)") {
            found.push(name);
        }
    }
    found.sort();
    found
}

fn failures() -> Value {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/release-1-1/git-failures.json");
    let body = fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&body).unwrap()
}

fn lines_of(case: &Value) -> Vec<String> {
    case["lines"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| l.as_str().unwrap().to_string())
        .collect()
}

type Step = fn(&StepDeps<'_>, &str, &[String]) -> Result<GitStep, String>;

const STEPS: [(&str, Step); 3] = [
    ("stage", git_stage_with),
    ("unstage", git_unstage_with),
    ("discard", git_discard_with),
];

#[test]
fn paths_must_stay_inside() {
    let mut rig = Rig::new();
    rig.write("a.txt", "one\n");
    rig.write("sub/f.txt", "fake sub\n");
    rig.commit_all();
    rig.write("a.txt", "one changed\n");
    rig.write("sub/f.txt", "fake sub changed\n");
    fs::write(rig.base.join("x"), "fake outside\n").unwrap();
    fs::create_dir_all(rig.base.join("elsewhere")).unwrap();
    fs::write(
        rig.base.join("elsewhere").join("secret.txt"),
        "fake secret\n",
    )
    .unwrap();
    rig.known.push(rig.repo.join("sub"));

    #[cfg_attr(windows, allow(unused_mut))]
    let mut paths = strings(&[
        "../x",
        "a/../../x",
        ".git/config",
        "sub/.git/x",
        ".git/hooks/pre-commit",
    ]);
    paths.push(text(&rig.base.join("x")));
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(rig.base.join("elsewhere"), rig.repo.join("linked")).unwrap();
        paths.push("linked/secret.txt".to_string());
    }

    let asker = rig.asker(true);
    let trash = rig.trash();
    let cancel = StepCancel::default();
    let deps = rig.deps(&asker, &trash, &cancel);
    for path in &paths {
        for (name, step) in STEPS {
            refusal(
                &format!("{name} {path}"),
                step(&deps, &rig.cwd(), std::slice::from_ref(path)),
            );
        }
    }
    for cwd in [
        text(&rig.base.join("elsewhere")),
        text(&rig.repo.join(".git")),
    ] {
        for (name, step) in STEPS {
            refusal(
                &format!("{name} in {cwd}"),
                step(&deps, &cwd, &strings(&["a.txt"])),
            );
        }
    }
    assert!(rig.staged().is_empty(), "{:?}", rig.staged());
    assert!(rig.events().is_empty(), "{:?}", rig.events());
    assert_eq!(rig.read("a.txt"), "one changed\n");

    // A session one level below the top stages by its own relative paths.
    done(
        "stage from the subfolder",
        git_stage_with(&deps, &text(&rig.repo.join("sub")), &strings(&["f.txt"])),
    );
    assert_eq!(rig.staged(), ["sub/f.txt"]);

    // A deleted path need not exist.
    fs::remove_file(rig.repo.join("a.txt")).unwrap();
    done(
        "stage a deletion",
        git_stage_with(&deps, &rig.cwd(), &strings(&["a.txt"])),
    );
    assert_eq!(rig.staged(), ["a.txt", "sub/f.txt"]);
}

#[test]
fn folders_are_refused() {
    let rig = Rig::new();
    rig.write("src/a.ts", "fake a\n");
    rig.write("src/b.ts", "fake b\n");
    rig.write("gone/one.txt", "fake gone\n");
    rig.commit_all();
    rig.write("src/a.ts", "fake a changed\n");
    fs::remove_dir_all(rig.repo.join("gone")).unwrap();

    let asker = rig.asker(true);
    let trash = rig.trash();
    let cancel = StepCancel::default();
    let deps = rig.deps(&asker, &trash, &cancel);
    for path in ["src", "src/", "gone"] {
        for (name, step) in STEPS {
            let line = refusal(
                &format!("{name} {path}"),
                step(&deps, &rig.cwd(), &strings(&[path])),
            );
            assert!(line.contains(FOLDERS), "{name} {path}: {line}");
        }
    }
    assert!(rig.staged().is_empty(), "{:?}", rig.staged());
    assert!(rig.events().is_empty(), "{:?}", rig.events());
    assert_eq!(rig.read("src/a.ts"), "fake a changed\n");
}

#[test]
fn ignored_paths_are_refused() {
    let rig = Rig::new();
    rig.write(".gitignore", "secret.env\nbuild/\n");
    rig.write("a.txt", "one\n");
    rig.commit_all();
    rig.write("secret.env", "FAKE_TOKEN=not-a-real-secret\n");
    rig.write("build/out.txt", "fake output\n");

    let asker = rig.asker(true);
    let trash = rig.trash();
    let cancel = StepCancel::default();
    let deps = rig.deps(&asker, &trash, &cancel);
    for path in ["secret.env", "build/out.txt"] {
        for (name, step) in STEPS {
            refusal(
                &format!("{name} {path}"),
                step(&deps, &rig.cwd(), &strings(&[path])),
            );
        }
    }
    assert!(rig.staged().is_empty(), "{:?}", rig.staged());
    assert!(rig.events().is_empty(), "{:?}", rig.events());
    assert!(rig.repo.join("secret.env").exists());
    assert!(rig.repo.join("build/out.txt").exists());
}

#[test]
fn step_paths_are_capped() {
    assert_eq!(MAX_STEP_PATHS, 2_000);
    let rig = Rig::new();
    rig.write("kept.txt", "fake kept\n");
    rig.commit_all();
    let names: Vec<String> = (0..=MAX_STEP_PATHS).map(|i| format!("f{i:04}")).collect();
    for name in &names {
        rig.write(name, "fake\n");
    }

    let asker = rig.asker(true);
    let trash = rig.trash();
    let cancel = StepCancel::default();
    let deps = rig.deps(&asker, &trash, &cancel);
    done(
        "stage 2,000",
        git_stage_with(&deps, &rig.cwd(), &names[..MAX_STEP_PATHS]),
    );
    assert_eq!(rig.staged().len(), MAX_STEP_PATHS);

    for (name, step) in STEPS {
        let line = refusal(&format!("{name} 2,001"), step(&deps, &rig.cwd(), &names));
        assert!(line.contains(SMALLER), "{name}: {line}");
    }
    assert_eq!(rig.staged().len(), MAX_STEP_PATHS);
    assert!(rig.events().is_empty(), "{:?}", rig.events());
}

#[cfg(unix)]
#[test]
fn links_are_staged_as_links() {
    use std::os::unix::fs::symlink;
    let rig = Rig::new();
    rig.write("src/a.ts", "fake a\n");
    rig.commit_all();
    fs::create_dir_all(rig.base.join("outside")).unwrap();
    fs::write(rig.base.join("outside/secret.txt"), "fake outside secret\n").unwrap();
    symlink("../outside/secret.txt", rig.repo.join("lnk")).unwrap();
    symlink("src", rig.repo.join("srclink")).unwrap();

    let asker = rig.asker(true);
    let trash = rig.trash();
    let cancel = StepCancel::default();
    let deps = rig.deps(&asker, &trash, &cancel);
    done(
        "stage two links",
        git_stage_with(&deps, &rig.cwd(), &strings(&["lnk", "srclink"])),
    );
    assert!(
        rig.index_entry("lnk").starts_with("120000 "),
        "{}",
        rig.index_entry("lnk")
    );
    assert!(rig.index_entry("srclink").starts_with("120000 "));
    assert_eq!(
        rig.sh(&["cat-file", "blob", ":lnk"]),
        "../outside/secret.txt"
    );
    assert_eq!(rig.sh(&["cat-file", "blob", ":srclink"]), "src");
    assert_eq!(rig.staged(), ["lnk", "srclink"]);
}

#[test]
fn submodules_are_never_discarded() {
    let rig = Rig::new();
    let inner = rig.repo.join("sub");
    fs::create_dir_all(&inner).unwrap();
    rig.sh_in(&inner, &["init", "-q", "-b", "main"]);
    for (key, value) in [
        ("user.name", "Fake Person"),
        ("user.email", "fake@example.invalid"),
        ("commit.gpgsign", "false"),
    ] {
        rig.sh_in(&inner, &["config", key, value]);
    }
    fs::write(inner.join("inner.txt"), "fake inner\n").unwrap();
    rig.sh_in(&inner, &["add", "-A"]);
    rig.sh_in(&inner, &["commit", "-q", "-m", "inner one"]);
    rig.write("a.txt", "one\n");
    rig.sh(&["-c", "advice.addEmbeddedRepo=false", "add", "a.txt", "sub"]);
    rig.sh(&["commit", "-q", "-m", "synthetic with a submodule"]);
    fs::write(inner.join("inner.txt"), "fake inner two\n").unwrap();
    rig.sh_in(&inner, &["commit", "-q", "-am", "inner two"]);
    let inner_head = rig.sh_in(&inner, &["rev-parse", "HEAD"]).trim().to_string();
    rig.write("a.txt", "one changed\n");

    let asker = rig.asker(true);
    let trash = rig.trash();
    let cancel = StepCancel::default();
    let deps = rig.deps(&asker, &trash, &cancel);

    let line = refusal(
        "discard the submodule",
        git_discard_with(&deps, &rig.cwd(), &strings(&["sub"])),
    );
    assert!(line.contains(SUBMODULE), "{line}");
    assert!(rig.events().is_empty(), "{:?}", rig.events());

    done(
        "discard with a submodule in the list",
        git_discard_with(&deps, &rig.cwd(), &strings(&["sub", "a.txt"])),
    );
    assert_eq!(
        rig.events(),
        [
            Event::Ask {
                names: strings(&["a.txt"]),
                kept: strings(&["sub"]),
                hunk: false,
            },
            Event::Trashed(rig.repo.join("a.txt")),
        ]
    );
    assert_eq!(rig.read("a.txt"), "one\n");
    assert_eq!(
        rig.sh_in(&inner, &["rev-parse", "HEAD"]).trim(),
        inner_head,
        "the submodule keeps its commits"
    );
    assert_eq!(
        fs::read_to_string(inner.join("inner.txt")).unwrap(),
        "fake inner two\n"
    );

    done(
        "stage the submodule",
        git_stage_with(&deps, &rig.cwd(), &strings(&["sub"])),
    );
    let entry = rig.index_entry("sub");
    assert!(
        entry.starts_with(&format!("160000 {inner_head} ")),
        "{entry}"
    );
}

fn four_files(rig: &Rig) {
    rig.write("beta.ts", "fake beta\n");
    rig.write("gamma.ts", "fake gamma\n");
    rig.write("old.ts", "fake old\n");
    rig.commit_all();
    rig.write("beta.ts", "fake beta mine\n");
    rig.write("gamma.ts", "fake gamma mine\n");
    fs::remove_file(rig.repo.join("old.ts")).unwrap();
    rig.write("delta.ts", "fake delta untracked\n");
}

const FOUR: [&str; 4] = ["beta.ts", "gamma.ts", "delta.ts", "old.ts"];

fn sorted(mut names: Vec<String>) -> Vec<String> {
    names.sort();
    names
}

#[test]
fn discard_asks_then_trashes_then_restores() {
    let rig = Rig::new();
    four_files(&rig);
    let asker = rig.asker(true);
    let trash = rig.trash();
    let cancel = StepCancel::default();
    let deps = rig.deps(&asker, &trash, &cancel);

    done(
        "discard four",
        git_discard_with(&deps, &rig.cwd(), &strings(&FOUR)),
    );
    let events = rig.events();
    assert_eq!(events.len(), 4, "{events:?}");
    match &events[0] {
        Event::Ask { names, kept, hunk } => {
            assert_eq!(sorted(names.clone()), sorted(strings(&FOUR)));
            assert!(kept.is_empty() && !hunk);
        }
        other => panic!("the first call is the question, not {other:?}"),
    }
    assert_eq!(
        events[1..],
        [
            Event::Trashed(rig.repo.join("beta.ts")),
            Event::Trashed(rig.repo.join("gamma.ts")),
            Event::Trashed(rig.repo.join("delta.ts")),
        ]
    );
    assert_eq!(rig.read("beta.ts"), "fake beta\n");
    assert_eq!(rig.read("gamma.ts"), "fake gamma\n");
    assert_eq!(rig.read("old.ts"), "fake old\n");
    assert!(!rig.repo.join("delta.ts").exists());
    let kept = |rel: &str| fs::read_to_string(trash.stored(&rig.repo.join(rel))).unwrap();
    assert_eq!(kept("beta.ts"), "fake beta mine\n");
    assert_eq!(kept("gamma.ts"), "fake gamma mine\n");
    assert_eq!(kept("delta.ts"), "fake delta untracked\n");
    assert!(rig.staged().is_empty());
}

#[test]
fn unstage_takes_files_out_of_the_index_only() {
    let rig = Rig::new();
    let asker = rig.asker(true);
    let trash = rig.trash();
    let cancel = StepCancel::default();
    let deps = rig.deps(&asker, &trash, &cancel);

    rig.write("first.ts", "fake first\n");
    done(
        "stage before any commit",
        git_stage_with(&deps, &rig.cwd(), &strings(&["first.ts"])),
    );
    assert_eq!(rig.staged(), ["first.ts"]);
    done(
        "unstage before any commit",
        git_unstage_with(&deps, &rig.cwd(), &strings(&["first.ts"])),
    );
    assert!(rig.staged().is_empty());
    assert_eq!(rig.read("first.ts"), "fake first\n");

    rig.commit_all();
    rig.write("first.ts", "fake first mine\n");
    rig.write("second.ts", "fake second\n");
    let both = strings(&["first.ts", "second.ts"]);
    done("stage two", git_stage_with(&deps, &rig.cwd(), &both));
    assert_eq!(rig.staged(), ["first.ts", "second.ts"]);
    done("unstage two", git_unstage_with(&deps, &rig.cwd(), &both));
    assert!(rig.staged().is_empty());
    assert_eq!(rig.read("first.ts"), "fake first mine\n");
    assert_eq!(rig.read("second.ts"), "fake second\n");
    assert!(rig.events().is_empty(), "{:?}", rig.events());
}

#[test]
fn discarding_only_new_files_trashes_them_and_restores_nothing() {
    let rig = Rig::new();
    rig.write("kept.ts", "fake kept\n");
    rig.commit_all();
    rig.write("new.ts", "fake new\n");
    let asker = rig.asker(true);
    let trash = rig.trash();
    let cancel = StepCancel::default();
    let deps = rig.deps(&asker, &trash, &cancel);

    done(
        "discard a new file",
        git_discard_with(&deps, &rig.cwd(), &strings(&["new.ts"])),
    );
    assert!(!rig.repo.join("new.ts").exists());
    assert_eq!(
        fs::read_to_string(trash.stored(&rig.repo.join("new.ts"))).unwrap(),
        "fake new\n"
    );
    assert_eq!(rig.read("kept.ts"), "fake kept\n");
    assert_eq!(rig.events().len(), 2, "{:?}", rig.events());
}

#[test]
fn cancel_changes_nothing() {
    let rig = Rig::new();
    four_files(&rig);
    let asker = rig.asker(false);
    let trash = rig.trash();
    let cancel = StepCancel::default();
    let deps = rig.deps(&asker, &trash, &cancel);
    let status = rig.sh(&["status", "--porcelain"]);

    match git_discard_with(&deps, &rig.cwd(), &strings(&FOUR)) {
        Ok(GitStep::Cancelled) => {}
        Ok(other) => panic!("discard: {}", describe(&other)),
        Err(e) => panic!("discard: {e}"),
    }
    assert_eq!(rig.events().len(), 1, "{:?}", rig.events());
    assert!(matches!(rig.events()[0], Event::Ask { hunk: false, .. }));
    assert_eq!(rig.read("beta.ts"), "fake beta mine\n");
    assert_eq!(rig.read("delta.ts"), "fake delta untracked\n");
    assert!(!rig.repo.join("old.ts").exists());
    assert_eq!(rig.sh(&["status", "--porcelain"]), status);

    rig.clear();
    rig.write("long.txt", numbered(20, &[]));
    rig.sh(&["add", "long.txt"]);
    rig.sh(&["commit", "-q", "-m", "synthetic long"]);
    rig.write("long.txt", numbered(20, &[2, 18]));
    let id = hunk_id(&rig, &rig.cwd(), "long.txt", 0);
    match git_hunk_with(&deps, &rig.cwd(), "long.txt", 0, &id, HunkStep::Discard) {
        Ok(GitStep::Cancelled) => {}
        Ok(other) => panic!("hunk discard: {}", describe(&other)),
        Err(e) => panic!("hunk discard: {e}"),
    }
    assert_eq!(
        rig.events(),
        [Event::Ask {
            names: strings(&["long.txt"]),
            kept: Vec::new(),
            hunk: true,
        }]
    );
    assert_eq!(rig.read("long.txt"), numbered(20, &[2, 18]));
    assert!(
        copies_in(&rig.repo).is_empty(),
        "{:?}",
        copies_in(&rig.repo)
    );
}

#[test]
fn no_trash_refuses_the_discard() {
    let rig = Rig::new();
    four_files(&rig);
    let asker = rig.asker(true);
    let trash = rig.refusing_trash(Some(1), Refusal::NoTrash);
    let cancel = StepCancel::default();
    let deps = rig.deps(&asker, &trash, &cancel);
    let status = rig.sh(&["status", "--porcelain"]);

    failed(
        "discard without a Trash",
        git_discard_with(&deps, &rig.cwd(), &strings(&FOUR)),
    );
    assert!(
        !rig.events().iter().any(|e| matches!(e, Event::Trashed(_))),
        "{:?}",
        rig.events()
    );
    assert_eq!(rig.read("beta.ts"), "fake beta mine\n");
    assert_eq!(rig.read("gamma.ts"), "fake gamma mine\n");
    assert_eq!(rig.read("delta.ts"), "fake delta untracked\n");
    assert!(!rig.repo.join("old.ts").exists());
    assert_eq!(rig.sh(&["status", "--porcelain"]), status);
}

#[test]
fn a_refused_trash_midway_names_what_was_done() {
    let rig = Rig::new();
    let mut names = strings(&["a1.ts", "a2.ts", "a3.ts", "a4.ts", "gamma.ts"]);
    names.extend((1..=7).map(|i| format!("b{i}.ts")));
    for name in &names {
        rig.write(name, format!("fake {name}\n"));
    }
    rig.commit_all();
    for name in &names {
        rig.write(name, format!("fake {name} mine\n"));
    }
    let asker = rig.asker(true);
    let trash = rig.refusing_trash(Some(5), Refusal::Io);
    let cancel = StepCancel::default();
    let deps = rig.deps(&asker, &trash, &cancel);

    let (_, reason, _) = failed(
        "discard twelve",
        git_discard_with(&deps, &rig.cwd(), &names),
    );
    assert!(
        reason.contains(
            "Peroun could not move gamma.ts to the Trash; 4 files before it were discarded, and \
             their versions are in the Trash; gamma.ts and the 7 after it are unchanged"
        ),
        "{reason}"
    );
    let trashed: Vec<PathBuf> = rig
        .events()
        .into_iter()
        .filter_map(|e| match e {
            Event::Trashed(p) => Some(p),
            _ => None,
        })
        .collect();
    let first: Vec<PathBuf> = names[..4].iter().map(|n| rig.repo.join(n)).collect();
    assert_eq!(trashed, first);
    for name in &names[..4] {
        assert_eq!(
            rig.read(name),
            format!("fake {name}\n"),
            "{name} is restored"
        );
    }
    for name in &names[4..] {
        assert_eq!(
            rig.read(name),
            format!("fake {name} mine\n"),
            "{name} is unchanged"
        );
    }
}

#[test]
fn hunk_discard_trashes_a_copy_first() {
    let rig = Rig::new();
    rig.write("beta.ts", numbered(20, &[]));
    rig.commit_all();
    rig.write("beta.ts", numbered(20, &[2, 18]));
    let asker = rig.asker(true);
    let trash = rig.trash();
    let cancel = StepCancel::default();
    let deps = rig.deps(&asker, &trash, &cancel);

    let id = hunk_id(&rig, &rig.cwd(), "beta.ts", 0);
    done(
        "hunk discard",
        git_hunk_with(&deps, &rig.cwd(), "beta.ts", 0, &id, HunkStep::Discard),
    );
    let copy = rig.repo.join("beta (before discard).ts");
    assert_eq!(
        rig.events(),
        [
            Event::Ask {
                names: strings(&["beta.ts"]),
                kept: Vec::new(),
                hunk: true,
            },
            Event::Trashed(copy.clone()),
        ]
    );
    assert_eq!(
        fs::read_to_string(trash.stored(&copy)).unwrap(),
        numbered(20, &[2, 18])
    );
    assert_eq!(rig.read("beta.ts"), numbered(20, &[18]));
    assert!(
        copies_in(&rig.repo).is_empty(),
        "{:?}",
        copies_in(&rig.repo)
    );
    assert!(rig.staged().is_empty());

    // A taken name gets the next number.
    rig.clear();
    rig.write("beta (before discard).ts", "fake taken\n");
    let id = hunk_id(&rig, &rig.cwd(), "beta.ts", 0);
    done(
        "second hunk discard",
        git_hunk_with(&deps, &rig.cwd(), "beta.ts", 0, &id, HunkStep::Discard),
    );
    let second = rig.repo.join("beta (before discard) 2.ts");
    assert_eq!(rig.events()[1..], [Event::Trashed(second.clone())]);
    assert_eq!(
        fs::read_to_string(trash.stored(&second)).unwrap(),
        numbered(20, &[18])
    );
    assert_eq!(rig.read("beta.ts"), numbered(20, &[]));
    assert_eq!(rig.read("beta (before discard).ts"), "fake taken\n");
}

#[test]
fn a_refused_copy_is_removed() {
    let rig = Rig::new();
    rig.write("beta.ts", numbered(20, &[]));
    rig.commit_all();
    rig.write("beta.ts", numbered(20, &[2, 18]));
    let asker = rig.asker(true);
    let trash = rig.refusing_trash(Some(1), Refusal::Io);
    let cancel = StepCancel::default();
    let deps = rig.deps(&asker, &trash, &cancel);

    let id = hunk_id(&rig, &rig.cwd(), "beta.ts", 0);
    failed(
        "hunk discard with a refusing Trash",
        git_hunk_with(&deps, &rig.cwd(), "beta.ts", 0, &id, HunkStep::Discard),
    );
    assert!(
        copies_in(&rig.repo).is_empty(),
        "{:?}",
        copies_in(&rig.repo)
    );
    assert_eq!(rig.read("beta.ts"), numbered(20, &[2, 18]));
    assert!(rig.staged().is_empty());
}

fn source(rel: &str) -> Option<String> {
    fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(rel)).ok()
}

// The text between the bracket that opens at `open` and the one that closes it.
fn inside(text: &str, open: usize, left: char, right: char) -> &str {
    let mut depth = 0usize;
    for (i, c) in text[open..].char_indices() {
        if c == left {
            depth += 1;
        } else if c == right {
            depth -= 1;
            if depth == 0 {
                return &text[open + 1..open + i];
            }
        }
    }
    panic!("unclosed {left}")
}

fn split_top(list: &str) -> Vec<String> {
    let (mut parts, mut depth, mut part) = (Vec::new(), 0i32, String::new());
    for c in list.chars() {
        match c {
            '<' | '(' | '[' | '{' => depth += 1,
            '>' | ')' | ']' | '}' => depth -= 1,
            ',' if depth == 0 => {
                parts.push(std::mem::take(&mut part));
                continue;
            }
            _ => {}
        }
        part.push(c);
    }
    parts.push(part);
    parts
        .into_iter()
        .map(|p| p.trim().to_string())
        .filter(|p| !p.is_empty())
        .collect()
}

#[test]
fn the_page_never_sends_patch_text() {
    let homes = ["src/editor/scm.rs", "src/editor/mod.rs", "src/lib.rs"];
    for command in ["git_stage_hunk", "git_unstage_hunk", "git_discard_hunk"] {
        let needle = format!("fn {command}(");
        let (file, at) = homes
            .iter()
            .find_map(|rel| {
                let text = source(rel)?;
                let at = text.find(&needle)?;
                Some((text, at))
            })
            .unwrap_or_else(|| panic!("{command} is defined"));
        let params = inside(&file, at + needle.len() - 1, '(', ')');
        let mut names: Vec<String> = split_top(params)
            .into_iter()
            .filter(|p| {
                let ty = p.split_once(':').map_or("", |(_, t)| t);
                !["State<", "AppHandle", "Window", "Webview"]
                    .iter()
                    .any(|host| ty.contains(host))
            })
            .map(|p| {
                p.split_once(':')
                    .unwrap()
                    .0
                    .trim()
                    .trim_start_matches("mut ")
                    .to_string()
            })
            .collect();
        names.sort();
        assert_eq!(
            names,
            ["cwd", "hunk_id", "index", "path"],
            "{command}: {params}"
        );
    }

    let api = source("../ui/src/changes/scmApi.ts").expect("the page's git wrappers");
    for command in ["git_stage_hunk", "git_unstage_hunk", "git_discard_hunk"] {
        let at = api
            .find(&format!("\"{command}\""))
            .or_else(|| api.find(&format!("'{command}'")))
            .unwrap_or_else(|| panic!("scmApi.ts invokes {command}"));
        let open = at + api[at..].find('{').expect("its arguments");
        let mut keys: Vec<String> = split_top(inside(&api, open, '{', '}'))
            .into_iter()
            .map(|p| p.split(':').next().unwrap().trim().to_string())
            .collect();
        keys.sort();
        assert_eq!(keys, ["cwd", "hunkId", "index", "path"], "{command}");
    }
}

#[test]
fn a_busy_repository_says_so() {
    let mut rig = Rig::new();
    rig.write(".gitattributes", "slow.txt filter=fake-slow\n");
    rig.write(".gitignore", ".fake-*\n");
    rig.write("other.txt", "fake other\n");
    rig.write("sub/f.txt", "fake sub\n");
    rig.commit_all();
    rig.sh(&[
        "config",
        "filter.fake-slow.clean",
        "touch .fake-started; i=0; while [ ! -f .fake-release ] && [ $i -lt 300 ]; do sleep 0.2; \
         i=$((i+1)); done; cat",
    ]);
    rig.write("slow.txt", "fake slow\n");
    rig.write("other.txt", "fake other changed\n");
    rig.write("sub/f.txt", "fake sub changed\n");
    rig.known.push(rig.repo.join("sub"));

    let asker = rig.asker(true);
    let trash = rig.trash();
    let cancel = StepCancel::default();
    let deps = rig.deps(&asker, &trash, &cancel);
    std::thread::scope(|scope| {
        let first = scope.spawn(|| git_stage_with(&deps, &rig.cwd(), &strings(&["slow.txt"])));
        let deadline = Instant::now() + Duration::from_secs(30);
        while !rig.repo.join(".fake-started").exists() {
            assert!(Instant::now() < deadline, "the first step never started");
            std::thread::sleep(Duration::from_millis(100));
        }

        let (code, reason, _) = failed(
            "a second step",
            git_stage_with(&deps, &rig.cwd(), &strings(&["other.txt"])),
        );
        assert_eq!((code, reason.as_str()), ("busy", BUSY));
        let (code, reason, _) = failed(
            "a step from a folder inside",
            git_unstage_with(&deps, &text(&rig.repo.join("sub")), &strings(&["f.txt"])),
        );
        assert_eq!((code, reason.as_str()), ("busy", BUSY));

        fs::write(rig.repo.join(".fake-release"), "").unwrap();
        done("the first step", first.join().unwrap());
    });
    assert_eq!(rig.staged(), ["slow.txt"]);
    done(
        "a step after it",
        git_stage_with(&deps, &rig.cwd(), &strings(&["other.txt"])),
    );
    assert_eq!(rig.staged(), ["other.txt", "slow.txt"]);
}

#[cfg(unix)]
#[test]
fn output_is_masked() {
    let rig = Rig::new();
    rig.write("a.txt", "one\n");
    rig.commit_all();
    rig.write("a.txt", "one changed\n");
    let first = format!("fatal: fake failure Bearer {BEARER_VALUE}");
    let second = format!("fake token {JWT} in the output");
    let git = rig.fake_git("add", &[&first, &second], 1);
    let asker = rig.asker(true);
    let trash = rig.trash();
    let cancel = StepCancel::default();
    let deps = rig.deps_with(&git, &asker, &trash, &cancel);

    let (_, reason, output) = failed(
        "a failing stage",
        git_stage_with(&deps, &rig.cwd(), &strings(&["a.txt"])),
    );
    for said in [&reason, &output] {
        assert!(!said.contains(BEARER_VALUE), "{said}");
        assert!(!said.contains(JWT), "{said}");
        assert!(said.contains(MASK), "{said}");
    }
    assert!(reason.starts_with("fatal: fake failure Bearer"), "{reason}");
    assert!(output.contains("in the output"), "{output}");
}

#[test]
fn failures_carry_their_code() {
    let rig = Rig::new();
    rig.write("a.txt", "one\n");
    rig.write("beta.ts", numbered(20, &[]));
    rig.commit_all();
    rig.write("a.txt", "one changed\n");
    rig.write("beta.ts", numbered(20, &[2, 18]));
    rig.write("new.txt", "fake untracked\n");
    let fixture = failures();
    let asker = rig.asker(true);
    let trash = rig.trash();
    let cancel = StepCancel::default();
    let deps = rig.deps(&asker, &trash, &cancel);

    // A held lock reads as busy, and a discard checks it before asking.
    let lock = rig.repo.join(".git").join("index.lock");
    fs::write(&lock, "").unwrap();
    let held = lines_of(&fixture["cases"]["busyIndexLock"]);
    let tail = held[0].rsplit("index.lock").next().unwrap();
    let (code, _, output) = failed(
        "stage under a held lock",
        git_stage_with(&deps, &rig.cwd(), &strings(&["a.txt"])),
    );
    assert_eq!(code, "busy", "{output}");
    assert!(output.contains(tail), "{output}");
    let (code, _, _) = failed(
        "discard under a held lock",
        git_discard_with(&deps, &rig.cwd(), &strings(&["a.txt"])),
    );
    assert_eq!(code, "busy");
    assert!(rig.events().is_empty(), "{:?}", rig.events());
    assert_eq!(rig.read("a.txt"), "one changed\n");
    fs::remove_file(&lock).unwrap();

    let (code, reason, _) = failed(
        "a hunk shown before a change",
        git_hunk_with(
            &deps,
            &rig.cwd(),
            "beta.ts",
            0,
            "0000000000000000",
            HunkStep::Stage,
        ),
    );
    assert_eq!((code, reason.as_str()), ("changed", CHANGED));

    let line = refusal(
        "a hunk of an untracked file",
        git_hunk_with(
            &deps,
            &rig.cwd(),
            "new.txt",
            0,
            "0000000000000000",
            HunkStep::Stage,
        ),
    );
    assert!(line.contains(FILE_ACTIONS), "{line}");
    assert!(rig.staged().is_empty());

    #[cfg(unix)]
    {
        let skipped = lines_of(&fixture["cases"]["applySkippedOutsideTop"]);
        let skipped: Vec<&str> = skipped.iter().map(String::as_str).collect();
        let git = rig.fake_git("apply", &skipped, 0);
        let deps = rig.deps_with(&git, &asker, &trash, &cancel);
        let id = hunk_id(&rig, &rig.cwd(), "beta.ts", 0);
        let (code, _, output) = failed(
            "an apply git skipped",
            git_hunk_with(&deps, &rig.cwd(), "beta.ts", 0, &id, HunkStep::Stage),
        );
        assert_eq!(code, "changed", "{output}");

        let git = rig.fake_git("add", &["fatal: fake failure line", "fake second line"], 1);
        let deps = rig.deps_with(&git, &asker, &trash, &cancel);
        let (code, reason, output) = failed(
            "a stage git refused",
            git_stage_with(&deps, &rig.cwd(), &strings(&["a.txt"])),
        );
        assert_eq!(code, "other");
        assert_eq!(reason, "fatal: fake failure line", "git's first line");
        assert!(output.contains("fake second line"), "{output}");
    }
}

#[cfg(unix)]
#[test]
fn discarding_a_link_trashes_the_link_or_refuses() {
    use std::os::unix::fs::symlink;
    let rig = Rig::new();
    rig.write("one.txt", "fake one\n");
    rig.write("two.txt", "fake two\n");
    symlink("one.txt", rig.repo.join("lnk")).unwrap();
    rig.commit_all();
    let relink = || {
        fs::remove_file(rig.repo.join("lnk")).unwrap();
        symlink("two.txt", rig.repo.join("lnk")).unwrap();
    };
    relink();
    let asker = rig.asker(true);
    let cancel = StepCancel::default();

    let trash = rig.trash();
    let deps = rig.deps(&asker, &trash, &cancel);
    done(
        "discard a link",
        git_discard_with(&deps, &rig.cwd(), &strings(&["lnk"])),
    );
    let link = rig.repo.join("lnk");
    assert_eq!(rig.events()[1..], [Event::Trashed(link.clone())]);
    let stored = trash.stored(&link);
    assert!(
        fs::symlink_metadata(&stored)
            .unwrap()
            .file_type()
            .is_symlink()
    );
    assert_eq!(fs::read_link(&stored).unwrap(), Path::new("two.txt"));
    assert_eq!(fs::read_link(&link).unwrap(), Path::new("one.txt"));
    assert_eq!(rig.read("one.txt"), "fake one\n");
    assert_eq!(rig.read("two.txt"), "fake two\n");

    rig.clear();
    relink();
    let refusing = rig.refusing_trash(Some(1), Refusal::CrossDevice);
    let deps = rig.deps(&asker, &refusing, &cancel);
    let line = refusal(
        "discard a link the Trash refuses",
        git_discard_with(&deps, &rig.cwd(), &strings(&["lnk"])),
    );
    assert!(line.contains(LINK_REFUSED), "{line}");
    assert_eq!(fs::read_link(&link).unwrap(), Path::new("two.txt"));
    assert_eq!(rig.read("one.txt"), "fake one\n");
    assert_eq!(rig.read("two.txt"), "fake two\n");
    assert!(
        !rig.events().iter().any(|e| matches!(e, Event::Trashed(_))),
        "{:?}",
        rig.events()
    );
}

#[cfg(unix)]
#[test]
fn nothing_is_copied_through_a_link() {
    use std::os::unix::fs::symlink;
    let rig = Rig::new();
    rig.write("real.txt", numbered(20, &[]));
    rig.write("real2.txt", numbered(20, &[5]));
    fs::write(rig.base.join("outside.txt"), "fake outside\n").unwrap();
    fs::write(rig.base.join("outside2.txt"), "fake outside two\n").unwrap();
    symlink("real.txt", rig.repo.join("lnk")).unwrap();
    symlink("../outside.txt", rig.repo.join("out")).unwrap();
    rig.commit_all();
    fs::remove_file(rig.repo.join("lnk")).unwrap();
    symlink("real2.txt", rig.repo.join("lnk")).unwrap();
    fs::remove_file(rig.repo.join("out")).unwrap();
    symlink("../outside2.txt", rig.repo.join("out")).unwrap();
    let asker = rig.asker(true);
    let trash = rig.trash();
    let cancel = StepCancel::default();
    let deps = rig.deps(&asker, &trash, &cancel);

    let id = git_file_diff_side_with(&rig.cwd(), "lnk", DiffSide::Unstaged, &rig.known, &rig.git)
        .ok()
        .and_then(|d| d.hunks.first().map(|h| h.id.clone()))
        .unwrap_or_else(|| "0000000000000000".to_string());
    let line = refusal(
        "a hunk discard of a link",
        git_hunk_with(&deps, &rig.cwd(), "lnk", 0, &id, HunkStep::Discard),
    );
    assert!(line.contains(FILE_ACTIONS), "{line}");
    assert!(rig.events().is_empty(), "{:?}", rig.events());
    assert!(
        copies_in(&rig.repo).is_empty(),
        "{:?}",
        copies_in(&rig.repo)
    );
    assert!(
        copies_in(&rig.base).is_empty(),
        "{:?}",
        copies_in(&rig.base)
    );

    done(
        "discard a link that leaves the folder",
        git_discard_with(&deps, &rig.cwd(), &strings(&["out"])),
    );
    let link = rig.repo.join("out");
    assert_eq!(rig.events()[1..], [Event::Trashed(link.clone())]);
    assert!(
        fs::symlink_metadata(trash.stored(&link))
            .unwrap()
            .file_type()
            .is_symlink()
    );
    assert_eq!(fs::read_link(&link).unwrap(), Path::new("../outside.txt"));
    assert_eq!(
        fs::read_to_string(rig.base.join("outside.txt")).unwrap(),
        "fake outside\n"
    );
    assert_eq!(
        fs::read_to_string(rig.base.join("outside2.txt")).unwrap(),
        "fake outside two\n"
    );
    for entry in fs::read_dir(rig.base.join("fake-trash")).unwrap() {
        let entry = entry.unwrap();
        assert!(
            fs::symlink_metadata(entry.path())
                .unwrap()
                .file_type()
                .is_symlink(),
            "only links reached the Trash: {}",
            entry.path().display()
        );
    }
    assert_eq!(rig.read("real.txt"), numbered(20, &[]));
    assert_eq!(rig.read("real2.txt"), numbered(20, &[5]));
}
