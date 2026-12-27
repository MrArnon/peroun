use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, SystemTime};

use peroun_config::limits::{
    MAX_DESCRIPTION_CHARS, MAX_ITEMS_PER_KIND, MAX_LIST_DEPTH, MAX_MEMORY_FILES, MAX_SCAN_ENTRIES,
};
use peroun_config::locations::memory_dir;
use peroun_config::scan::{scan, shadowed, stamp};
use peroun_config::{Found, ItemKind, Level, Roots, Scan};

struct Tree {
    root: PathBuf,
}

impl Tree {
    fn new() -> Tree {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let n = NEXT.fetch_add(1, Ordering::SeqCst);
        let base = std::env::temp_dir().join(format!("peroun-scan-{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&base).unwrap();
        Tree {
            root: fs::canonicalize(&base).unwrap(),
        }
    }

    fn config(&self) -> PathBuf {
        self.root.join("config")
    }

    fn project(&self) -> PathBuf {
        self.root.join("work").join("fake-project")
    }

    fn dot(&self) -> PathBuf {
        self.project().join(".claude")
    }

    fn memory(&self) -> PathBuf {
        memory_dir(&self.config(), &self.project())
    }

    fn roots(&self) -> Roots {
        fs::create_dir_all(self.project()).unwrap();
        Roots {
            config: self.config(),
            managed: vec![
                self.root.join("managed-missing"),
                self.root.join("managed"),
                self.root.join("managed-later"),
            ],
            project: Some(self.project()),
        }
    }

    fn user_only(&self) -> Roots {
        Roots {
            config: self.config(),
            managed: Vec::new(),
            project: None,
        }
    }
}

impl Drop for Tree {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn put(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn n<T: TryInto<usize>>(value: T) -> usize
where
    T::Error: std::fmt::Debug,
{
    value.try_into().unwrap()
}

fn found<'a>(s: &'a Scan, level: Level, kind: ItemKind, name: &str) -> Vec<&'a Found> {
    s.items
        .iter()
        .filter(|f| f.level == level && f.kind == kind && f.name == name)
        .collect()
}

fn names(s: &Scan, level: Level, kind: ItemKind) -> Vec<String> {
    let mut out: Vec<String> = s
        .items
        .iter()
        .filter(|f| f.level == level && f.kind == kind)
        .map(|f| f.name.clone())
        .collect();
    out.sort();
    out
}

fn one<'a>(s: &'a Scan, level: Level, kind: ItemKind, name: &str) -> &'a Found {
    let hits = found(s, level, kind, name);
    assert_eq!(hits.len(), 1, "{level:?} {kind:?} {name}: {:?}", paths(s));
    hits[0]
}

fn paths(s: &Scan) -> Vec<String> {
    s.items
        .iter()
        .map(|f| format!("{:?} {:?} {} {}", f.level, f.kind, f.name, f.path.display()))
        .collect()
}

const AGENT: &str = "---\ndescription: Fake agent\n---\nFake body.\n";

