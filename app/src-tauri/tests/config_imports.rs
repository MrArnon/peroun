use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use peroun_config::scan::{stamp, walk_paths};
use peroun_config::{ItemKind, Level};
use peroun_lib::config::files;
use peroun_lib::config::overview::{OverviewDeps, overview_with};
use peroun_lib::config::types::{
    CodeChange, ConfigDeps, ConfigProvenance, ConfigState, Consent, MAX_IMPORT_BYTES_TOTAL, NoKeys,
    TEXT_IMPORT_BUDGET, TEXT_IMPORT_MISSING, TEXT_IMPORT_OUTSIDE, TEXT_LINKS_OUT, Written,
};
use peroun_lib::viewer::access::ViewerState;
use peroun_paths::{Env, Os};
use serde_json::Value;

const MASK: &str = "•••";
const SKILL: &str = "---\nname: demo\ndescription: Fake skill\n---\nFake body.\n";

struct Never;

impl Consent for Never {
    fn confirm_code(&self, _: &[CodeChange]) -> bool {
        false
    }

    fn confirm_secret(&self, _: &[String]) -> bool {
        false
    }

    fn confirm_run(&self, _: &str, _: &str) -> bool {
        false
    }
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

// The config directory is `<home>/.claude`, as the agent host names it with no override.
struct Rig {
    _tmp: tempfile::TempDir,
    base: PathBuf,
    config: PathBuf,
    project: PathBuf,
    scratch: PathBuf,
    env: Env,
    known: Vec<PathBuf>,
    state: ConfigState,
    viewer: ViewerState,
}

impl Rig {
    fn new() -> Rig {
        let tmp = tempfile::tempdir().unwrap();
        let base = fs::canonicalize(tmp.path()).unwrap();
        let r = Rig::at(tmp, base);
        fs::create_dir_all(&r.config).unwrap();
        r
    }

    fn at(tmp: tempfile::TempDir, base: PathBuf) -> Rig {
        let home = base.join("home");
        let project = base.join("work").join("alpha");
        let scratch = base.join("scratch");
        for dir in [&home, &project, &scratch] {
            fs::create_dir_all(dir).unwrap();
        }
        let env = Env {
            os: host_os(),
            home: home.clone(),
            vars: HashMap::new(),
            path: Vec::new(),
        };
        let state = ConfigState::new(base.join("backups"), base.join("agent-config.json"));
        Rig {
            _tmp: tmp,
            config: home.join(".claude"),
            known: vec![project.clone()],
            base,
            project,
            scratch,
            env,
            state,
            viewer: ViewerState::default(),
        }
    }

    fn overview(&self, folder: Option<&Path>) -> Value {
        let prov = |_: &Path| -> Result<ConfigProvenance, String> { Err("fake: none".into()) };
        let deps = OverviewDeps {
            env: &self.env,
            known: &self.known,
            ids: &self.state.ids,
            off: &self.state.off,
            live: &[],
            profiles: &[],
            scratch: &self.scratch,
            provenance: &prov,
            rulings: None,
        };
        let folder = folder.map(|f| f.to_string_lossy().into_owned());
        let o = overview_with(&deps, folder.as_deref()).unwrap_or_else(|e| panic!("{e}"));
        serde_json::to_value(o).unwrap()
    }

    fn project_overview(&self) -> Value {
        self.overview(Some(&self.project))
    }

