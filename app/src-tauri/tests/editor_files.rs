use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use peroun_config::Roots;
use peroun_config::locations::roots;
use peroun_edit::files::{FileError, Trash};
use peroun_lib::config::write::config_route;
use peroun_lib::editor::consent::{EditConsent, delete_text};
use peroun_lib::editor::files::{
    FileDeps, NewKind, files_create_with, files_delete_with, files_rename_with,
};
use peroun_paths::{Env, Os};
use serde_json::Value;

const EXISTS: &str = "A file or folder with that name is already there";
const CONFIG: &str = "Change agent configuration files in the configuration view";
const NO_TRASH: &str = "This system has no Trash here; Peroun does not delete files outright";
const LINK_HERE: &str = "Peroun cannot move this link to the Trash here";
const NOT_EVERY_ITEM: &str = "Peroun could not check every item for a nested repository";

type Asked = (String, Option<(u32, bool)>);

struct Answers {
    yes: AtomicBool,
    asked: Mutex<Vec<Asked>>,
}

impl EditConsent for Answers {
    fn confirm_delete(&self, name: &str, folder_items: Option<(u32, bool)>) -> bool {
        self.asked
            .lock()
            .unwrap()
            .push((name.to_string(), folder_items));
        self.yes.load(Ordering::SeqCst)
    }
    fn confirm_discard(&self, _names: &[String], _kept: &[String], _hunk: bool) -> bool {
        panic!("a file operation asked to discard");
    }
    fn confirm_run(&self, _title: &str, _text: &str) -> bool {
        panic!("a file operation asked to run something");
    }
}

#[derive(Clone, Copy)]
enum TrashAnswer {
    Holds,
    NoTrash,
    LinkResolved,
}

// Moves what it is given, never following a link, into a holding folder.
struct FakeTrash {
    holding: PathBuf,
    answer: Mutex<TrashAnswer>,
    given: Mutex<Vec<PathBuf>>,
}

impl Trash for FakeTrash {
    fn delete(&self, path: &Path) -> Result<(), FileError> {
        self.given.lock().unwrap().push(path.to_path_buf());
        match *self.answer.lock().unwrap() {
            TrashAnswer::NoTrash => Err(FileError::NoTrash),
            TrashAnswer::LinkResolved => Err(FileError::LinkResolved),
            TrashAnswer::Holds => {
                let n = self.given.lock().unwrap().len();
                fs::rename(path, self.holding.join(format!("held-{n}"))).map_err(|_| FileError::Io)
            }
        }
    }
}

struct World {
    _tmp: tempfile::TempDir,
    base: PathBuf,
    k: PathBuf,
    known: Vec<PathBuf>,
    sessions: Vec<PathBuf>,
    roots: Roots,
    consent: Answers,
    trash: FakeTrash,
}

fn host_os() -> Os {
    if cfg!(target_os = "macos") {
        Os::Macos
    } else if cfg!(windows) {
        Os::Windows
    } else {
        Os::Linux
    }
}

impl World {
    fn new() -> Self {
        let tmp = tempfile::tempdir().unwrap();
        let base = fs::canonicalize(tmp.path()).unwrap();
        let k = base.join("k");
        let config = base.join("config");
        let holding = base.join("trash-holding");
        for dir in [&k, &config, &holding, &base.join("home")] {
            fs::create_dir_all(dir).unwrap();
        }
        let env = Env {
            os: host_os(),
            home: base.join("home"),
            vars: HashMap::from([(
                "CLAUDE_CONFIG_DIR".to_string(),
                config.to_str().unwrap().to_string(),
            )]),
            path: Vec::new(),
        };
        let roots = roots(&env, Some(&k));
        World {
            _tmp: tmp,
            known: vec![k.clone()],
            sessions: Vec::new(),
            roots,
            consent: Answers {
                yes: AtomicBool::new(true),
                asked: Mutex::new(Vec::new()),
            },
            trash: FakeTrash {
                holding,
                answer: Mutex::new(TrashAnswer::Holds),
                given: Mutex::new(Vec::new()),
            },
            base,
            k,
        }
    }