#[test]
fn items_of_every_kind_and_level() {
    let t = Tree::new();
    let (c, p, d) = (t.config(), t.project(), t.dot());
    let managed = t.root.join("managed");
    let expected: Vec<(Level, ItemKind, &str, PathBuf)> = vec![
        (
            Level::Managed,
            ItemKind::Settings,
            "managed-settings.json",
            managed.join("managed-settings.json"),
        ),
        (
            Level::Managed,
            ItemKind::Instructions,
            "CLAUDE.md",
            managed.join("CLAUDE.md"),
        ),
        (
            Level::User,
            ItemKind::Settings,
            "settings.json",
            c.join("settings.json"),
        ),
        (
            Level::User,
            ItemKind::Instructions,
            "CLAUDE.md",
            c.join("CLAUDE.md"),
        ),
        (
            Level::User,
            ItemKind::Agent,
            "u-agent",
            c.join("agents/u-agent.md"),
        ),
        (
            Level::User,
            ItemKind::Command,
            "u-cmd",
            c.join("commands/u-cmd.md"),
        ),
        (
            Level::User,
            ItemKind::Skill,
            "u-skill",
            c.join("skills/u-skill/SKILL.md"),
        ),
        (
            Level::User,
            ItemKind::OutputStyle,
            "u-style",
            c.join("output-styles/u-style.md"),
        ),
        (
            Level::User,
            ItemKind::Instructions,
            "u-rule",
            c.join("rules/u-rule.md"),
        ),
        (
            Level::Project,
            ItemKind::Settings,
            "settings.json",
            d.join("settings.json"),
        ),
        (
            Level::Project,
            ItemKind::Instructions,
            "CLAUDE.md",
            p.join("CLAUDE.md"),
        ),
        (
            Level::Project,
            ItemKind::Instructions,
            "CLAUDE.md",
            d.join("CLAUDE.md"),
        ),
        (
            Level::Project,
            ItemKind::Agent,
            "p-agent",
            d.join("agents/p-agent.md"),
        ),
        (
            Level::Project,
            ItemKind::Command,
            "p-cmd",
            d.join("commands/p-cmd.md"),
        ),
        (
            Level::Project,
            ItemKind::Skill,
            "p-skill",
            d.join("skills/p-skill/SKILL.md"),
        ),
        (
            Level::Project,
            ItemKind::OutputStyle,
            "p-style",
            d.join("output-styles/p-style.md"),
        ),
        (
            Level::Project,
            ItemKind::Instructions,
            "p-rule",
            d.join("rules/p-rule.md"),
        ),
        (
            Level::Project,
            ItemKind::Memory,
            "MEMORY",
            t.memory().join("MEMORY.md"),
        ),
        (
            Level::Local,
            ItemKind::Settings,
            "settings.local.json",
            d.join("settings.local.json"),
        ),
        (
            Level::Local,
            ItemKind::Instructions,
            "CLAUDE.local.md",
            p.join("CLAUDE.local.md"),
        ),
    ];
    for (_, kind, _, path) in &expected {
        let text = if *kind == ItemKind::Settings {
            "{}\n"
        } else {
            AGENT
        };
        put(path, text);
    }
    let decoys = [
        t.root.join("managed-later/managed-settings.json"),
        t.root.join("managed-later/CLAUDE.md"),
        c.join("CLAUDE.md.bak"),
        c.join("settings.local.json"),
        c.join("agents/notes.txt"),
        c.join("agents/sub/deep.md"),
        c.join("skills/no-skill/README.md"),
        c.join("output-styles/style.txt"),
        p.join("CLAUDE.md.bak"),
        p.join("notes.md"),
        d.join("agents/notes.txt"),
        d.join("CLAUDE.local.md.bak"),
    ];
    for path in &decoys {
        put(path, AGENT);
    }
    fs::create_dir_all(c.join("agents/folder.md")).unwrap();

    let s = scan(&t.roots());

    for (level, kind, name, path) in &expected {
        let hits: Vec<&Found> = found(&s, *level, *kind, name)
            .into_iter()
            .filter(|f| f.path == *path)
            .collect();
        assert_eq!(hits.len(), 1, "{level:?} {kind:?} {name}: {:?}", paths(&s));
        assert!(!hits[0].outside);
    }
    assert_eq!(s.items.len(), expected.len(), "{:?}", paths(&s));
    for path in &decoys {
        assert!(
            s.items.iter().all(|f| f.path != *path),
            "{}",
            path.display()
        );
    }
    assert_eq!(s.truncated, 0);
    assert_eq!(s.unreadable, 0);
}

#[test]
fn commands_carry_their_namespace() {
    let t = Tree::new();
    let commands = t.config().join("commands");
    put(&commands.join("review/deep.md"), AGENT);
    put(&commands.join("top.md"), AGENT);
    put(&t.dot().join("commands/ns/inner.md"), AGENT);

    let depth = n(MAX_LIST_DEPTH);
    let folders: Vec<String> = (1..=depth + 1).map(|i| format!("f{i}")).collect();
    let mut at_cap = commands.clone();
    for f in &folders[..depth] {
        at_cap.push(f);
    }
    put(&at_cap.join("x.md"), AGENT);
    let mut past_cap = commands.clone();
    for f in &folders {
        past_cap.push(f);
    }
    put(&past_cap.join("y.md"), AGENT);

    let s = scan(&t.roots());

    let at_cap_name = format!("{}:x", folders[..depth].join(":"));
    let mut want = vec!["review:deep".to_string(), "top".to_string(), at_cap_name];
    want.sort();
    assert_eq!(names(&s, Level::User, ItemKind::Command), want);
    assert_eq!(names(&s, Level::Project, ItemKind::Command), ["ns:inner"]);
    assert_eq!(
        one(&s, Level::User, ItemKind::Command, "review:deep").path,
        commands.join("review/deep.md")
    );
    assert!(s.items.iter().all(|f| !f.name.ends_with(":y")));
}