    fn run<R>(&self, f: impl FnOnce(&ConfigDeps<'_>) -> R) -> R {
        let announce = |_: &Written| {};
        let deps = ConfigDeps {
            env: &self.env,
            known: &self.known,
            state: &self.state,
            viewer: &self.viewer,
            consent: &Never,
            live: &[],
            announce: &announce,
            now_ms: 1_700_000_000_000,
            keys: &NoKeys,
        };
        f(&deps)
    }
}

fn put(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

// A path as an instruction file would spell it: no Windows `\\?\` prefix.
fn plain(p: &Path) -> String {
    let s = p.to_string_lossy();
    s.strip_prefix(r"\\?\").unwrap_or(&s).to_string()
}

fn same(shown: &str, want: &Path) -> bool {
    match (fs::canonicalize(shown), fs::canonicalize(want)) {
        (Ok(a), Ok(b)) => a == b,
        _ => Path::new(shown) == want,
    }
}

fn items(o: &Value) -> Vec<&Value> {
    o["levels"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|l| l["items"].as_array().unwrap())
        .collect()
}

fn item_at<'a>(o: &'a Value, kind: &str, path: &Path) -> &'a Value {
    items(o)
        .into_iter()
        .find(|i| i["kind"] == kind && i["importSpec"].is_null() && same(text(&i["path"]), path))
        .unwrap_or_else(|| panic!("no {kind} item at {}: {o}", path.display()))
}

fn text(v: &Value) -> &str {
    v.as_str().unwrap_or_default()
}

fn spec(i: &Value) -> Option<&str> {
    i["importSpec"].as_str().map(|s| s.trim_start_matches('@'))
}

// Whether an import row names `tail`: its spec ends with it, or its path does (a masked word
// can hide part of an absolute spec).
fn names(i: &Value, tail: &str) -> bool {
    let path = text(&i["path"]).replace('\\', "/");
    spec(i).is_some_and(|s| s.ends_with(tail) || path.ends_with(&format!("/{tail}")))
}

// The imports listed under `parent` that name `tail`.
fn under<'a>(o: &'a Value, parent: &Value, tail: &str) -> Vec<&'a Value> {
    items(o)
        .into_iter()
        .filter(|i| &i["parent"] == parent && names(i, tail))
        .collect()
}

fn import<'a>(o: &'a Value, parent: &Value, tail: &str) -> &'a Value {
    match under(o, parent, tail).as_slice() {
        [one] => one,
        other => panic!("{} imports ending {tail} under {parent}: {o}", other.len()),
    }
}

fn no_import(o: &Value, needle: &str) {
    let hits: Vec<&Value> = items(o)
        .into_iter()
        .filter(|i| {
            spec(i).is_some_and(|s| s.contains(needle) || text(&i["path"]).contains(needle))
        })
        .collect();
    assert!(hits.is_empty(), "{needle} was followed: {hits:?}");
}

fn is_cfg(id: &Value) -> bool {
    text(id).starts_with("cfg-")
}

fn is_imp(id: &Value) -> bool {
    text(id)
        .strip_prefix("imp-")
        .is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
}

#[cfg(unix)]
fn link_dir(target: &Path, link: &Path) -> std::io::Result<()> {
    std::os::unix::fs::symlink(target, link)
}

#[cfg(windows)]
fn link_dir(target: &Path, link: &Path) -> std::io::Result<()> {
    std::os::windows::fs::symlink_dir(target, link)
}

fn rule_chain(rules: &Path, notes: &Path) {
    put(&rules.join("x.md"), "Fake rule.\n@../notes/y.md\n");
    put(&notes.join("y.md"), "Fake note.\n");
}

// `x.md` is read (its import `y.md` is listed under it) and has a config id.
fn assert_rule_chain(o: &Value, parent: &Value) {
    let x = import(o, parent, ".claude/rules/x.md");
    assert!(is_cfg(&x["id"]), "{x}");
    assert_eq!(x["problem"], Value::Null, "{x}");
    assert_ne!(x["readOnly"], TEXT_IMPORT_OUTSIDE, "{x}");
    let y = import(o, &x["id"], "../notes/y.md");
    assert_eq!(y["problem"], Value::Null, "{y}");
}