    fn deps(&self) -> FileDeps<'_> {
        FileDeps {
            known: &self.known,
            roots: &self.roots,
            sessions: &self.sessions,
            consent: &self.consent,
            trash: &self.trash,
        }
    }

    fn cwd(&self) -> String {
        s(&self.k)
    }

    fn create(&self, rel: &str, name: &str, kind: NewKind) -> Result<Value, String> {
        json(files_create_with(
            &self.deps(),
            &self.cwd(),
            rel,
            name,
            kind,
        ))
    }

    fn rename(&self, from: &str, to: &str) -> Result<Value, String> {
        json(files_rename_with(&self.deps(), &self.cwd(), from, to))
    }

    fn delete(&self, rel: &str) -> Result<Value, String> {
        json(files_delete_with(&self.deps(), &self.cwd(), rel))
    }

    fn answer(&self, yes: bool) {
        self.consent.yes.store(yes, Ordering::SeqCst);
    }

    fn asked(&self) -> Vec<Asked> {
        self.consent.asked.lock().unwrap().clone()
    }

    fn trashed(&self) -> Vec<PathBuf> {
        self.trash.given.lock().unwrap().clone()
    }

    fn trash_answers(&self, answer: TrashAnswer) {
        *self.trash.answer.lock().unwrap() = answer;
    }

    fn nothing_asked_or_trashed(&self, what: &str) {
        assert!(self.asked().is_empty(), "{what}: asked {:?}", self.asked());
        assert!(
            self.trashed().is_empty(),
            "{what}: trashed {:?}",
            self.trashed()
        );
    }
}

fn s(p: &Path) -> String {
    p.to_str().unwrap().to_string()
}

fn file(path: &Path, text: &str) -> PathBuf {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
    path.to_path_buf()
}

fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap()
}

fn names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

fn json<T: serde::Serialize>(r: Result<T, String>) -> Result<Value, String> {
    r.map(|v| serde_json::to_value(v).unwrap())
}

fn ok(r: Result<Value, String>, what: &str) -> Value {
    r.unwrap_or_else(|e| panic!("{what}: refused with {e:?}"))
}

fn refused(r: Result<Value, String>, what: &str) -> String {
    match r {
        Ok(v) => panic!("{what}: accepted with {v}"),
        Err(e) => e,
    }
}

// A path the core answers, as the canonical form of `want`.
fn assert_canonical(got: &Value, want: &Path) {
    let want = fs::canonicalize(want).unwrap();
    let got = got.as_str().unwrap_or_else(|| panic!("not a path: {got}"));
    if cfg!(windows) {
        assert_eq!(fs::canonicalize(got).unwrap(), want);
        assert!(Path::new(got).is_absolute(), "{got}");
    } else {
        assert_eq!(got, s(&want));
    }
}

// A path the core answers for something no longer there: the canonical parent and the name.
fn assert_was(got: &Value, parent: &Path, name: &str) {
    let got = got.as_str().unwrap_or_else(|| panic!("not a path: {got}"));
    let parent = fs::canonicalize(parent).unwrap();
    if cfg!(windows) {
        let got = Path::new(got);
        assert!(got.is_absolute(), "{}", got.display());
        assert_eq!(fs::canonicalize(got.parent().unwrap()).unwrap(), parent);
        assert_eq!(got.file_name().unwrap(), name);
    } else {
        assert_eq!(got, s(&parent.join(name)));
    }
}

fn assert_done(v: &Value) {
    assert_eq!(v["kind"], "done", "{v}");
}

fn folds_case(dir: &Path) -> bool {
    let probe = file(&dir.join("fold-probe.txt"), "fake probe\n");
    let folds = dir.join("FOLD-PROBE.TXT").exists();
    fs::remove_file(probe).unwrap();
    folds
}

fn put_git(dir: &Path) {
    file(&dir.join(".git").join("HEAD"), "ref: refs/heads/fake\n");
}

