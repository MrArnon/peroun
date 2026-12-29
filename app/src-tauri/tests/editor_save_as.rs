use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use peroun_config::Roots;
use peroun_config::locations::roots;
use peroun_edit::text::hash_hex;
use peroun_lib::ResolvedPaths;
use peroun_lib::config::write::config_route;
use peroun_lib::editor::WriteEnds;
use peroun_lib::editor::save::{editor_open_with, editor_save_as_with};
use peroun_lib::viewer::ViewKind;
use peroun_lib::viewer::access::{Origin, ViewerState};
use peroun_paths::{Env, Os};
use serde_json::Value;

const CONFIG: &str = "Change agent configuration files in the configuration view";
const DIRTY: &str = "is open with unsaved changes";
const OLD: &str = "fake-sample old\nline two\n";
const NEW: &str = "fake-sample new\nline two\nline three\n";

struct World {
    _tmp: tempfile::TempDir,
    base: PathBuf,
    k: PathBuf,
    config: PathBuf,
    known: Vec<PathBuf>,
    roots: Roots,
    state: ViewerState,
    source: PathBuf,
    id: String,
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

impl World {
    fn new() -> Self {
        let tmp = tempfile::tempdir().unwrap();
        let base = fs::canonicalize(tmp.path()).unwrap();
        let k = base.join("k");
        let config = base.join("config");
        for dir in [&k, &config, &base.join("home")] {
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
        let roots = roots(&env, Some(k.as_path()));
        let known = vec![k.clone()];
        let source = file(&k.join("src").join("a.txt"), OLD);
        let state = ViewerState::default();
        let (id, _) = state
            .admit(&s(&source), &ResolvedPaths::new(8), &known)
            .unwrap_or_else(|e| panic!("admit refused: {e}"));
        opened_as(&state, &id);
        World {
            _tmp: tmp,
            base,
            k,
            config,
            known,
            roots,
            state,
            source,
            id,
        }
    }

    fn save_as(&self, target: Option<&Path>, dirty: &[String]) -> Result<Value, String> {
        self.save_as_text(NEW, WriteEnds::Lf, target, dirty)
    }

    fn save_as_text(
        &self,
        text: &str,
        ends: WriteEnds,
        target: Option<&Path>,
        dirty: &[String],
    ) -> Result<Value, String> {
        editor_save_as_with(
            &self.state,
            &self.id,
            text,
            ends,
            target,
            dirty,
            &self.known,
            &self.roots,
        )
        .map(|v| serde_json::to_value(v).unwrap())
    }

    fn source_kept(&self) {
        assert_eq!(read(&self.source), OLD, "the old file changed");
    }
}

// The kind `viewer_open` would have recorded for the id.
#[allow(clippy::let_unit_value)]
fn opened_as(state: &ViewerState, id: &str) {
    let _ = state.record_kind(id, ViewKind::Code);
}

fn saved(r: Result<Value, String>, what: &str) -> Value {
    let v = r.unwrap_or_else(|e| panic!("{what}: refused with {e:?}"));
    assert_eq!(v["kind"], "saved", "{what}: {v}");
    v
}

fn refused(r: Result<Value, String>, what: &str) -> String {
    match r {
        Ok(v) => panic!("{what}: accepted with {v}"),
        Err(e) => e,
    }
}

fn assert_path(got: &Value, want: &Path) {
    let want = fs::canonicalize(want).unwrap();
    let got = got.as_str().unwrap_or_else(|| panic!("not a path: {got}"));
    if cfg!(windows) {
        assert_eq!(fs::canonicalize(got).unwrap(), want);
    } else {
        assert_eq!(got, s(&want));
    }
}

fn assert_base(v: &Value, bytes: &[u8]) {
    assert_eq!(v["base"]["hash"], hash_hex(bytes), "{v}");
    assert_eq!(v["base"]["bytes"], bytes.len(), "{v}");
}

fn new_id(w: &World, v: &Value) -> String {
    let id = v["id"].as_str().unwrap_or_else(|| panic!("no id: {v}"));
    assert_ne!(id, w.id, "the new file has the old id");
    id.to_string()
}

#[test]
fn save_as_creates_the_target_and_grants_it() {
    let w = World::new();
    let target = w.k.join("src").join("b.txt");
    let v = saved(w.save_as(Some(target.as_path()), &[]), "new target");
    assert_path(&v["path"], &target);
    assert_eq!(read(&target), NEW);
    assert_base(&v, NEW.as_bytes());
    w.source_kept();

    let id = new_id(&w, &v);
    assert_eq!(w.state.origin(&id), Some(Origin::Known));
    opened_as(&w.state, &id);
    let opened = serde_json::to_value(
        editor_open_with(&w.state, &id, &w.known)
            .unwrap_or_else(|e| panic!("the new file does not open: {e}")),
    )
    .unwrap();
    assert_eq!(opened["text"], NEW);
    assert_eq!(opened["writable"], true, "{opened}");

    let crlf = w.k.join("docs").join("c.txt");
    fs::create_dir_all(crlf.parent().unwrap()).unwrap();
    let v = saved(
        w.save_as_text(
            "fake one\nfake two\n",
            WriteEnds::Crlf,
            Some(crlf.as_path()),
            &[],
        ),
        "crlf",
    );
    let bytes = b"fake one\r\nfake two\r\n";
    assert_eq!(fs::read(&crlf).unwrap(), bytes);
    assert_base(&v, bytes);
    assert_eq!(names(&w.k.join("src")), ["a.txt", "b.txt"]);
}

#[test]
fn save_as_replaces_after_the_dialog_asked() {
    let w = World::new();
    let target = file(&w.k.join("src").join("b.txt"), "fake other\n");
    let v = saved(w.save_as(Some(target.as_path()), &[]), "existing target");
    assert_path(&v["path"], &target);
    assert_eq!(read(&target), NEW);
    assert_base(&v, NEW.as_bytes());
    w.source_kept();
    assert_eq!(names(&w.k.join("src")), ["a.txt", "b.txt"]);

    let folder = w.k.join("src").join("folder");
    file(&folder.join("inside.txt"), "fake inside\n");
    refused(w.save_as(Some(folder.as_path()), &[]), "a folder");
    assert!(folder.is_dir());
    assert_eq!(names(&folder), ["inside.txt"]);
}

#[test]
fn save_as_refuses_a_dirty_target() {
    let w = World::new();
    let target = file(&w.k.join("src").join("beta.ts"), "fake dirty\n");
    let dirty = vec![s(&target)];
    let e = refused(w.save_as(Some(target.as_path()), &dirty), "dirty");
    assert!(e.contains(DIRTY), "{e}");
    assert!(e.contains("beta.ts"), "{e}");
    assert_eq!(read(&target), "fake dirty\n");
    w.source_kept();

    let other = vec![s(&w.k.join("src").join("unrelated.ts"))];
    saved(
        w.save_as(Some(target.as_path()), &other),
        "another file is dirty",
    );
    assert_eq!(read(&target), NEW);
}

#[test]
fn save_as_refuses_git_and_config_targets() {
    let w = World::new();
    file(&w.k.join(".git").join("HEAD"), "ref: refs/heads/fake\n");
    let in_git = w.k.join(".git").join("x.txt");
    refused(w.save_as(Some(in_git.as_path()), &[]), ".git");
    let head = w.k.join(".git").join("HEAD");
    refused(w.save_as(Some(head.as_path()), &[]), ".git/HEAD");
    assert_eq!(names(&w.k.join(".git")), ["HEAD"]);
    assert_eq!(read(&head), "ref: refs/heads/fake\n");

    let upper = w.k.join("vendor").join(".GIT");
    fs::create_dir_all(&upper).unwrap();
    refused(w.save_as(Some(upper.join("y.txt").as_path()), &[]), ".GIT");
    assert!(!upper.join("y.txt").exists());

    let settings = w.k.join(".claude").join("settings.json");
    fs::create_dir_all(settings.parent().unwrap()).unwrap();
    assert!(
        config_route(&settings, &w.roots, &w.known).is_some(),
        "the fixture's settings file routes"
    );
    assert_eq!(
        refused(w.save_as(Some(settings.as_path()), &[]), "new settings"),
        CONFIG
    );
    assert!(!settings.exists());

    let instructions = file(&w.k.join("CLAUDE.md"), "fake instructions\n");
    assert_eq!(
        refused(w.save_as(Some(instructions.as_path()), &[]), "instructions"),
        CONFIG
    );
    assert_eq!(read(&instructions), "fake instructions\n");

    let user = file(&w.config.join("settings.json"), "{}\n");
    assert_eq!(
        refused(w.save_as(Some(user.as_path()), &[]), "user settings"),
        CONFIG
    );
    assert_eq!(read(&user), "{}\n");
    w.source_kept();
}

#[test]
fn save_as_outside_known_folders_is_picked() {
    let w = World::new();
    let elsewhere = w.base.join("elsewhere");
    fs::create_dir(&elsewhere).unwrap();
    let target = elsewhere.join("c.txt");
    let v = saved(w.save_as(Some(target.as_path()), &[]), "outside");
    assert_path(&v["path"], &target);
    assert_eq!(read(&target), NEW);
    let id = new_id(&w, &v);
    assert_eq!(w.state.origin(&id), Some(Origin::Picked));
    w.source_kept();

    let missing = w.base.join("missing").join("d.txt");
    refused(w.save_as(Some(missing.as_path()), &[]), "no folder");
    assert!(!w.base.join("missing").exists());
}

#[test]
fn cancelled_save_as_writes_nothing() {
    let w = World::new();
    let before = names(&w.k.join("src"));
    let v = w
        .save_as(None, &[])
        .unwrap_or_else(|e| panic!("cancel refused: {e}"));
    assert_eq!(v["kind"], "cancelled", "{v}");
    assert_eq!(names(&w.k.join("src")), before);
    assert_eq!(names(&w.k), ["src"]);
    w.source_kept();
}