#[test]
fn overview_lists_skill_files_and_imports() {
    let r = Rig::new();
    let demo = r.config.join("skills").join("demo");
    put(&demo.join("SKILL.md"), SKILL);
    put(
        &demo.join("scripts").join("check.sh"),
        "#!/bin/sh\necho fake\n",
    );
    put(&demo.join("ref").join("a.md"), "Fake reference.\n");
    #[cfg(unix)]
    {
        put(
            &r.base.join("elsewhere").join("linked.sh"),
            "echo fake-out\n",
        );
        link_dir(&r.base.join("elsewhere/linked.sh"), &demo.join("linked.sh")).unwrap();
    }
    put(
        &r.project.join("CLAUDE.md"),
        "Fake project.\n@docs/a.md\n@missing.md\n",
    );
    put(&r.project.join("docs").join("a.md"), "Fake doc.\n");

    let o = r.project_overview();
    let skill = items(&o)
        .into_iter()
        .find(|i| i["kind"] == "skill" && i["name"] == "demo")
        .unwrap_or_else(|| panic!("no skill: {o}"));
    let files: Vec<&Value> = items(&o)
        .into_iter()
        .filter(|i| i["kind"] == "skillFile")
        .collect();
    let mut names: Vec<&str> = files.iter().map(|f| text(&f["name"])).collect();
    names.sort_unstable();
    let mut want = vec!["ref/a.md", "scripts/check.sh"];
    if cfg!(unix) {
        want.insert(0, "linked.sh");
    }
    assert_eq!(names, want, "{o}");
    for f in &files {
        assert_eq!(f["parent"], skill["id"], "{f}");
        assert_eq!(f["level"], "user", "{f}");
        assert!(is_cfg(&f["id"]), "{f}");
        let entry = r.state.ids.entry(text(&f["id"])).unwrap();
        assert_eq!(entry.kind, ItemKind::SkillFile, "{f}");
        assert_eq!((entry.level, entry.folder), (Level::User, None), "{f}");
        let shown = if f["name"] == "linked.sh" {
            Value::from(TEXT_LINKS_OUT)
        } else {
            Value::Null
        };
        assert_eq!(f["readOnly"], shown, "{f}");
    }

    let claude = item_at(&o, "instructions", &r.project.join("CLAUDE.md"));
    assert_eq!(claude["parent"], Value::Null);
    let doc = import(&o, &claude["id"], "docs/a.md");
    assert_eq!(doc["kind"], "instructions");
    assert_eq!(doc["level"], claude["level"]);
    assert_eq!(doc["problem"], Value::Null, "{doc}");
    assert_eq!(doc["readOnly"], TEXT_IMPORT_OUTSIDE, "{doc}");
    assert!(is_imp(&doc["id"]), "{doc}");
    let missing = import(&o, &claude["id"], "missing.md");
    assert_eq!(missing["problem"], TEXT_IMPORT_MISSING, "{missing}");

    config_reached_through_a_link();
    home_named_otherwise();
}

// `<home>/.claude` is a link to the real folder; Roots names the link, unresolved.
fn config_reached_through_a_link() {
    let tmp = tempfile::tempdir().unwrap();
    let base = fs::canonicalize(tmp.path()).unwrap();
    let r = Rig::at(tmp, base);
    let real = r.base.join("real-config");
    fs::create_dir_all(&real).unwrap();
    if let Err(e) = link_dir(&real, &r.config) {
        eprintln!("skipped the linked config directory: this runner cannot make a link ({e})");
        return;
    }
    rule_chain(&real.join("rules"), &real.join("notes"));
    put(
        &r.project.join("CLAUDE.md"),
        "Fake project.\n@~/\x2eclaude/rules/x.md\n",
    );
    let o = r.project_overview();
    let claude = item_at(&o, "instructions", &r.project.join("CLAUDE.md"));
    assert_rule_chain(&o, &claude["id"]);
}

// The home as the environment names it: macOS's `/var/…` temporary folder, a differently
// cased path on Windows, the temporary folder as given elsewhere.
fn home_named_otherwise() {
    let tmp = tempfile::tempdir().unwrap();
    let named = if cfg!(windows) {
        PathBuf::from(tmp.path().to_string_lossy().to_uppercase())
    } else {
        tmp.path().to_path_buf()
    };
    let r = Rig::at(tmp, named);
    rule_chain(&r.config.join("rules"), &r.config.join("notes"));
    put(
        &r.config.join("CLAUDE.md"),
        "Fake user.\n@~/\x2eclaude/rules/x.md\n",
    );
    let o = r.overview(None);
    let claude = item_at(&o, "instructions", &r.config.join("CLAUDE.md"));
    assert_rule_chain(&o, &claude["id"]);
}

#[test]
fn outside_imports_do_not_open() {
    let r = Rig::new();
    let out = r.base.join("elsewhere").join("out.md");
    put(&out, "Fake outside.\n");
    put(
        &r.project.join("CLAUDE.md"),
        &format!("Fake project.\n@{}\n", plain(&out)),
    );
    let o = r.project_overview();
    let claude = item_at(&o, "instructions", &r.project.join("CLAUDE.md"));
    let row = import(&o, &claude["id"], "out.md");
    assert_eq!(row["readOnly"], TEXT_IMPORT_OUTSIDE, "{row}");
    assert!(is_imp(&row["id"]), "{row}");
    for id in [text(&row["id"]), "imp-999999"] {
        assert_eq!(
            r.run(|d| files::open_with(d, id)),
            Err(TEXT_IMPORT_OUTSIDE.to_string()),
            "{id}"
        );
    }
}

// The fields a row shows, without the ones that name its file.
fn shown(row: &Value) -> Vec<Value> {
    [
        "kind",
        "level",
        "parent",
        "problem",
        "readOnly",
        "description",
        "shadowedBy",
    ]
    .iter()
    .map(|k| row[*k].clone())
    .collect()
}