#[test]
fn create_makes_an_empty_file() {
    let w = World::new();
    let v = ok(w.create("", "beta.ts", NewKind::File), "file");
    assert_done(&v);
    assert!(v["from"].is_null(), "{v}");
    let made = w.k.join("beta.ts");
    assert_canonical(&v["to"], &made);
    assert!(made.is_file());
    assert_eq!(fs::metadata(&made).unwrap().len(), 0);

    fs::create_dir(w.k.join("src")).unwrap();
    let v = ok(w.create("src", "gamma.ts", NewKind::File), "nested file");
    assert_canonical(&v["to"], &w.k.join("src").join("gamma.ts"));
    assert_eq!(read(&w.k.join("src").join("gamma.ts")), "");

    let v = ok(w.create("src", "lib", NewKind::Folder), "folder");
    assert_done(&v);
    assert!(v["from"].is_null(), "{v}");
    assert_canonical(&v["to"], &w.k.join("src").join("lib"));
    assert!(w.k.join("src").join("lib").is_dir());
    assert!(names(&w.k.join("src").join("lib")).is_empty());

    let v = ok(w.create("", "café notes.md", NewKind::File), "a wide name");
    assert_canonical(&v["to"], &w.k.join("café notes.md"));
}

#[test]
fn create_never_replaces() {
    let w = World::new();
    let beta = file(&w.k.join("beta.ts"), "fake keep\n");
    fs::create_dir(w.k.join("src")).unwrap();
    for (name, kind) in [
        ("beta.ts", NewKind::File),
        ("beta.ts", NewKind::Folder),
        ("src", NewKind::File),
        ("src", NewKind::Folder),
    ] {
        assert_eq!(refused(w.create("", name, kind), name), EXISTS);
    }
    assert_eq!(read(&beta), "fake keep\n");
    assert!(names(&w.k.join("src")).is_empty());

    if folds_case(&w.k) {
        assert_eq!(
            refused(w.create("", "BETA.ts", NewKind::File), "case"),
            EXISTS
        );
        assert_eq!(read(&beta), "fake keep\n");
    }
    assert_eq!(names(&w.k), ["beta.ts", "src"]);
}

#[test]
fn bad_names_are_refused_with_their_reason() {
    let w = World::new();
    let long = "x".repeat(256);
    let mut cases = vec![
        ("", "A name cannot be empty"),
        ("..", "A name cannot be . or .."),
        ("fake\\name", "A name cannot hold / or \\"),
        ("fake\u{7}bell", "A name cannot hold control characters"),
        (".GIT", "A name cannot be .git"),
        (long.as_str(), "A name can be at most 255 bytes"),
    ];
    if cfg!(windows) {
        cases.push(("fake<name", "A name cannot hold < > : \" | ? or *"));
        cases.push(("fake.", "A name cannot end with a dot or a space"));
        cases.push(("NUL", "Windows keeps this name for a device"));
    }
    for (name, line) in cases {
        for kind in [NewKind::File, NewKind::Folder] {
            assert_eq!(refused(w.create("", name, kind), name), line);
        }
    }
    assert!(names(&w.k).is_empty(), "{:?}", names(&w.k));
}

#[test]
fn create_needs_a_known_folder() {
    let w = World::new();
    let other = w.base.join("other");
    fs::create_dir(&other).unwrap();
    for cwd in [s(&other), s(&w.base.join("missing")), String::new()] {
        refused(
            json(files_create_with(
                &w.deps(),
                &cwd,
                "",
                "beta.ts",
                NewKind::File,
            )),
            &cwd,
        );
    }
    assert!(names(&other).is_empty());

    put_git(&w.k);
    let git = s(&w.k.join(".git"));
    refused(
        json(files_create_with(&w.deps(), &git, "", "x", NewKind::File)),
        "inside .git",
    );
    assert_eq!(names(&w.k.join(".git")), ["HEAD"]);

    let none = FileDeps {
        known: &[],
        ..w.deps()
    };
    refused(
        json(files_create_with(
            &none,
            &w.cwd(),
            "",
            "beta.ts",
            NewKind::File,
        )),
        "no known folder",
    );
    assert!(names(&w.k).iter().all(|n| n != "beta.ts"));
}

#[test]
fn a_folder_never_moves_into_itself_and_drive_paths_are_refused() {
    const INTO_ITSELF: &str = "A folder cannot move into itself";
    const NOT_HERE: &str = "Peroun cannot change this path here";
    let w = World::new();
    let beta = file(&w.k.join("lib").join("sub").join("beta.ts"), "fake beta\n");

    for to in ["lib/sub/lib", "lib/lib"] {
        assert_eq!(refused(w.rename("lib", to), to), INTO_ITSELF);
    }
    for rel in ["C:/fake", "c:fake", "lib\\sub"] {
        assert_eq!(refused(w.create(rel, "x.ts", NewKind::File), rel), NOT_HERE);
        assert_eq!(refused(w.rename("lib/sub/beta.ts", rel), rel), NOT_HERE);
    }
    assert_eq!(read(&beta), "fake beta\n");
    w.nothing_asked_or_trashed("refused moves");
}

