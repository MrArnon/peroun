mod config_common;

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use config_common::*;
use peroun_config::limits::MAX_OTHER_FILE_BYTES;
use peroun_config::others::{
    AGENT_FILES, Notation, OtherFound, OtherLevel, masked_lines, other_files,
};
use peroun_lib::config::files;
use peroun_lib::config::others::{OtherIds, other_agents_with, other_text_with};
use peroun_lib::config::overview::OverviewDeps;
use peroun_lib::config::types::{
    ConfigProvenance, TEXT_NOT_KNOWN, TEXT_NOT_TEXT, TEXT_OTHER_UNDOCUMENTED, TEXT_OTHER_UNKNOWN,
};
use peroun_lib::editor::WriteEnds;
use peroun_lib::editor::save::editor_save_routed;
use serde_json::{Value, json};

const NOT_LISTED: &str = "Not a file Peroun listed";

fn fixture(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/config/others")
        .join(rel)
}

fn copy_into(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap().flatten() {
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_into(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), &target).unwrap();
        }
    }
}

struct Rig {
    w: World,
    system: PathBuf,
    scratch: PathBuf,
}

// A home and a known project with two agents' made-up files, and the tests' own system root.
fn rig() -> Rig {
    let w = World::new();
    for agent in ["gemini", "codex-acp"] {
        copy_into(&fixture(&format!("{agent}/home")), &w.home);
        copy_into(&fixture(&format!("{agent}/project")), &w.project);
    }
    let system = w.base.join("system");
    copy_into(&fixture("gemini/system"), &system);
    let scratch = w.base.join("scratch");
    fs::create_dir_all(&scratch).unwrap();
    Rig { w, system, scratch }
}

fn no_provenance(_: &Path) -> Result<ConfigProvenance, String> {
    Err("fake: no provenance".to_string())
}

fn list_with(
    r: &Rig,
    ids: &OtherIds,
    installed: &dyn Fn(&str) -> bool,
    folder: Option<&str>,
) -> Result<Value, String> {
    let deps = OverviewDeps {
        env: &r.w.env,
        known: &r.w.known,
        ids: &r.w.state.ids,
        off: &r.w.state.off,
        live: &[],
        profiles: &[],
        scratch: &r.scratch,
        provenance: &no_provenance,
        rulings: None,
    };
    other_agents_with(&deps, ids, &r.system, installed, folder)
        .map(|a| serde_json::to_value(a).unwrap())
}

fn list(r: &Rig, ids: &OtherIds, folder: Option<&str>) -> Value {
    list_with(r, ids, &|_| false, folder).unwrap_or_else(|e| panic!("listing refused: {e}"))
}

fn agents(v: &Value) -> &Vec<Value> {
    v["agents"].as_array().unwrap()
}

fn agent<'a>(v: &'a Value, id: &str) -> &'a Value {
    agents(v)
        .iter()
        .find(|a| a["id"] == id)
        .unwrap_or_else(|| panic!("{id} not in {v}"))
}

fn files_of<'a>(v: &'a Value, id: &str) -> &'a Vec<Value> {
    agent(v, id)["files"].as_array().unwrap()
}

// Case-insensitive file systems may answer a canonical path in the case found on disk.
fn same_path(shown: &str, path: &Path) -> bool {
    let path = path.to_string_lossy();
    match cfg!(any(target_os = "macos", windows)) {
        true => shown.eq_ignore_ascii_case(&path),
        false => shown == path,
    }
}

fn id_at(v: &Value, agent_id: &str, path: &Path) -> String {
    files_of(v, agent_id)
        .iter()
        .find(|f| same_path(f["path"].as_str().unwrap(), path))
        .and_then(|f| f["id"].as_str())
        .unwrap_or_else(|| panic!("{} not listed for {agent_id}: {v}", path.display()))
        .to_string()
}

fn level_name(l: &OtherLevel) -> &'static str {
    match l {
        OtherLevel::System => "system",
        OtherLevel::User => "user",
        OtherLevel::Project => "project",
    }
}

// Every agent's files in the answer are the core's listing for the same folder, each with an id.
fn assert_core_files(v: &Value, core: &[OtherFound]) {
    for row in peroun_agents::rows::rows() {
        let files = files_of(v, row.id);
        let mine: Vec<&OtherFound> = core.iter().filter(|f| f.agent == row.id).collect();
        assert_eq!(files.len(), mine.len(), "{}: {v}", row.id);
        for c in mine {
            let hit = files
                .iter()
                .find(|f| {
                    f["label"] == c.label.as_str()
                        && same_path(f["path"].as_str().unwrap(), &c.path)
                })
                .unwrap_or_else(|| panic!("{} not in {v}", c.path.display()));
            assert_eq!(hit["level"], level_name(&c.level), "{hit}");
            assert_eq!(hit["exists"], c.exists, "{hit}");
            assert_eq!(hit["bytes"], json!(c.bytes), "{hit}");
            assert!(hit["id"].as_str().unwrap().starts_with("oth-"), "{hit}");
        }
    }
    let mut ids: Vec<&str> = agents(v)
        .iter()
        .flat_map(|a| a["files"].as_array().unwrap())
        .map(|f| f["id"].as_str().unwrap())
        .collect();
    let all = ids.len();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), all, "each file has its own id");
}

