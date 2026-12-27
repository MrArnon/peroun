use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use peroun_config::{ItemKind, Level};
use peroun_lib::config::types::{ConfigEntry, ConfigState, MAX_CONFIG_IDS};

fn state(tmp: &Path) -> ConfigState {
    ConfigState::new(tmp.join("backups"), tmp.join("agent-config.json"))
}

fn entry(path: &Path, level: Level, kind: ItemKind, folder: Option<&Path>) -> ConfigEntry {
    ConfigEntry {
        path: path.to_path_buf(),
        level,
        kind,
        folder: folder.map(Path::to_path_buf),
    }
}

fn base() -> (tempfile::TempDir, PathBuf) {
    let tmp = tempfile::tempdir().unwrap();
    let real = fs::canonicalize(tmp.path()).unwrap();
    (tmp, real)
}

fn touch(path: &Path) -> PathBuf {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, b"{}\n").unwrap();
    path.to_path_buf()
}

fn is_cfg_id(id: &str) -> bool {
    id.strip_prefix("cfg-")
        .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

#[test]
fn config_ids_map_to_entries() {
    let (_tmp, base) = base();
    let s = state(&base);
    let work = base.join("work");
    let user = touch(&base.join("home/.claude/settings.json"));
    let agent = touch(&work.join(".claude/agents/fake-agent.md"));

    let a = s
        .ids
        .issue(entry(&user, Level::User, ItemKind::Settings, None));
    let b = s
        .ids
        .issue(entry(&agent, Level::Project, ItemKind::Agent, Some(&work)));
    assert!(is_cfg_id(&a) && is_cfg_id(&b), "{a} {b}");
    assert_ne!(a, b);
    let again = s
        .ids
        .issue(entry(&user, Level::User, ItemKind::Settings, None));
    assert_eq!(again, a, "the same path keeps its id");

    let got = s.ids.entry(&b).expect("an issued id names its entry");
    assert_eq!(got.path, agent);
    assert_eq!(got.level, Level::Project);
    assert_eq!(got.kind, ItemKind::Agent);
    assert_eq!(got.folder.as_deref(), Some(work.as_path()));
    let got = s.ids.entry(&a).unwrap();
    assert_eq!(
        (got.level, got.kind, got.folder),
        (Level::User, ItemKind::Settings, None)
    );

    assert!(s.ids.entry("cfg-999999").is_none());
    assert!(s.ids.entry("not-an-id").is_none());
    s.ids.pin(&a);
    assert!(s.ids.entry(&a).is_some(), "pinning keeps the entry");
}

#[test]
fn config_ids_are_capped() {
    let (_tmp, base) = base();
    let s = state(&base);
    let cap = MAX_CONFIG_IDS as usize;
    let paths: Vec<PathBuf> = (0..=cap + 1)
        .map(|i| touch(&base.join(format!("work/.claude/agents/fake-{i}.md"))))
        .collect();
    let issue = |i: usize| {
        s.ids
            .issue(entry(&paths[i], Level::Project, ItemKind::Agent, None))
    };

    let mut seen = HashSet::new();
    let mut ids = Vec::new();
    for i in 0..cap {
        let id = issue(i);
        assert!(seen.insert(id.clone()), "{id} repeats");
        ids.push(id);
        if i == 0 {
            s.ids.pin(&ids[0]);
        }
    }
    for id in [&ids[0], &ids[1], &ids[cap - 1]] {
        assert!(s.ids.entry(id).is_some(), "{id} is held at the cap");
    }

    let over = issue(cap);
    assert!(seen.insert(over.clone()), "{over} repeats");
    assert!(s.ids.entry(&ids[0]).is_some(), "the pinned id stays");
    assert!(
        s.ids.entry(&ids[1]).is_none(),
        "the oldest unpinned id goes"
    );
    assert!(s.ids.entry(&ids[2]).is_some());
    assert!(s.ids.entry(&over).is_some());

    let back = issue(1);
    assert!(
        seen.insert(back.clone()),
        "a dropped path gets a new id, not {back}"
    );
    assert_eq!(s.ids.entry(&back).map(|e| e.path), Some(paths[1].clone()));
    assert!(s.ids.entry(&ids[0]).is_some(), "the pinned id still stays");
    assert!(
        s.ids.entry(&ids[2]).is_none(),
        "the next oldest unpinned id goes"
    );
    assert_eq!(issue(0), ids[0], "a pinned path keeps its id");
}