#[test]
fn paths_must_stay_inside() {
    let w = World::new();
    let outside = w.base.join("outside");
    fs::create_dir(&outside).unwrap();
    let beta = file(&w.k.join("src").join("beta.ts"), "fake beta\n");
    let away = file(&outside.join("away.ts"), "fake away\n");

    let absolute = s(&outside);
    for rel in [
        "..",
        "../outside",
        "src/../..",
        "src/../../outside",
        absolute.as_str(),
    ] {
        refused(w.create(rel, "x.ts", NewKind::File), rel);
    }
    for name in ["../x.ts", "..", "src/x.ts", "x\\y.ts"] {
        refused(w.create("", name, NewKind::File), name);
    }
    for (from, to) in [
        ("src/beta.ts", "../beta.ts"),
        ("src/beta.ts", "../outside/beta.ts"),
        ("../outside/away.ts", "away.ts"),
    ] {
        refused(w.rename(from, to), &format!("{from} -> {to}"));
    }
    refused(w.delete("../outside/away.ts"), "delete outside");
    refused(w.delete(&s(&away)), "delete by absolute path");

    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(&outside, w.k.join("out")).unwrap();
        refused(w.create("out", "x.ts", NewKind::File), "through a link");
        refused(
            w.rename("src/beta.ts", "out/beta.ts"),
            "rename through a link",
        );
        refused(w.rename("out/away.ts", "away.ts"), "rename from a link");
        refused(w.delete("out/away.ts"), "delete through a link");
    }

    assert_eq!(names(&outside), ["away.ts"]);
    assert_eq!(read(&away), "fake away\n");
    assert_eq!(read(&beta), "fake beta\n");
    assert!(!w.base.join("beta.ts").exists());
    w.nothing_asked_or_trashed("outside");
}

#[test]
fn git_components_are_refused() {
    let w = World::new();
    put_git(&w.k);
    let beta = file(&w.k.join("beta.ts"), "fake beta\n");
    fs::create_dir(w.k.join("src")).unwrap();

    refused(w.create(".git", "x", NewKind::File), "create inside .git");
    refused(
        w.create(".git", "objects", NewKind::Folder),
        "folder inside .git",
    );
    for name in [".git", ".GIT", ".Git"] {
        refused(w.create("", name, NewKind::Folder), name);
        refused(w.create("src", name, NewKind::File), name);
    }
    for (from, to) in [
        ("beta.ts", ".git/beta.ts"),
        ("beta.ts", "src/.git"),
        ("beta.ts", "src/.GIT"),
        (".git/HEAD", "HEAD"),
        (".git", "git"),
    ] {
        refused(w.rename(from, to), &format!("{from} -> {to}"));
    }
    refused(w.delete(".git/HEAD"), "delete inside .git");
    refused(w.delete(".git"), "delete .git");

    assert_eq!(names(&w.k.join(".git")), ["HEAD"]);
    assert_eq!(read(&beta), "fake beta\n");
    assert!(names(&w.k.join("src")).is_empty());
    w.nothing_asked_or_trashed(".git");
}