#[test]
fn other_agents_list_for_a_folder() {
    let r = rig();
    let ids = OtherIds::default();
    let installed = |id: &str| id == "gemini" || id == "kimi";
    let folder = s(&r.w.project);
    let v = list_with(&r, &ids, &installed, Some(&folder)).unwrap();

    let want: Vec<&str> = peroun_agents::rows::rows()
        .iter()
        .map(|row| row.id)
        .collect();
    let got: Vec<&str> = agents(&v)
        .iter()
        .map(|a| a["id"].as_str().unwrap())
        .collect();
    assert_eq!(got, want);
    for a in agents(&v) {
        assert_eq!(a["installed"], installed(a["id"].as_str().unwrap()), "{a}");
    }

    let core = other_files(&r.w.env, &r.system, Some(&r.w.project));
    assert_core_files(&v, &core);
    for (agent_id, path) in [
        ("gemini", r.w.project.join("GEMINI.md")),
        ("gemini", r.w.project.join(".gemini").join("settings.json")),
        ("codex-acp", r.w.project.join(".codex").join("config.toml")),
        ("codex-acp", r.w.project.join("AGENTS.md")),
    ] {
        let id = id_at(&v, agent_id, &path);
        let file = files_of(&v, agent_id)
            .iter()
            .find(|f| f["id"] == id.as_str())
            .unwrap();
        assert_eq!(file["level"], "project", "{file}");
        assert_eq!(file["exists"], true, "{file}");
    }

    let outside = r.w.base.join("not-known");
    fs::create_dir_all(&outside).unwrap();
    for folder in [s(&outside), "fake-relative".to_string()] {
        assert_eq!(
            list_with(&r, &ids, &installed, Some(&folder))
                .err()
                .as_deref(),
            Some(TEXT_NOT_KNOWN),
            "{folder}"
        );
    }
}

#[test]
fn everywhere_lists_user_and_system() {
    let r = rig();
    let ids = OtherIds::default();
    let v = list(&r, &ids, None);
    let levels: Vec<&str> = agents(&v)
        .iter()
        .flat_map(|a| a["files"].as_array().unwrap())
        .map(|f| f["level"].as_str().unwrap())
        .collect();
    assert!(!levels.contains(&"project"), "{v}");
    assert!(
        levels.contains(&"user") && levels.contains(&"system"),
        "{v}"
    );
    assert_core_files(&v, &other_files(&r.w.env, &r.system, None));
    let user = r.w.home.join(".gemini").join("settings.json");
    id_at(&v, "gemini", &user);
    let present_system = files_of(&v, "gemini")
        .iter()
        .any(|f| f["level"] == "system" && f["exists"] == true);
    assert!(present_system, "{v}");
}

fn text_of(r: &Rig, path: &Path) -> Result<(String, usize, bool), String> {
    let ids = OtherIds::default();
    let v = list(r, &ids, None);
    let id = id_at(&v, "gemini", path);
    other_text_with(&ids, &id).map(|t| (t.text, count(t.masked), t.cut))
}

#[test]
fn other_text_is_masked_and_capped() {
    let r = rig();
    let settings = r.w.home.join(".gemini").join("settings.json");
    let raw = read(&settings);
    assert!(raw.contains("FAKE_TOKEN_0000000000000000"));
    let (text, masked, cut) = text_of(&r, &settings).unwrap();
    let (want, want_masked) = masked_lines(&raw, Notation::Json);
    assert_eq!(text, want);
    assert_eq!(masked, want_masked);
    assert!(masked >= 1 && !cut);
    assert!(!text.contains("FAKE_TOKEN_0000000000000000"), "{text}");

    let cap = count(MAX_OTHER_FILE_BYTES);
    let notes = r.w.home.join(".gemini").join("GEMINI.md");
    let mut long = "sample line\n".repeat(cap / 12 + 2);
    long.truncate(cap + 1);
    fs::write(&notes, &long).unwrap();
    let (text, _, cut) = text_of(&r, &notes).unwrap();
    assert!(cut);
    assert_eq!(text, masked_lines(&long[..cap], Notation::Markdown).0);
    long.truncate(cap);
    fs::write(&notes, &long).unwrap();
    let (text, _, cut) = text_of(&r, &notes).unwrap();
    assert!(!cut);
    assert_eq!(text, masked_lines(&long, Notation::Markdown).0);

    fs::write(&notes, "\u{FEFF}# Sample notes\n").unwrap();
    assert_eq!(
        text_of(&r, &notes).unwrap(),
        ("# Sample notes\n".to_string(), 0, false)
    );

    let ids = OtherIds::default();
    let v = list(&r, &ids, None);
    let id = id_at(&v, "gemini", &settings);
    let other = OtherIds::default();
    for unknown in [id.as_str(), "oth-999999", "cfg-1", "plg-1", ""] {
        assert_eq!(
            other_text_with(&other, unknown).err().as_deref(),
            Some(NOT_LISTED),
            "{unknown}"
        );
    }
    assert!(other_text_with(&ids, &id).is_ok());
}

