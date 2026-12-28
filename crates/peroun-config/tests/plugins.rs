use std::fs;
use std::path::{Path, PathBuf};

use peroun_config::limits::{MAX_ITEMS_PER_KIND, MAX_SETTINGS_BYTES};
use peroun_config::plugins::{PluginRoot, PluginScan, scan_plugin};
use peroun_config::{ItemKind, Level};
use serde_json::{Value, json};

struct Tree {
    _dir: tempfile::TempDir,
    root: PathBuf,
}

impl Tree {
    fn new() -> Tree {
        let dir = tempfile::tempdir().unwrap();
        let root = fs::canonicalize(dir.path()).unwrap();
        Tree { _dir: dir, root }
    }

    fn plugin(&self, name: &str) -> PathBuf {
        let folder = self.root.join("plugins").join(name);
        fs::create_dir_all(&folder).unwrap();
        folder
    }
}

fn n<T: TryInto<usize>>(value: T) -> usize
where
    T::Error: std::fmt::Debug,
{
    value.try_into().unwrap()
}

fn put(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn agent(name: &str) -> String {
    format!("---\nname: {name}\ndescription: Fake agent\n---\nBody.\n")
}

const COMMAND: &str = "---\ndescription: Fake command\n---\nSay fake.\n";

fn skill(name: &str) -> String {
    format!("---\nname: {name}\ndescription: Fake skill\n---\nBody.\n")
}

fn manifest(folder: &Path, value: &Value) {
    put(
        &folder.join(".claude-plugin/plugin.json"),
        &serde_json::to_string_pretty(value).unwrap(),
    );
}

fn hooks_file(path: &Path, hooks: &Value) {
    put(
        path,
        &serde_json::to_string_pretty(&json!({ "hooks": hooks })).unwrap(),
    );
}

fn group(matcher: Option<&str>, command: &str) -> Value {
    let mut g = json!({ "hooks": [{ "type": "command", "command": command }] });
    if let Some(m) = matcher {
        g["matcher"] = json!(m);
    }
    g
}

fn fixture(name: &str) -> PathBuf {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/config/plugins")
        .join(name);
    fs::canonicalize(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn root(folder: &Path, level: Level) -> PluginRoot {
    PluginRoot {
        id: "demo-tools@demo-market".to_string(),
        level,
        folder: folder.to_path_buf(),
    }
}

fn scan_at(folder: &Path) -> PluginScan {
    scan_plugin(&root(folder, Level::User))
}

fn names(s: &PluginScan, kind: ItemKind) -> Vec<String> {
    let mut v: Vec<String> = s
        .items
        .iter()
        .filter(|f| f.kind == kind)
        .map(|f| f.name.clone())
        .collect();
    v.sort();
    v
}

fn commands(s: &PluginScan) -> Vec<String> {
    s.hooks.iter().filter_map(|h| h.command.clone()).collect()
}

fn triples(s: &PluginScan) -> Vec<(String, Option<String>, Option<String>)> {
    s.hooks
        .iter()
        .map(|h| (h.event.clone(), h.matcher.clone(), h.command.clone()))
        .collect()
}

fn triple(
    event: &str,
    matcher: Option<&str>,
    command: &str,
) -> (String, Option<String>, Option<String>) {
    (
        event.to_string(),
        matcher.map(str::to_string),
        Some(command.to_string()),
    )
}

fn full_plugin(t: &Tree, name: &str) -> PathBuf {
    let p = t.plugin(name);
    put(&p.join("agents/a1.md"), &agent("a1"));
    put(&p.join("commands/c1.md"), COMMAND);
    put(&p.join("skills/s1/SKILL.md"), &skill("s1"));
    put(&p.join("extra/e1.md"), COMMAND);
    put(&p.join("more/m1.md"), COMMAND);
    p
}

#[test]
fn manifest_paths_and_default_folders() {
    let t = Tree::new();

    let plain = full_plugin(&t, "plain");
    manifest(&plain, &json!({ "name": "demo-tools", "version": "0.0.1" }));
    let s = scan_plugin(&root(&plain, Level::Project));
    assert!(s.problems.is_empty(), "{:?}", s.problems);
    assert_eq!(names(&s, ItemKind::Agent), ["a1"]);
    assert_eq!(names(&s, ItemKind::Command), ["c1"]);
    assert_eq!(names(&s, ItemKind::Skill), ["s1"]);
    assert_eq!(s.items.len(), 3, "{:?}", s.items);
    assert!(s.items.iter().all(|f| f.level == Level::Project));
    assert!(
        s.items
            .iter()
            .all(|f| f.path.starts_with(&plain) && !f.outside)
    );
    assert_eq!(s.truncated, 0);

    let one = full_plugin(&t, "one");
    manifest(
        &one,
        &json!({ "name": "demo-tools", "commands": ["extra/"] }),
    );
    let s = scan_at(&one);
    assert!(s.problems.is_empty(), "{:?}", s.problems);
    assert_eq!(names(&s, ItemKind::Command), ["e1"]);
    assert_eq!(names(&s, ItemKind::Agent), ["a1"]);
    assert_eq!(names(&s, ItemKind::Skill), ["s1"]);

    let single = full_plugin(&t, "single");
    manifest(
        &single,
        &json!({ "name": "demo-tools", "commands": "./extra/" }),
    );
    assert_eq!(names(&scan_at(&single), ItemKind::Command), ["e1"]);

    let two = full_plugin(&t, "two");
    manifest(
        &two,
        &json!({ "name": "demo-tools", "commands": ["extra/", "./more/"] }),
    );
    let s = scan_at(&two);
    assert!(s.problems.is_empty(), "{:?}", s.problems);
    assert_eq!(names(&s, ItemKind::Command), ["e1", "m1"]);
}

#[test]
fn paths_out_of_the_plugin_are_problems() {
    let t = Tree::new();
    let outside = t.root.join("outside");
    put(&outside.join("c-out.md"), COMMAND);
    put(&outside.join("a-out.md"), &agent("a-out"));
    hooks_file(
        &outside.join("hooks.json"),
        &json!({ "PreToolUse": [group(Some("Bash"), "echo fake-outside")] }),
    );

    let check = |name: &str, member: &str, value: Value| {
        let p = t.plugin(name);
        put(&p.join("extra/c-in.md"), COMMAND);
        let mut m = json!({ "name": "demo-tools" });
        m[member] = value;
        manifest(&p, &m);
        let s = scan_at(&p);
        assert!(
            s.problems
                .iter()
                .any(|line| line.contains(member) && line.contains("outside the plugin")),
            "{name}: {:?}",
            s.problems
        );
        assert!(
            s.items.iter().all(|f| !f.path.starts_with(&outside)),
            "{name}: {:?}",
            s.items
        );
        assert!(
            s.items
                .iter()
                .all(|f| f.name != "c-out" && f.name != "a-out"),
            "{name}: {:?}",
            s.items
        );
        assert!(
            commands(&s).iter().all(|c| !c.contains("fake-outside")),
            "{name}: {:?}",
            s.hooks
        );
        s
    };

    check("dots", "commands", json!("../../outside/"));
    check("dots-list", "commands", json!(["extra/", "../../outside/"]));
    check("dots-agents", "agents", json!("../../outside/"));
    check("dots-hooks", "hooks", json!("../../outside/hooks.json"));
    let abs = outside.to_string_lossy().into_owned();
    check("absolute", "commands", json!(abs));
    let inside_abs = t.root.join("plugins/abs-in/extra");
    let s = check(
        "abs-in",
        "commands",
        json!(inside_abs.to_string_lossy().into_owned()),
    );
    assert!(names(&s, ItemKind::Command).is_empty(), "{:?}", s.items);

    #[cfg(unix)]
    {
        use std::os::unix::fs::symlink;
        let p = t.plugin("linked");
        symlink(&outside, p.join("linked")).unwrap();
        let s = check("linked", "commands", json!("./linked/"));
        assert!(names(&s, ItemKind::Command).is_empty(), "{:?}", s.items);
    }
}

#[test]
fn plugin_hooks_from_file_and_inline() {
    let t = Tree::new();

    let file = t.plugin("file");
    hooks_file(
        &file.join("hooks/hooks.json"),
        &json!({ "PreToolUse": [group(Some("Bash"), "echo fake-file")] }),
    );
    let s = scan_at(&file);
    assert!(s.problems.is_empty(), "{:?}", s.problems);
    assert_eq!(
        triples(&s),
        [triple("PreToolUse", Some("Bash"), "echo fake-file")]
    );

    let named = t.plugin("named");
    manifest(
        &named,
        &json!({ "name": "demo-tools", "hooks": "./more/hooks.json" }),
    );
    hooks_file(
        &named.join("more/hooks.json"),
        &json!({ "PostToolUse": [group(Some("Edit"), "echo fake-named")] }),
    );
    let s = scan_at(&named);
    assert!(s.problems.is_empty(), "{:?}", s.problems);
    assert_eq!(
        triples(&s),
        [triple("PostToolUse", Some("Edit"), "echo fake-named")]
    );

    let inline = t.plugin("inline");
    manifest(
        &inline,
        &json!({ "name": "demo-tools", "hooks": {
            "Notification": [group(Some("fake-match"), "echo fake-inline")]
        } }),
    );
    let s = scan_at(&inline);
    assert!(s.problems.is_empty(), "{:?}", s.problems);
    assert_eq!(
        triples(&s),
        [triple(
            "Notification",
            Some("fake-match"),
            "echo fake-inline"
        )]
    );

    let both = t.plugin("both");
    hooks_file(
        &both.join("hooks/hooks.json"),
        &json!({ "PreToolUse": [group(Some("Bash"), "echo fake-both-file")] }),
    );
    manifest(
        &both,
        &json!({ "name": "demo-tools", "hooks": {
            "PostToolUse": [group(Some("Write"), "echo fake-both-inline")],
            "hooks": { "Stop": [group(None, "echo fake-not-an-event")] }
        } }),
    );
    let s = scan_at(&both);
    assert_eq!(
        triples(&s),
        [
            triple("PreToolUse", Some("Bash"), "echo fake-both-file"),
            triple("PostToolUse", Some("Write"), "echo fake-both-inline"),
        ]
    );

    let s = scan_at(&fixture("p-hookpath"));
    let mut got = commands(&s);
    got.sort();
    assert_eq!(got.len(), 2, "{:?}", s.hooks);
    assert!(got[0].contains("sample-default-file"), "{got:?}");
    assert!(got[1].contains("sample-named-file"), "{got:?}");
    assert!(s.hooks.iter().all(|h| h.event == "UserPromptSubmit"));

    let s = scan_at(&fixture("p-inline"));
    let got = commands(&s);
    assert_eq!(got.len(), 1, "{:?}", s.hooks);
    assert!(got[0].contains("sample-inline"), "{got:?}");

    let s = scan_at(&fixture("p-proj"));
    let got = commands(&s);
    assert_eq!(got.len(), 1, "{:?}", s.hooks);
    assert!(got[0].contains("sample-default-file"), "{got:?}");
    assert!(got.iter().all(|c| !c.contains("sample-wrapped")));

    let broken = t.plugin("broken");
    put(&broken.join("hooks/hooks.json"), "{ \"hooks\": { not json");
    manifest(
        &broken,
        &json!({ "name": "demo-tools", "hooks": {
            "Stop": [group(Some("fake-match"), "echo fake-still-read")]
        } }),
    );
    let s = scan_at(&broken);
    assert!(!s.problems.is_empty(), "{:?}", s.hooks);
    assert_eq!(
        triples(&s),
        [triple("Stop", Some("fake-match"), "echo fake-still-read")]
    );
}

#[test]
fn plugin_without_a_manifest_reads_its_folders() {
    let s = scan_at(&fixture("p-noman"));
    assert!(s.problems.is_empty(), "{:?}", s.problems);
    assert_eq!(names(&s, ItemKind::Command), ["noman-cmd"]);
    assert_eq!(s.items.len(), 1, "{:?}", s.items);
    let got = commands(&s);
    assert_eq!(got.len(), 1, "{:?}", s.hooks);
    assert!(got[0].contains("sample-noman"), "{got:?}");
    assert_eq!(s.hooks[0].event, "UserPromptSubmit");
}

#[test]
fn plugin_caps_hold() {
    let cap = n(MAX_ITEMS_PER_KIND);
    let t = Tree::new();
    let many = t.plugin("many");
    for i in 0..cap {
        put(&many.join(format!("commands/c-{i:05}.md")), COMMAND);
    }
    let s = scan_at(&many);
    assert_eq!((names(&s, ItemKind::Command).len(), s.truncated), (cap, 0));
    put(&many.join("commands/c-extra.md"), COMMAND);
    let s = scan_at(&many);
    assert_eq!((names(&s, ItemKind::Command).len(), s.truncated), (cap, 1));

    let bytes = n(MAX_SETTINGS_BYTES);
    let sized = |name: &str, size: usize| {
        let p = t.plugin(name);
        put(&p.join("commands/c1.md"), COMMAND);
        put(&p.join("extra/e1.md"), COMMAND);
        let head = r#"{"name":"demo-tools","commands":["extra/"]"#;
        let text = format!("{head}{}}}", " ".repeat(size - head.len() - 1));
        assert_eq!(text.len(), size);
        put(&p.join(".claude-plugin/plugin.json"), &text);
        scan_at(&p)
    };
    let s = sized("at-cap", bytes);
    assert!(s.problems.is_empty(), "{:?}", s.problems);
    assert_eq!(names(&s, ItemKind::Command), ["e1"]);
    let s = sized("past-cap", bytes + 1);
    assert!(!s.problems.is_empty());
    assert_eq!(names(&s, ItemKind::Command), ["c1"]);
}

#[cfg(unix)]
#[test]
fn links_out_of_a_plugin_are_read_only() {
    use std::os::unix::fs::symlink;
    let t = Tree::new();
    let elsewhere = t.root.join("elsewhere");
    put(&elsewhere.join("out.md"), COMMAND);
    let p = t.plugin("links");
    put(&p.join("library/in.md"), COMMAND);
    put(&p.join("commands/plain.md"), COMMAND);
    fs::create_dir_all(p.join("commands")).unwrap();
    symlink(elsewhere.join("out.md"), p.join("commands/out.md")).unwrap();
    symlink(p.join("library/in.md"), p.join("commands/in.md")).unwrap();

    let s = scan_at(&p);
    assert_eq!(names(&s, ItemKind::Command), ["in", "out", "plain"]);
    let by = |name: &str| {
        s.items
            .iter()
            .find(|f| f.kind == ItemKind::Command && f.name == name)
            .unwrap()
    };
    assert!(by("out").outside, "{:?}", by("out"));
    assert!(!by("in").outside, "{:?}", by("in"));
    assert!(!by("plain").outside, "{:?}", by("plain"));
}