#[test]
fn config_paths_are_refused() {
    let w = World::new();
    let settings = w.k.join(".claude").join("settings.json");
    fs::create_dir_all(settings.parent().unwrap()).unwrap();
    assert!(
        config_route(&settings, &w.roots, &w.known).is_some(),
        "the fixture's settings file routes"
    );
    assert_eq!(
        refused(
            w.create(".claude", "settings.json", NewKind::File),
            "create"
        ),
        CONFIG
    );
    assert!(!settings.exists());

    file(&settings, "{}\n");
    let notes = file(&w.k.join("notes.md"), "fake notes\n");
    assert!(
        config_route(&w.k.join("CLAUDE.md"), &w.roots, &w.known).is_some(),
        "the fixture's instructions file routes"
    );
    assert_eq!(
        refused(w.rename("notes.md", "CLAUDE.md"), "rename onto a route"),
        CONFIG
    );
    assert_eq!(
        refused(
            w.rename(".claude/settings.json", "settings.json"),
            "rename a route"
        ),
        CONFIG
    );
    assert_eq!(refused(w.delete(".claude/settings.json"), "delete"), CONFIG);
    if cfg!(any(target_os = "macos", windows)) {
        assert_eq!(
            refused(w.rename("notes.md", "claude.MD"), "a folded name"),
            CONFIG
        );
    }
    assert_eq!(read(&settings), "{}\n");
    assert_eq!(read(&notes), "fake notes\n");
    assert!(!w.k.join("CLAUDE.md").exists());
    assert!(!w.k.join("settings.json").exists());
    w.nothing_asked_or_trashed("config");
}

#[test]
fn rename_answers_both_canonical_paths() {
    let w = World::new();
    let beta = file(&w.k.join("src").join("beta.ts"), "fake beta\n");
    fs::create_dir(w.k.join("lib")).unwrap();

    let v = ok(w.rename("src/beta.ts", "lib/beta2.ts"), "move");
    assert_done(&v);
    assert_was(&v["from"], &w.k.join("src"), "beta.ts");
    let moved = w.k.join("lib").join("beta2.ts");
    assert_canonical(&v["to"], &moved);
    assert!(!beta.exists());
    assert_eq!(read(&moved), "fake beta\n");

    let v = ok(w.rename("src", "source"), "folder");
    assert_was(&v["from"], &w.k, "src");
    assert_canonical(&v["to"], &w.k.join("source"));
    assert!(!w.k.join("src").exists());

    file(&w.k.join("alpha.ts"), "fake alpha\n");
    assert_eq!(
        refused(w.rename("alpha.ts", "lib/beta2.ts"), "onto a file"),
        EXISTS
    );
    assert_eq!(
        refused(w.rename("alpha.ts", "lib"), "onto a folder"),
        EXISTS
    );
    refused(w.rename("missing.ts", "found.ts"), "no source");
    refused(w.rename("alpha.ts", "nowhere/alpha.ts"), "no target folder");
    assert!(!w.k.join("nowhere").exists());
    assert_eq!(read(&w.k.join("alpha.ts")), "fake alpha\n");
    assert_eq!(read(&moved), "fake beta\n");

    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(w.k.join("lib"), w.k.join("alias")).unwrap();
        let v = ok(w.rename("alias/beta2.ts", "beta3.ts"), "through a link");
        assert_was(&v["from"], &w.k.join("lib"), "beta2.ts");
        assert_canonical(&v["to"], &w.k.join("beta3.ts"));
        assert!(
            fs::symlink_metadata(w.k.join("alias"))
                .unwrap()
                .file_type()
                .is_symlink()
        );
    }
}

#[cfg(any(target_os = "macos", windows))]
#[test]
fn case_only_renames_work_where_case_folds() {
    let w = World::new();
    if !folds_case(&w.k) {
        eprintln!("case_only_renames_work_where_case_folds skipped: this volume keeps case apart");
        return;
    }
    file(&w.k.join("beta.ts"), "fake beta\n");
    let v = ok(w.rename("beta.ts", "Beta.ts"), "file");
    assert_done(&v);
    assert_eq!(names(&w.k), ["Beta.ts"]);
    assert_eq!(read(&w.k.join("Beta.ts")), "fake beta\n");
    assert!(v["to"].as_str().unwrap().ends_with("Beta.ts"), "{v}");

    file(&w.k.join("src").join("a.ts"), "fake a\n");
    ok(w.rename("src", "Src"), "folder");
    assert_eq!(names(&w.k), ["Beta.ts", "Src"]);
    assert_eq!(names(&w.k.join("Src")), ["a.ts"]);
    assert!(
        names(&w.k).iter().all(|n| !n.starts_with(".peroun-")),
        "a temporary name is left"
    );
}