#[test]
fn skills_are_folders_with_skill_md() {
    let t = Tree::new();
    let skills = t.config().join("skills");
    put(&skills.join("real/SKILL.md"), AGENT);
    put(&skills.join("real/helper.md"), AGENT);
    put(&skills.join("empty/README.md"), AGENT);
    put(&skills.join("SKILL.md"), AGENT);
    fs::create_dir_all(skills.join("odd/SKILL.md")).unwrap();
    put(&t.dot().join("skills/local-one/SKILL.md"), AGENT);

    let s = scan(&t.roots());

    assert_eq!(names(&s, Level::User, ItemKind::Skill), ["real"]);
    assert_eq!(names(&s, Level::Project, ItemKind::Skill), ["local-one"]);
    assert_eq!(
        one(&s, Level::User, ItemKind::Skill, "real").path,
        skills.join("real/SKILL.md")
    );
    assert!(s.items.iter().all(|f| f.path != skills.join("SKILL.md")));
}

#[test]
fn memory_files_are_listed_per_project() {
    let t = Tree::new();
    let memory = t.memory();
    put(&memory.join("MEMORY.md"), "Fake memory.\n");
    put(&memory.join("topic-a.md"), "Fake topic.\n");
    put(&memory.parent().unwrap().join("stray.md"), "Fake stray.\n");
    let other = memory_dir(&t.config(), &t.root.join("work").join("other-project"));
    put(&other.join("MEMORY.md"), "Fake other memory.\n");

    let s = scan(&t.roots());

    assert_eq!(
        names(&s, Level::Project, ItemKind::Memory),
        ["MEMORY", "topic-a"]
    );
    assert!(
        s.items
            .iter()
            .all(|f| f.kind != ItemKind::Memory || f.level == Level::Project)
    );
    assert_eq!(
        one(&s, Level::Project, ItemKind::Memory, "topic-a").path,
        memory.join("topic-a.md")
    );
    assert!(s.items.iter().all(|f| !f.path.starts_with(&other)));

    let without_project = scan(&t.user_only());
    assert!(
        without_project
            .items
            .iter()
            .all(|f| f.kind != ItemKind::Memory)
    );
}

fn count(s: &Scan, level: Level, kind: ItemKind) -> usize {
    s.items
        .iter()
        .filter(|f| f.level == level && f.kind == kind)
        .count()
}