#[test]
fn outside_imports_are_not_read() {
    let r = Rig::new();
    let elsewhere = r.base.join("elsewhere");
    put(
        &elsewhere.join("first.md"),
        "Fake first.\n@second-file.md\n",
    );
    put(&elsewhere.join("second-file.md"), "Fake second.\n");
    put(
        &r.project.join("CLAUDE.md"),
        &format!(
            "Fake project.\n@{}\n@{}\n",
            plain(&elsewhere.join("first.md")),
            plain(&elsewhere.join("ghost.md")),
        ),
    );
    let o = r.project_overview();
    let claude = item_at(&o, "instructions", &r.project.join("CLAUDE.md"));
    let first = import(&o, &claude["id"], "first.md");
    assert_eq!(first["readOnly"], TEXT_IMPORT_OUTSIDE, "{first}");
    assert_eq!(first["problem"], Value::Null, "{first}");
    no_import(&o, "second-file.md");
    let ghost = import(&o, &claude["id"], "ghost.md");
    assert_eq!(
        shown(ghost),
        shown(first),
        "a missing outside file looks the same"
    );

    #[cfg(unix)]
    {
        put(
            &elsewhere.join("target.md"),
            "Fake target.\n@third-file.md\n",
        );
        put(&elsewhere.join("third-file.md"), "Fake third.\n");
        let docs = r.project.join("docs");
        fs::create_dir_all(&docs).unwrap();
        link_dir(&elsewhere.join("target.md"), &docs.join("link.md")).unwrap();
        put(
            &r.project.join("CLAUDE.md"),
            "Fake project.\n@docs/link.md\n",
        );
        let o = r.project_overview();
        let claude = item_at(&o, "instructions", &r.project.join("CLAUDE.md"));
        let link = import(&o, &claude["id"], "docs/link.md");
        assert_eq!(link["readOnly"], TEXT_IMPORT_OUTSIDE, "{link}");
        assert_eq!(link["problem"], Value::Null, "{link}");
        no_import(&o, "third-file.md");
    }
}

#[test]
fn unrouted_import_ids_are_never_written() {
    let r = Rig::new();
    let note = r.config.join("notes").join("x.md");
    let doc = r.project.join("docs").join("a.md");
    put(&note, "Fake note.\n");
    put(&doc, "Fake doc.\n");
    put(
        &r.project.join("CLAUDE.md"),
        "Fake project.\n@~/\x2eclaude/notes/x.md\n@docs/a.md\n",
    );
    let o = r.project_overview();
    let claude = item_at(&o, "instructions", &r.project.join("CLAUDE.md"));

    let unknown = "cfg-999999";
    let answers = |id: &str| -> Vec<Result<(), String>> {
        r.run(|d| {
            vec![
                files::delete_with(d, id).map(|_| ()),
                files::backups_with(d, id).map(|_| ()),
                files::restore_with(d, id, "fake-backup").map(|_| ()),
                files::forget_backups_with(d, id),
            ]
        })
    };
    let gone = answers(unknown);
    assert!(gone.iter().all(Result::is_err), "{gone:?}");
    for (tail, path) in [("notes/x.md", &note), ("docs/a.md", &doc)] {
        let row = import(&o, &claude["id"], tail);
        assert!(is_imp(&row["id"]), "{row}");
        let id = text(&row["id"]);
        assert!(r.state.ids.entry(id).is_none(), "{id}");
        let before = fs::read(path).unwrap();
        assert_eq!(answers(id), gone, "{tail}");
        assert_eq!(fs::read(path).unwrap(), before, "{tail}");
        assert!(r.state.backups.list(path).is_empty(), "{tail}");
    }
    assert!(!r.state.backups.dir().exists(), "a backup was written");
}

#[test]
fn import_specs_are_masked() {
    let r = Rig::new();
    let token = "sk-fake-0123456789abcdef";
    put(
        &r.project.join("CLAUDE.md"),
        &format!("Fake project.\n@~/{token}.md\n"),
    );
    let o = r.project_overview();
    let claude = item_at(&o, "instructions", &r.project.join("CLAUDE.md"));
    let rows: Vec<&Value> = items(&o)
        .into_iter()
        .filter(|i| i["parent"] == claude["id"] && i["importSpec"].is_string())
        .collect();
    assert_eq!(rows.len(), 1, "{o}");
    let shown = text(&rows[0]["importSpec"]);
    assert!(shown.contains(MASK), "{shown}");
    assert!(!shown.contains(token), "{shown}");
}

