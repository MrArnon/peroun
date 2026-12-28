use std::fs;
use std::path::{Path, PathBuf};

use peroun_config::locations::memory_dir;
use peroun_config::scan::{scan, walk_paths};
use peroun_config::{ItemKind, Level, Roots};

const AGENT: &str = "---\ndescription: Fake agent\n---\nFake body.\n";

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

    fn project(&self) -> PathBuf {
        self.root.join("work").join("fake-project")
    }

    fn managed(&self) -> PathBuf {
        self.root.join("managed")
    }

    fn roots(&self) -> Roots {
        fs::create_dir_all(self.project()).unwrap();
        Roots {
            config: self.config(),
            managed: vec![self.root.join("managed-missing"), self.managed()],
            project: Some(self.project()),
        }
    }

    fn without_managed(&self) -> Roots {
        Roots {
            managed: Vec::new(),
            ..self.roots()
        }
    }

    // Every Plan 8 kind at each level; `extra` more agents at the user and project levels.
    fn fill(&self, extra: usize) {
        let (c, p) = (self.config(), self.project());
        let d = p.join(".claude");
        let mut files = vec![
            self.managed().join("managed-settings.json"),
            self.managed().join("CLAUDE.md"),
            c.join("settings.json"),
            c.join("CLAUDE.md"),
            c.join("agents/u-agent.md"),
            c.join("commands/u-cmd.md"),
            c.join("commands/deep/u-nested.md"),
            c.join("skills/u-skill/SKILL.md"),
            c.join("output-styles/u-style.md"),
            c.join("rules/u-rule.md"),
            d.join("settings.json"),
            p.join("CLAUDE.md"),
            d.join("CLAUDE.md"),
            d.join("agents/p-agent.md"),
            d.join("commands/p-cmd.md"),
            d.join("skills/p-skill/SKILL.md"),
            d.join("output-styles/p-style.md"),
            d.join("rules/p-rule.md"),
            memory_dir(&c, &p).join("MEMORY.md"),
            d.join("settings.local.json"),
            p.join("CLAUDE.local.md"),
        ];
        for i in 0..extra {
            files.push(c.join(format!("agents/u-more-{i}.md")));
            files.push(d.join(format!("agents/p-more-{i}.md")));
        }
        for path in files {
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            let json = path.extension().is_some_and(|e| e == "json");
            fs::write(&path, if json { "{}\n" } else { AGENT }).unwrap();
        }
    }
}

type Entry = (String, String, String);

fn key(path: &Path, level: &Level, kind: &ItemKind) -> Entry {
    (
        path.display().to_string(),
        format!("{level:?}"),
        format!("{kind:?}"),
    )
}

fn walked(roots: &Roots, shared: bool, limit: usize) -> Vec<Entry> {
    walk_paths(roots, shared, limit)
        .iter()
        .map(|(path, level, kind, _)| key(path, level, kind))
        .collect()
}

fn sorted(mut v: Vec<Entry>) -> Vec<Entry> {
    v.sort();
    v
}

fn scanned(roots: &Roots, keep: &dyn Fn(&Level) -> bool) -> Vec<Entry> {
    let items = scan(roots).items;
    assert!(!items.is_empty(), "the scan found the tree");
    sorted(
        items
            .iter()
            .filter(|f| keep(&f.level))
            .map(|f| key(&f.path, &f.level, &f.kind))
            .collect(),
    )
}

#[cfg(unix)]
fn lock(path: &Path, mode: u32) {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
}

#[test]
fn walk_paths_is_the_stamps_walk() {
    let t = Tree::new();
    t.fill(0);
    let roots = t.roots();
    let every = scanned(&roots, &|_| true);
    let levels: Vec<&str> = every.iter().map(|e| e.1.as_str()).collect();
    for level in ["Managed", "User", "Project", "Local"] {
        assert!(levels.contains(&level), "the tree has {level}: {every:#?}");
    }
    let shared_out = scanned(&roots, &|l| *l != Level::Managed && *l != Level::User);

    #[cfg(unix)]
    let unreadable = t.config().join("agents/u-agent.md");
    #[cfg(unix)]
    lock(&unreadable, 0o000);

    let all = walk_paths(&roots, true, usize::MAX);
    for (path, _, _, meta) in &all {
        let on_disk = fs::symlink_metadata(path).unwrap();
        assert!(meta.is_file(), "{}", path.display());
        assert_eq!(meta.len(), on_disk.len(), "{}", path.display());
    }
    assert_eq!(sorted(walked(&roots, true, usize::MAX)), every);
    #[cfg(unix)]
    assert!(
        all.iter().any(|(p, _, _, _)| *p == unreadable),
        "a file without read permission is still listed"
    );

    let project_only = walked(&roots, false, usize::MAX);
    assert!(
        project_only
            .iter()
            .all(|e| e.1 != "Managed" && e.1 != "User"),
        "{project_only:#?}"
    );
    assert_eq!(sorted(project_only), shared_out);

    let no_project = Roots {
        project: None,
        ..t.roots()
    };
    assert!(walked(&no_project, false, usize::MAX).is_empty());

    #[cfg(unix)]
    lock(&unreadable, 0o644);
}

#[test]
fn walk_paths_stops_at_the_limit() {
    let t = Tree::new();
    t.fill(6);
    for roots in [t.roots(), t.without_managed()] {
        let full = walked(&roots, true, usize::MAX);
        assert!(full.len() > 20, "{full:#?}");
        assert!(walked(&roots, true, 0).is_empty());
        for n in [1, 2, 7, full.len() - 1, full.len(), full.len() + 3] {
            let cut = walked(&roots, true, n);
            assert_eq!(cut, full[..n.min(full.len())].to_vec(), "limit {n}");
        }

        let first = full[0].1.clone();
        let run = full.iter().take_while(|e| e.1 == first).count();
        assert!(run >= 2, "the first level holds several files: {full:#?}");
        let cut = walked(&roots, true, run - 1);
        assert_eq!(cut.len(), run - 1);
        assert!(
            cut.iter().all(|e| e.1 == first),
            "no file of a later level: {cut:#?}"
        );

        let project = walked(&roots, false, usize::MAX);
        assert!(project.len() > 2);
        assert_eq!(walked(&roots, false, 2), project[..2].to_vec());
        assert!(walked(&roots, false, 0).is_empty());
    }

    let first_level = walked(&t.without_managed(), true, usize::MAX);
    let users = first_level
        .iter()
        .take_while(|e| e.1 == first_level[0].1)
        .count();
    assert!(
        users > 6,
        "the first level holds the extra agents: {first_level:#?}"
    );
}