#[test]
fn scan_caps_hold() {
    let items = n(MAX_ITEMS_PER_KIND);
    let t = Tree::new();
    let agents = t.config().join("agents");
    fs::create_dir_all(&agents).unwrap();
    for i in 0..items {
        fs::write(agents.join(format!("a-{i:05}.md")), "x\n").unwrap();
    }
    let s = scan(&t.user_only());
    assert_eq!(
        (count(&s, Level::User, ItemKind::Agent), s.truncated),
        (items, 0)
    );
    fs::write(agents.join("a-extra.md"), "x\n").unwrap();
    let s = scan(&t.user_only());
    assert_eq!(
        (count(&s, Level::User, ItemKind::Agent), s.truncated),
        (items, 1)
    );

    let memory_cap = n(MAX_MEMORY_FILES);
    let t = Tree::new();
    let memory = t.memory();
    fs::create_dir_all(&memory).unwrap();
    for i in 0..memory_cap {
        fs::write(memory.join(format!("m-{i:04}.md")), "x\n").unwrap();
    }
    let s = scan(&t.roots());
    assert_eq!(
        (count(&s, Level::Project, ItemKind::Memory), s.truncated),
        (memory_cap, 0)
    );
    fs::write(memory.join("m-extra.md"), "x\n").unwrap();
    let s = scan(&t.roots());
    assert_eq!(
        (count(&s, Level::Project, ItemKind::Memory), s.truncated),
        (memory_cap, 1)
    );

    // How the few fixed locations count towards the entry cap is the scan's own; the margin
    // keeps the lower case under the cap whichever way they count.
    let entries = n(MAX_SCAN_ENTRIES);
    let t = Tree::new();
    let agents = t.config().join("agents");
    fs::create_dir_all(&agents).unwrap();
    fs::write(agents.join("real.md"), AGENT).unwrap();
    for i in 0..entries - 16 {
        fs::write(agents.join(format!("d-{i:06}.txt")), "x\n").unwrap();
    }
    let s = scan(&t.user_only());
    assert_eq!(s.truncated, 0);
    assert_eq!(names(&s, Level::User, ItemKind::Agent), ["real"]);
    for i in entries - 16..entries + 1 {
        fs::write(agents.join(format!("d-{i:06}.txt")), "x\n").unwrap();
    }
    let s = scan(&t.user_only());
    assert!(s.truncated >= 1, "{}", s.truncated);
    assert!(count(&s, Level::User, ItemKind::Agent) <= 1);
}

#[cfg(unix)]
#[test]
fn unreadable_entries_are_counted() {
    use std::os::unix::fs::PermissionsExt;
    let t = Tree::new();
    put(&t.config().join("agents/a.md"), AGENT);
    let commands = t.config().join("commands");
    put(&commands.join("c.md"), AGENT);
    fs::set_permissions(&commands, fs::Permissions::from_mode(0o000)).unwrap();
    let readable_anyway = fs::read_dir(&commands).is_ok();

    let s = scan(&t.roots());
    fs::set_permissions(&commands, fs::Permissions::from_mode(0o755)).unwrap();

    if readable_anyway {
        eprintln!("skipped: permissions do not apply to this user");
        return;
    }
    assert!(s.unreadable >= 1, "{}", s.unreadable);
    assert_eq!(names(&s, Level::User, ItemKind::Agent), ["a"]);
    assert!(names(&s, Level::User, ItemKind::Command).is_empty());
}

#[cfg(unix)]
#[test]
fn links_outside_a_root_are_read_only() {
    use std::os::unix::fs::symlink;
    let t = Tree::new();
    let (c, p, d) = (t.config(), t.project(), t.dot());
    let elsewhere = t.root.join("elsewhere");
    put(&elsewhere.join("out.md"), AGENT);
    put(&elsewhere.join("skill-far/SKILL.md"), AGENT);
    put(&c.join("library/in.md"), AGENT);
    put(&p.join("docs/x.md"), AGENT);
    put(&p.join("docs/notes.md"), AGENT);
    put(&d.join("agents/plain.md"), AGENT);
    fs::create_dir_all(c.join("agents")).unwrap();
    fs::create_dir_all(c.join("skills")).unwrap();
    symlink(elsewhere.join("out.md"), c.join("agents/out.md")).unwrap();
    symlink(c.join("library/in.md"), c.join("agents/in.md")).unwrap();
    symlink(elsewhere.join("skill-far"), c.join("skills/far")).unwrap();
    symlink(p.join("docs/x.md"), d.join("agents/x.md")).unwrap();
    symlink(p.join("docs/notes.md"), p.join("CLAUDE.md")).unwrap();

    let s = scan(&t.roots());

    assert!(one(&s, Level::User, ItemKind::Agent, "out").outside);
    let inside = one(&s, Level::User, ItemKind::Agent, "in");
    assert!(!inside.outside);
    assert_eq!(inside.description.as_deref(), Some("Fake agent"));
    assert!(found(&s, Level::User, ItemKind::Skill, "far").is_empty());
    assert!(s.unreadable >= 1, "{}", s.unreadable);
    assert!(one(&s, Level::Project, ItemKind::Agent, "x").outside);
    assert!(!one(&s, Level::Project, ItemKind::Agent, "plain").outside);
    assert!(one(&s, Level::Project, ItemKind::Instructions, "CLAUDE.md").outside);
}