#[test]
fn non_text_files_say_so() {
    let r = rig();
    let notes = r.w.home.join(".gemini").join("GEMINI.md");
    fs::write(&notes, b"# Sample \xC3\x28 notes\n").unwrap();
    assert_eq!(text_of(&r, &notes).err().as_deref(), Some(TEXT_NOT_TEXT));
}

fn snapshot(dir: &Path, out: &mut BTreeMap<PathBuf, Vec<u8>>) {
    for entry in fs::read_dir(dir).unwrap().flatten() {
        if entry.file_type().unwrap().is_dir() {
            snapshot(&entry.path(), out);
        } else {
            out.insert(entry.path(), fs::read(entry.path()).unwrap());
        }
    }
}

fn files_under(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut out = BTreeMap::new();
    snapshot(dir, &mut out);
    out
}

#[test]
fn other_ids_are_never_written() {
    let r = rig();
    let w = &r.w;
    let v = list(&r, &w.state.other_ids, Some(&s(&w.project)));
    let agents_md = w.project.join("AGENTS.md");
    let settings = w.home.join(".gemini").join("settings.json");
    let before = files_under(&w.base);
    for path in [&agents_md, &settings] {
        let agent_id = if path == &agents_md {
            "codex-acp"
        } else {
            "gemini"
        };
        let id = id_at(&v, agent_id, path);
        assert!(w.state.ids.entry(&id).is_none(), "{id} is a config id");
        let opened = w.run(|deps| files::open_with(deps, &id));
        assert!(opened.is_err(), "open {id}: {opened:?}");
        let deleted = w
            .run(|deps| files::delete_with(deps, &id))
            .map(|p| serde_json::to_value(p).unwrap());
        assert_refused(&deleted);
        let backups = w
            .run(|deps| files::backups_with(deps, &id))
            .map(|b| serde_json::to_value(b).unwrap());
        assert!(backups.is_err(), "backups {id}: {backups:?}");
        let restored = w.run(|deps| files::restore_with(deps, &id, "fake-backup-1"));
        assert_refused(&restored.map(|p| serde_json::to_value(p).unwrap()));
        let base = hash_of(path).unwrap();
        let saved = w
            .run(|deps| editor_save_routed(deps, &id, "# changed\n", &base, WriteEnds::Lf))
            .map(|o| serde_json::to_value(o).unwrap());
        assert_refused(&saved);
    }
    assert_eq!(files_under(&w.base), before, "no file changes");
    assert!(w.consent.asked_nothing());
}

#[test]
fn undocumented_agents_say_so() {
    let r = rig();
    let v = list(&r, &OtherIds::default(), Some(&s(&r.w.project)));
    assert_ne!(TEXT_OTHER_UNDOCUMENTED, TEXT_OTHER_UNKNOWN);
    for a in agents(&v) {
        let id = a["id"].as_str().unwrap();
        let files = a["files"].as_array().unwrap();
        assert_ne!(
            a["note"], TEXT_OTHER_UNDOCUMENTED,
            "no agent is moved out: {a}"
        );
        if AGENT_FILES.iter().any(|spec| spec.agent == id) {
            assert_eq!(a["note"], Value::Null, "{a}");
            assert!(!files.is_empty(), "{a}");
        } else {
            assert_eq!(a["note"], TEXT_OTHER_UNKNOWN, "{a}");
            assert!(files.is_empty(), "{a}");
        }
    }
}

#[test]
fn installed_follows_plan_6() {
    let r = rig();
    let ids = OtherIds::default();
    let rows = peroun_agents::rows::rows();
    let odd: Vec<&str> = rows.iter().skip(1).step_by(2).map(|row| row.id).collect();
    let cases: [(&str, Box<dyn Fn(&str) -> bool>); 3] = [
        ("none", Box::new(|_: &str| false)),
        ("all", Box::new(|_: &str| true)),
        (
            "odd",
            Box::new(move |id: &str| odd.iter().any(|o| *o == id)),
        ),
    ];
    for (name, answer) in &cases {
        let asked = RefCell::new(Vec::new());
        let installed = |id: &str| {
            asked.borrow_mut().push(id.to_string());
            answer(id)
        };
        let v = list_with(&r, &ids, &installed, None).unwrap();
        for row in rows {
            assert_eq!(
                agent(&v, row.id)["installed"],
                answer(row.id),
                "{name}: {}",
                row.id
            );
            assert!(
                asked.borrow().iter().any(|id| id == row.id),
                "{name}: {}",
                row.id
            );
        }
    }
}