#[test]
fn the_folder_itself_is_never_moved() {
    let w = World::new();
    file(&w.k.join("beta.ts"), "fake beta\n");
    fs::create_dir(w.k.join("src")).unwrap();
    for from in ["", ".", "src/..", "./"] {
        refused(w.rename(from, "moved"), &format!("rename {from:?}"));
        refused(w.rename(from, "src/moved"), &format!("move {from:?}"));
        refused(w.delete(from), &format!("delete {from:?}"));
    }
    assert!(w.k.is_dir());
    assert_eq!(names(&w.k), ["beta.ts", "src"]);
    assert!(names(&w.k.join("src")).is_empty());
    w.nothing_asked_or_trashed("the folder itself");
}

#[test]
fn known_and_session_folders_are_never_moved_or_deleted() {
    let mut w = World::new();
    for dir in ["inner", "deep/known2", "work/session", "free"] {
        fs::create_dir_all(w.k.join(dir)).unwrap();
    }
    w.known = vec![
        w.k.clone(),
        w.k.join("inner"),
        w.k.join("deep").join("known2"),
    ];
    w.sessions = vec![w.k.join("work").join("session")];

    for rel in ["inner", "deep/known2", "deep", "work/session", "work"] {
        refused(w.rename(rel, "moved"), &format!("rename {rel}"));
        refused(w.rename(rel, "free/moved"), &format!("move {rel}"));
        refused(w.delete(rel), &format!("delete {rel}"));
    }
    for dir in ["inner", "deep/known2", "work/session"] {
        assert!(w.k.join(dir).is_dir(), "{dir}");
    }
    assert!(!w.k.join("moved").exists());
    assert!(names(&w.k.join("free")).is_empty());
    w.nothing_asked_or_trashed("known and session folders");

    let v = ok(w.delete("free"), "an unrelated folder");
    assert_done(&v);
    assert_eq!(w.trashed(), [w.k.join("free")]);
}

#[cfg(unix)]
#[test]
fn git_through_a_link_is_refused() {
    let w = World::new();
    put_git(&w.k);
    let beta = file(&w.k.join("beta.ts"), "fake beta\n");
    std::os::unix::fs::symlink(".git", w.k.join("x")).unwrap();

    refused(w.create("x", "y", NewKind::File), "create through x");
    refused(
        w.create("x", "objects", NewKind::Folder),
        "folder through x",
    );
    refused(w.rename("beta.ts", "x/beta.ts"), "move into x");
    refused(w.rename("x/HEAD", "HEAD"), "move out of x");
    refused(w.delete("x/HEAD"), "delete through x");

    assert_eq!(names(&w.k.join(".git")), ["HEAD"]);
    assert_eq!(read(&beta), "fake beta\n");
    w.nothing_asked_or_trashed("x -> .git");
}

#[test]
fn format_characters_are_refused_in_names() {
    let w = World::new();
    let beta = file(&w.k.join("beta.ts"), "fake beta\n");
    for name in [
        "beta\u{200B}.ts",
        "\u{202E}st.ateb",
        "\u{FEFF}beta.ts",
        ".gi\u{200D}t",
        "beta\u{2060}.ts",
        "beta\u{E0041}.ts",
    ] {
        refused(
            w.create("", name, NewKind::File),
            &format!("create {name:?}"),
        );
        refused(
            w.create("", name, NewKind::Folder),
            &format!("folder {name:?}"),
        );
        refused(w.rename("beta.ts", name), &format!("rename {name:?}"));
    }
    assert_eq!(names(&w.k), ["beta.ts"]);
    assert_eq!(read(&beta), "fake beta\n");

    ok(w.rename("beta.ts", "bêta.ts"), "a plain wide name");
}

#[test]
fn nested_repositories_are_never_deleted() {
    let w = World::new();
    put_git(&w.k.join("vendor"));
    file(&w.k.join("vendor").join("a.ts"), "fake a\n");
    put_git(&w.k.join("vendor2").join("lib"));
    file(
        &w.k.join("sub").join("mod").join(".git"),
        "gitdir: ../../fake\n",
    );
    fs::create_dir(w.k.join("free")).unwrap();

    for rel in ["vendor", "vendor2", "vendor2/lib", "sub", "sub/mod"] {
        refused(w.delete(rel), &format!("delete {rel}"));
        refused(w.rename(rel, "free/moved"), &format!("move {rel}"));
    }
    assert_eq!(names(&w.k.join("vendor")), [".git", "a.ts"]);
    assert_eq!(names(&w.k.join("vendor2").join("lib")), [".git"]);
    assert_eq!(names(&w.k.join("sub").join("mod")), [".git"]);
    assert!(names(&w.k.join("free")).is_empty());
    w.nothing_asked_or_trashed("nested repositories");
}