#[cfg(windows)]
#[test]
fn links_outside_a_root_are_read_only() {
    let t = Tree::new();
    let c = t.config();
    let elsewhere = t.root.join("elsewhere");
    put(&elsewhere.join("out.md"), AGENT);
    put(&elsewhere.join("skill-far/SKILL.md"), AGENT);
    fs::create_dir_all(c.join("skills")).unwrap();
    fs::create_dir_all(c.join("agents")).unwrap();
    let made = std::process::Command::new("cmd")
        .arg("/C")
        .arg("mklink")
        .arg("/J")
        .arg(c.join("skills").join("far"))
        .arg(elsewhere.join("skill-far"))
        .output()
        .unwrap();
    assert!(made.status.success(), "{made:?}");
    let file_link = std::os::windows::fs::symlink_file(
        elsewhere.join("out.md"),
        c.join("agents").join("out.md"),
    )
    .is_ok();

    let s = scan(&t.roots());

    assert!(found(&s, Level::User, ItemKind::Skill, "far").is_empty());
    assert!(s.unreadable >= 1, "{}", s.unreadable);
    if file_link {
        assert!(one(&s, Level::User, ItemKind::Agent, "out").outside);
    }
}

#[test]
fn names_ignore_case_where_the_system_does() {
    let t = Tree::new();
    put(&t.project().join("claude.md"), AGENT);
    put(&t.config().join("claude.md"), AGENT);
    put(&t.config().join("skills/a/skill.md"), AGENT);

    let s = scan(&t.roots());

    let instructions = |level: Level| {
        s.items
            .iter()
            .filter(|f| f.level == level && f.kind == ItemKind::Instructions)
            .filter(|f| f.name.eq_ignore_ascii_case("claude.md"))
            .count()
    };
    if cfg!(any(target_os = "macos", windows)) {
        assert_eq!(instructions(Level::Project), 1, "{:?}", paths(&s));
        assert_eq!(instructions(Level::User), 1, "{:?}", paths(&s));
        assert_eq!(names(&s, Level::User, ItemKind::Skill), ["a"]);
    } else {
        assert!(s.items.is_empty(), "{:?}", paths(&s));
    }
}

#[test]
fn descriptions_are_cleaned_and_cut() {
    let t = Tree::new();
    let agents = t.config().join("agents");
    put(
        &agents.join("odd.md"),
        "---\ndescription: ab\u{202E}cd\u{7}ef\n---\nBody.\n",
    );
    let max = n(MAX_DESCRIPTION_CHARS);
    let long = "x".repeat(max + 50);
    put(
        &agents.join("long.md"),
        &format!("---\ndescription: {long}\n---\nBody.\n"),
    );
    put(
        &agents.join("broken.md"),
        "---\ndescription: never closed\nBody.\n",
    );
    put(&agents.join("bare.md"), "Just a body.\n");

    let s = scan(&t.roots());

    let odd = one(&s, Level::User, ItemKind::Agent, "odd");
    assert_eq!(odd.description.as_deref(), Some("abcdef"));
    assert_eq!(odd.problem, None);
    let cut = one(&s, Level::User, ItemKind::Agent, "long")
        .description
        .clone()
        .unwrap();
    let chars = cut.chars().count();
    assert!(chars <= max && chars + 1 >= max, "{chars}");
    assert!(cut.starts_with(&"x".repeat(max - 1)));
    let broken = one(&s, Level::User, ItemKind::Agent, "broken");
    assert!(broken.problem.as_deref().is_some_and(|p| !p.is_empty()));
    let bare = one(&s, Level::User, ItemKind::Agent, "bare");
    assert_eq!(
        (bare.description.as_deref(), bare.problem.as_deref()),
        (None, None)
    );
}