fn size<T: TryInto<u64>>(v: T) -> u64
where
    T::Error: std::fmt::Debug,
{
    v.try_into().unwrap()
}

// `head` and then filler lines, `bytes` long in all.
fn padded(head: &str, bytes: u64) -> String {
    let bytes = usize::try_from(bytes).unwrap();
    let line = format!("{}\n", "x".repeat(99));
    let mut s = String::with_capacity(bytes);
    s.push_str(head);
    while s.len() + line.len() <= bytes {
        s.push_str(&line);
    }
    while s.len() < bytes {
        s.push('y');
    }
    s
}

#[test]
fn import_reads_are_budgeted() {
    let r = Rig::new();
    let total = size(MAX_IMPORT_BYTES_TOTAL);
    let half = total / 2;
    put(
        &r.project.join("CLAUDE.md"),
        "Fake project.\n@a.md\n@b.md\n",
    );
    put(&r.project.join("a.md"), &padded("@a-next.md\n", half));
    put(
        &r.project.join("b.md"),
        &padded("@b-next.md\n", total - half),
    );
    put(&r.project.join("a-next.md"), "");
    put(&r.project.join("b-next.md"), "");
    let budget = |o: &Value| text(&o["status"]).matches(TEXT_IMPORT_BUDGET).count();

    let o = r.project_overview();
    let claude = item_at(&o, "instructions", &r.project.join("CLAUDE.md"));
    for (file, next) in [("a.md", "a-next.md"), ("b.md", "b-next.md")] {
        let row = import(&o, &claude["id"], file);
        assert_eq!(
            under(&o, &row["id"], next).len(),
            1,
            "{file} was not read: {o}"
        );
    }
    assert_eq!(budget(&o), 0, "{}", o["status"]);

    put(
        &r.project.join("b.md"),
        &padded("@b-next.md\n", total - half + 1),
    );
    let o = r.project_overview();
    let claude = item_at(&o, "instructions", &r.project.join("CLAUDE.md"));
    let b = import(&o, &claude["id"], "b.md");
    assert!(
        under(&o, &b["id"], "b-next.md").is_empty(),
        "b.md was read: {b}"
    );
    assert_eq!(budget(&o), 1, "{}", o["status"]);
}

#[cfg(unix)]
fn unreadable(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o000)).unwrap();
}

#[test]
fn skipped_imports_are_not_followed() {
    let r = Rig::new();
    let credentials = r.config.join(".credentials.json");
    put(
        &credentials,
        "{\n  \"fake\": \"x @~/\x2eclaude/leak-one.md y\"\n}\n",
    );
    put(&r.config.join("leak-one.md"), "Fake leak one.\n");
    let notes = r.project.join("notes.txt");
    put(&notes, "Fake notes.\n@leak-two.md\n");
    put(&r.project.join("leak-two.md"), "Fake leak two.\n");
    put(
        &r.project.join("CLAUDE.md"),
        "Fake project.\n@~/\x2eclaude/.credentials.json\n@notes.txt\n",
    );
    // A read of either file would fail and show as not found.
    #[cfg(unix)]
    {
        unreadable(&credentials);
        unreadable(&notes);
    }

    let o = r.project_overview();
    let claude = item_at(&o, "instructions", &r.project.join("CLAUDE.md"));
    for tail in [".claude/.credentials.json", "notes.txt"] {
        let row = import(&o, &claude["id"], tail);
        assert_eq!(row["problem"], Value::Null, "{row}");
    }
    no_import(&o, "leak-one.md");
    no_import(&o, "leak-two.md");
}

#[test]
fn keybindings_reach_the_stamp() {
    let r = Rig::new();
    let roots = peroun_config::locations::roots(&r.env, None);
    let keys = r.config.join("keybindings.json");
    put(&keys, "{}\n");
    let first = stamp(&roots);
    put(&keys, "{ \"bindings\": [] }\n");
    assert_ne!(stamp(&roots), first, "a change of size kept the stamp");

    let walked: Vec<(Level, ItemKind)> = walk_paths(&roots, true, usize::MAX)
        .into_iter()
        .filter(|(path, ..)| same(&path.to_string_lossy(), &keys))
        .map(|(_, level, kind, _)| (level, kind))
        .collect();
    assert_eq!(walked, [(Level::User, ItemKind::Keybindings)]);
}