#[test]
fn delete_asks_and_cancel_keeps_the_file() {
    let w = World::new();
    w.answer(false);
    let beta = file(&w.k.join("src").join("beta.ts"), "fake beta\n");
    let v = ok(w.delete("src/beta.ts"), "cancel");
    assert_eq!(v["kind"], "cancelled", "{v}");
    assert_eq!(w.asked(), [("beta.ts".to_string(), None)]);
    assert!(w.trashed().is_empty());
    assert_eq!(read(&beta), "fake beta\n");
}

#[test]
fn delete_counts_a_folder_to_the_cap() {
    let w = World::new();
    w.answer(false);
    for (folder, n) in [("some", 214u32), ("many", 10_001)] {
        let dir = w.k.join(folder);
        fs::create_dir(&dir).unwrap();
        for i in 0..n {
            fs::write(dir.join(format!("f{i}.txt")), "").unwrap();
        }
    }
    assert_eq!(ok(w.delete("some"), "some")["kind"], "cancelled");
    assert_eq!(ok(w.delete("many"), "many")["kind"], "cancelled");
    assert_eq!(
        w.asked(),
        [
            ("some".to_string(), Some((214, false))),
            ("many".to_string(), Some((10_000, true))),
        ]
    );
    assert!(w.trashed().is_empty());
    assert_eq!(names(&w.k), ["many", "some"]);

    let capped = delete_text("many", Some((10_000, true))).unwrap();
    assert!(capped.contains(NOT_EVERY_ITEM), "{capped}");
    let counted = delete_text("some", Some((214, false))).unwrap();
    assert!(!counted.contains(NOT_EVERY_ITEM), "{counted}");
}

#[test]
fn delete_goes_to_the_trash() {
    let w = World::new();
    let beta = file(&w.k.join("src").join("beta.ts"), "fake beta\n");
    let v = ok(w.delete("src/beta.ts"), "file");
    assert_done(&v);
    assert_eq!(w.asked(), [("beta.ts".to_string(), None)]);
    assert_eq!(w.trashed(), std::slice::from_ref(&beta));
    assert!(!beta.exists());

    file(&w.k.join("lib").join("a.ts"), "fake a\n");
    file(&w.k.join("lib").join("b.ts"), "fake b\n");
    ok(w.delete("lib"), "folder");
    assert_eq!(w.asked()[1], ("lib".to_string(), Some((2, false))));
    assert_eq!(w.trashed()[1], w.k.join("lib"));
    assert!(!w.k.join("lib").exists());

    #[cfg(unix)]
    {
        let gamma = file(&w.k.join("src").join("gamma.ts"), "fake gamma\n");
        std::os::unix::fs::symlink(w.k.join("src"), w.k.join("alias")).unwrap();
        ok(w.delete("alias/gamma.ts"), "through a link");
        assert_eq!(w.trashed()[2], gamma, "the canonical parent and the name");
        assert!(
            fs::symlink_metadata(w.k.join("alias"))
                .unwrap()
                .file_type()
                .is_symlink()
        );
    }
}

#[test]
fn no_trash_refuses_the_delete() {
    let w = World::new();
    let beta = file(&w.k.join("beta.ts"), "fake beta\n");
    w.trash_answers(TrashAnswer::NoTrash);
    assert_eq!(refused(w.delete("beta.ts"), "no Trash"), NO_TRASH);
    assert_eq!(read(&beta), "fake beta\n");

    w.trash_answers(TrashAnswer::LinkResolved);
    assert_eq!(refused(w.delete("beta.ts"), "a link resolved"), LINK_HERE);
    assert_eq!(read(&beta), "fake beta\n");
    assert_eq!(w.trashed().len(), 2);
}