#[test]
fn shadowed_items_name_the_winner() {
    let t = Tree::new();
    let (c, d) = (t.config(), t.dot());
    for base in [&c, &d] {
        put(&base.join("agents/dup.md"), AGENT);
        put(&base.join("commands/dup.md"), AGENT);
        put(&base.join("skills/dup/SKILL.md"), AGENT);
        put(&base.join("output-styles/dup.md"), AGENT);
        put(&base.join("settings.json"), "{}\n");
    }
    put(&c.join("agents/solo.md"), AGENT);

    let s = scan(&t.roots());
    let marks = shadowed(&s.items);

    assert_eq!(marks.len(), s.items.len());
    let mark = |level: Level, kind: ItemKind, name: &str| {
        let i = s
            .items
            .iter()
            .position(|f| f.level == level && f.kind == kind && f.name == name)
            .unwrap();
        marks[i]
    };
    assert_eq!(
        mark(Level::User, ItemKind::Agent, "dup"),
        Some(Level::Project)
    );
    assert_eq!(mark(Level::Project, ItemKind::Agent, "dup"), None);
    assert_eq!(
        mark(Level::Project, ItemKind::Command, "dup"),
        Some(Level::User)
    );
    assert_eq!(mark(Level::User, ItemKind::Command, "dup"), None);
    assert_eq!(
        mark(Level::Project, ItemKind::Skill, "dup"),
        Some(Level::User)
    );
    assert_eq!(mark(Level::User, ItemKind::Skill, "dup"), None);
    assert_eq!(
        mark(Level::User, ItemKind::OutputStyle, "dup"),
        Some(Level::Project)
    );
    assert_eq!(mark(Level::Project, ItemKind::OutputStyle, "dup"), None);
    assert_eq!(mark(Level::User, ItemKind::Agent, "solo"), None);
    assert_eq!(mark(Level::User, ItemKind::Settings, "settings.json"), None);
}

#[test]
fn rules_folders_follow_the_probe() {
    let t = Tree::new();
    put(&t.config().join("rules/a.md"), "Fake rule.\n");
    put(&t.config().join("rules/notes.txt"), "Fake note.\n");
    put(&t.config().join("notes/r.md"), "Fake stray.\n");
    put(&t.dot().join("rules/b/c.md"), "Fake rule.\n");
    put(&t.dot().join("r.md"), "Fake stray.\n");

    let s = scan(&t.roots());

    assert_eq!(names(&s, Level::User, ItemKind::Instructions), ["a"]);
    assert_eq!(names(&s, Level::Project, ItemKind::Instructions), ["b/c"]);
    assert_eq!(
        one(&s, Level::Project, ItemKind::Instructions, "b/c").path,
        t.dot().join("rules/b/c.md")
    );
    assert_eq!(s.items.len(), 2, "{:?}", paths(&s));
}

fn set_mtime(path: &Path, when: SystemTime) {
    fs::File::options()
        .write(true)
        .open(path)
        .unwrap()
        .set_modified(when)
        .unwrap();
}

#[test]
fn stamps_change_only_with_files() {
    let t = Tree::new();
    let agent = t.config().join("agents/a.md");
    put(&t.config().join("settings.json"), "{}\n");
    put(&agent, AGENT);
    put(&t.dot().join("settings.json"), "{}\n");
    let unrelated = t.root.join("elsewhere/x.md");
    put(&unrelated, AGENT);
    let roots = t.roots();

    let first = stamp(&roots);
    assert_eq!(first.len(), 64);
    assert!(first.chars().all(|ch| ch.is_ascii_hexdigit()));
    assert_eq!(stamp(&roots), first);

    fs::write(&unrelated, "changed\n").unwrap();
    assert_eq!(stamp(&roots), first);

    let mut last = first;
    let mut changed = |what: &str| {
        let now = stamp(&roots);
        assert_ne!(now, last, "{what} kept the stamp");
        last = now;
    };
    set_mtime(&agent, SystemTime::now() + Duration::from_secs(3600));
    changed("touching");
    let when = fs::metadata(&agent).unwrap().modified().unwrap();
    fs::write(&agent, format!("{AGENT}more\n")).unwrap();
    set_mtime(&agent, when);
    changed("growing");
    put(&t.config().join("agents/b.md"), AGENT);
    changed("adding");
    fs::remove_file(t.config().join("agents/b.md")).unwrap();
    changed("removing");
}
