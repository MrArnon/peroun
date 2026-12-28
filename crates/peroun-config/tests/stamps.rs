use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use peroun_config::limits::{MAX_ITEMS_PER_KIND, MAX_WATCHED_FILES};
use peroun_config::locations::memory_dir;
use peroun_config::scan::{scan, walk_paths};
use peroun_config::stamps::{FileStamp, stamps};
use peroun_config::{ItemKind, Level, Roots};

// The host's MAX_WATCHED_FOLDERS, which this crate cannot name.
const WATCHED_FOLDERS: usize = 64;
const AGENT: &str = "---\ndescription: Fake agent\n---\nFake body.\n";

fn n<T: TryInto<usize>>(value: T) -> usize
where
    T::Error: std::fmt::Debug,
{
    value.try_into().unwrap()
}

struct Tree {
    _tmp: tempfile::TempDir,
    root: PathBuf,
}

impl Tree {
    fn new() -> Tree {
        let tmp = tempfile::tempdir().unwrap();
        let root = fs::canonicalize(tmp.path()).unwrap();
        Tree { _tmp: tmp, root }
    }

    fn config(&self) -> PathBuf {
        self.root.join("config")
    }

    fn folder(&self, name: &str) -> PathBuf {
        let dir = self.root.join("work").join(name);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn shared(&self) -> Roots {
        Roots {
            config: self.config(),
            managed: Vec::new(),
            project: None,
        }
    }

    fn with_project(&self, folder: &Path) -> Roots {
        Roots {
            project: Some(folder.to_path_buf()),
            ..self.shared()
        }
    }
}

fn put(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn paths_of(found: &[FileStamp]) -> Vec<PathBuf> {
    found.iter().map(|s| s.path.clone()).collect()
}

fn sorted(mut paths: Vec<PathBuf>) -> Vec<PathBuf> {
    paths.sort();
    paths
}

fn show(paths: &[PathBuf]) -> Vec<String> {
    paths.iter().map(|p| p.display().to_string()).collect()
}

#[test]
fn stamps_cover_what_the_scan_lists() {
    let t = Tree::new();
    let c = t.config();
    let p = t.folder("fake-project");
    let d = p.join(".claude");
    let fixed = [
        c.join("settings.json"),
        c.join("CLAUDE.md"),
        d.join("settings.json"),
        d.join("settings.local.json"),
        p.join("CLAUDE.md"),
        p.join("CLAUDE.local.md"),
        d.join("CLAUDE.md"),
    ];
    for path in &fixed {
        let json = path.extension().is_some_and(|e| e == "json");
        put(path, if json { "{}\n" } else { AGENT });
    }
    for base in [&c, &d] {
        put(&base.join("agents/fake-agent.md"), AGENT);
        put(&base.join("commands/fake-cmd.md"), AGENT);
        put(&base.join("commands/fake-ns/inner.md"), AGENT);
        put(&base.join("skills/fake-skill/SKILL.md"), AGENT);
        put(&base.join("output-styles/fake-style.md"), AGENT);
        put(&base.join("rules/fake-rule.md"), AGENT);
    }
    let memory = memory_dir(&c, &p);
    put(&memory.join("MEMORY.md"), AGENT);
    put(&memory.join("fake-note.md"), AGENT);
    put(&memory.parent().unwrap().join("fake-session.jsonl"), "{}\n");
    let plugins = c.join("plugins");
    put(
        &plugins.join("cache/fake-market/fake-plugin/commands/plugin-cmd.md"),
        AGENT,
    );
    put(
        &plugins.join("cache/fake-market/fake-plugin/agents/plugin-agent.md"),
        AGENT,
    );

    let listed = scan(&t.with_project(&p));
    let mut want: BTreeMap<PathBuf, (Level, ItemKind)> = listed
        .items
        .iter()
        .filter(|f| f.kind != ItemKind::Memory && f.level != Level::Managed)
        .map(|f| (f.path.clone(), (f.level, f.kind)))
        .collect();
    for path in &fixed {
        assert!(want.contains_key(path), "{}", path.display());
    }
    want.retain(|path, _| !path.starts_with(&plugins) && !path.starts_with(c.join("projects")));

    let found = stamps(&t.shared(), std::slice::from_ref(&p));

    let got: BTreeSet<PathBuf> = paths_of(&found).into_iter().collect();
    let expected: BTreeSet<PathBuf> = want.keys().cloned().collect();
    assert_eq!(got, expected, "{:#?}", show(&paths_of(&found)));
    assert_eq!(found.len(), got.len(), "a path stamped twice");
    for s in &found {
        assert!(!s.path.starts_with(&memory), "{}", s.path.display());
        assert!(
            !s.path.starts_with(c.join("projects")),
            "{}",
            s.path.display()
        );
        assert!(!s.path.starts_with(&plugins), "{}", s.path.display());
        assert_eq!((s.level, s.kind), want[&s.path], "{}", s.path.display());
        let meta = fs::metadata(&s.path).unwrap();
        assert_eq!(s.bytes, meta.len(), "{}", s.path.display());
        let ms = meta.modified().unwrap().duration_since(UNIX_EPOCH).unwrap();
        assert_eq!(
            u128::from(s.modified_ms),
            ms.as_millis(),
            "{}",
            s.path.display()
        );
    }
}

const FLAT_KINDS: [&str; 4] = ["agents", "commands", "output-styles", "rules"];

// `count` item files under `base`, at most `per` of each flat kind, in path order.
fn items(base: &Path, per: usize, count: usize) -> Vec<PathBuf> {
    assert!(count <= per * FLAT_KINDS.len());
    let out: Vec<PathBuf> = (0..count)
        .map(|i| {
            base.join(FLAT_KINDS[i / per])
                .join(format!("f-{:05}.md", i % per))
        })
        .collect();
    for path in &out {
        put(path, "x\n");
    }
    out
}

#[test]
fn watched_files_are_capped() {
    let cap = n(MAX_WATCHED_FILES);
    let per = (cap / 16).min(n(MAX_ITEMS_PER_KIND) - 1);
    let per_level = per * FLAT_KINDS.len();
    let t = Tree::new();
    let user = items(&t.config(), per, per_level);
    let mut left = cap - user.len();
    let mut folders = Vec::new();
    let mut groups = Vec::new();
    while left > 0 {
        let folder = t.folder(&format!("fake-{:02}", folders.len()));
        let take = left.min(per_level);
        groups.push(items(&folder.join(".claude"), per, take));
        folders.push(folder);
        left -= take;
    }
    assert!(
        folders.len() >= 2,
        "the files must spread over several folders"
    );
    let mut want = user.clone();
    for g in &groups {
        want.extend(g.iter().cloned());
    }

    let found = stamps(&t.shared(), &folders);
    assert_eq!(found.len(), cap);
    assert_eq!(paths_of(&found), want);

    let last = folders.last().unwrap();
    let last_group = groups.last().unwrap();
    let kind = FLAT_KINDS[(last_group.len() - 1) / per];
    put(&last.join(".claude").join(kind).join("g-extra.md"), "x\n");
    let walked: Vec<PathBuf> = walk_paths(&t.with_project(last), false, usize::MAX)
        .into_iter()
        .map(|(path, ..)| path)
        .collect();
    let dropped = walked.last().unwrap().clone();

    let found = stamps(&t.shared(), &folders);
    assert_eq!(found.len(), cap);
    let got = paths_of(&found);
    let set: BTreeSet<&PathBuf> = got.iter().collect();
    assert!(!set.contains(&dropped), "{}", dropped.display());
    let mut all = want.clone();
    all.push(last.join(".claude").join(kind).join("g-extra.md"));
    let missing: Vec<&PathBuf> = all.iter().filter(|p| !set.contains(p)).collect();
    assert_eq!(missing, [&dropped]);
    assert!(dropped.starts_with(last), "{}", dropped.display());
    assert_eq!(
        got[..cap - last_group.len()],
        want[..cap - last_group.len()]
    );
}

// `total` user files: the settings file, then items of each kind up to Plan 8's per-kind cap.
fn user_files(config: &Path, total: usize) -> Vec<PathBuf> {
    let per = n(MAX_ITEMS_PER_KIND);
    let mut out = vec![config.join("settings.json")];
    for i in 0..total - 1 {
        let (slot, k) = (i / per, i % per);
        let path = match FLAT_KINDS.get(slot) {
            Some(kind) => config.join(kind).join(format!("f-{k:05}.md")),
            None => {
                assert_eq!(
                    slot,
                    FLAT_KINDS.len(),
                    "more files than the per-kind caps allow"
                );
                config
                    .join("skills")
                    .join(format!("s-{k:05}"))
                    .join("SKILL.md")
            }
        };
        out.push(path);
    }
    put(&out[0], "{}\n");
    for path in &out[1..] {
        put(path, AGENT);
    }
    out
}

fn folder_files(folder: &Path) {
    put(&folder.join("CLAUDE.md"), AGENT);
    put(&folder.join(".claude/settings.json"), "{}\n");
    put(&folder.join(".claude/commands/fake-a.md"), AGENT);
    put(&folder.join(".claude/commands/fake-b.md"), AGENT);
}

#[test]
fn the_walk_stops_at_the_cap() {
    let cap = n(MAX_WATCHED_FILES);
    let t = Tree::new();
    let user = user_files(&t.config(), cap);
    let folders = [t.folder("fake-one"), t.folder("fake-two")];
    for folder in &folders {
        folder_files(folder);
    }
    let walked = |roots: &Roots, shared: bool, limit: usize| -> Vec<PathBuf> {
        walk_paths(roots, shared, limit)
            .into_iter()
            .map(|(path, ..)| path)
            .collect()
    };

    let user_walk = walked(&t.shared(), true, cap);
    assert_eq!(sorted(user_walk.clone()), sorted(user.clone()));
    let found = stamps(&t.shared(), &folders);
    assert_eq!(paths_of(&found), sorted(user_walk));
    assert!(found.iter().all(|s| s.level == Level::User));

    fs::remove_file(user.last().unwrap()).unwrap();
    let user_walk = walked(&t.shared(), true, cap);
    assert_eq!(user_walk.len(), cap - 1);
    let first = walked(&t.with_project(&folders[0]), false, 1);
    assert_eq!(first.len(), 1);
    let mut want = sorted(user_walk);
    want.extend(first);
    let found = stamps(&t.shared(), &folders);
    let tail: Vec<PathBuf> = paths_of(&found).into_iter().rev().take(3).collect();
    assert_eq!(paths_of(&found), want, "{:#?}", show(&tail));
}

#[test]
fn the_user_level_is_walked_once() {
    let t = Tree::new();
    let c = t.config();
    let user = vec![
        c.join("CLAUDE.md"),
        c.join("agents/fake-agent.md"),
        c.join("commands/fake-cmd.md"),
        c.join("settings.json"),
    ];
    put(&user[3], "{}\n");
    for path in &user[..3] {
        put(path, AGENT);
    }
    // Given newest name first, so the order given is not the paths' order.
    let folders: Vec<PathBuf> = (0..WATCHED_FOLDERS)
        .rev()
        .map(|i| t.folder(&format!("fake-{i:02}")))
        .collect();
    for folder in &folders {
        folder_files(folder);
    }

    let found = stamps(&t.shared(), &folders);
    let got = paths_of(&found);

    for path in &user {
        let times = got.iter().filter(|p| *p == path).count();
        assert_eq!(times, 1, "{}", path.display());
    }
    let users = found.iter().filter(|s| s.level == Level::User).count();
    assert_eq!(users, user.len());
    assert!(found[..users].iter().all(|s| s.level == Level::User));
    assert_eq!(got[..users], sorted(user.clone())[..]);
    let mut want = sorted(user);
    for folder in &folders {
        want.extend(sorted(vec![
            folder.join(".claude/commands/fake-a.md"),
            folder.join(".claude/commands/fake-b.md"),
            folder.join(".claude/settings.json"),
            folder.join("CLAUDE.md"),
        ]));
    }
    assert_eq!(got, want);
}