#[cfg(unix)]
#[test]
fn links_are_trashed_as_links() {
    use std::os::unix::fs::symlink;

    let w = World::new();
    let target = file(&w.k.join("target.ts"), "fake target\n");
    symlink(&target, w.k.join("l")).unwrap();
    fs::create_dir(w.k.join("src")).unwrap();
    file(&w.k.join("src").join("a.ts"), "fake a\n");
    symlink(w.k.join("src"), w.k.join("ld")).unwrap();

    ok(w.delete("l"), "a link to a file");
    ok(w.delete("ld"), "a link to a folder");
    assert_eq!(
        w.asked(),
        [("l".to_string(), None), ("ld".to_string(), None)]
    );
    assert_eq!(w.trashed(), [w.k.join("l"), w.k.join("ld")]);
    assert!(fs::symlink_metadata(w.k.join("l")).is_err());
    assert!(fs::symlink_metadata(w.k.join("ld")).is_err());
    assert_eq!(read(&target), "fake target\n");
    assert_eq!(names(&w.k.join("src")), ["a.ts"]);

    let renamed = file(&w.k.join("other.ts"), "fake other\n");
    symlink(&renamed, w.k.join("l2")).unwrap();
    ok(w.rename("l2", "l3"), "rename a link");
    assert!(
        fs::symlink_metadata(w.k.join("l3"))
            .unwrap()
            .file_type()
            .is_symlink()
    );
    assert_eq!(read(&renamed), "fake other\n");

    if std::env::var("PEROUN_SYSTEM_TRASH_TESTS").as_deref() == Ok("1") {
        let system = peroun_edit::files::SystemTrash;
        let deps = FileDeps {
            trash: &system,
            ..w.deps()
        };
        match json(files_delete_with(&deps, &w.cwd(), "l3")) {
            Ok(v) => {
                assert_done(&v);
                assert!(fs::symlink_metadata(w.k.join("l3")).is_err());
            }
            Err(e) => assert_eq!(e, LINK_HERE),
        }
        assert_eq!(read(&renamed), "fake other\n");
    } else {
        eprintln!(
            "links_are_trashed_as_links: the system Trash part skipped; PEROUN_SYSTEM_TRASH_TESTS \
             is not 1"
        );
    }
}

#[cfg(windows)]
#[test]
fn windows_reserved_names_are_refused_by_the_host() {
    let w = World::new();
    for name in [
        "con.txt", "CON", "nul.md", "com1", "LPT9.log", "aux", "name.", "name ", "a:b", "a?b",
        "a*b", "a|b", "a<b", "a>b", "a\"b",
    ] {
        refused(w.create("", name, NewKind::File), name);
    }
    file(&w.k.join("beta.ts"), "fake beta\n");
    refused(w.rename("beta.ts", "prn.ts"), "rename to prn.ts");
    assert_eq!(names(&w.k), ["beta.ts"]);
}

#[cfg(windows)]
#[test]
fn short_names_reach_no_git_folder() {
    let w = World::new();
    put_git(&w.k);
    let beta = file(&w.k.join("beta.ts"), "fake beta\n");
    refused(
        w.create("GIT~1", "x", NewKind::File),
        "create through GIT~1",
    );
    refused(w.rename("beta.ts", "GIT~1/beta.ts"), "move into GIT~1");
    refused(w.rename("GIT~1/HEAD", "HEAD"), "move out of GIT~1");
    refused(w.delete("GIT~1/HEAD"), "delete through GIT~1");
    assert_eq!(names(&w.k.join(".git")), ["HEAD"]);
    assert_eq!(read(&beta), "fake beta\n");
    w.nothing_asked_or_trashed("GIT~1");
}

#[cfg(windows)]
#[test]
fn a_held_file_says_it_is_in_use() {
    use std::os::windows::fs::OpenOptionsExt;

    if std::env::var("PEROUN_SYSTEM_TRASH_TESTS").as_deref() != Ok("1") {
        eprintln!("a_held_file_says_it_is_in_use skipped: PEROUN_SYSTEM_TRASH_TESTS is not 1");
        return;
    }
    let w = World::new();
    let beta = file(&w.k.join("beta.ts"), "fake beta\n");
    let held = fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(&beta)
        .unwrap();
    assert_eq!(
        refused(w.rename("beta.ts", "gamma.ts"), "held"),
        "beta.ts is in use by another program; close it and try again"
    );
    drop(held);
    assert_eq!(read(&beta), "fake beta\n");
    assert!(!w.k.join("gamma.ts").exists());
}
