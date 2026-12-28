use std::cell::RefCell;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use peroun_config::imports::{Import, ImportRead, follow, import_specs};
use peroun_config::limits::{MAX_IMPORT_DEPTH, MAX_IMPORTS};

fn count<T: TryInto<usize>>(v: T) -> usize
where
    T::Error: std::fmt::Debug,
{
    v.try_into().unwrap()
}

fn specs(text: &str) -> Vec<String> {
    import_specs(text)
}

// A synthetic tree in memory: `read` answers its text, records every call and answers
// `Skipped` for the paths in `skip`.
struct Mem {
    base: PathBuf,
    texts: HashMap<PathBuf, String>,
    skip: Vec<PathBuf>,
    calls: RefCell<Vec<PathBuf>>,
}

impl Mem {
    fn new() -> Mem {
        Mem {
            base: PathBuf::from("fake-root").join("work"),
            texts: HashMap::new(),
            skip: Vec::new(),
            calls: RefCell::new(Vec::new()),
        }
    }

    fn at(&self, name: &str) -> PathBuf {
        self.base.join(name)
    }

    fn file(&mut self, name: &str, text: &str) -> PathBuf {
        let path = self.at(name);
        self.texts.insert(path.clone(), text.to_string());
        path
    }

    fn read(&self, path: &Path) -> ImportRead {
        self.calls.borrow_mut().push(path.to_path_buf());
        if self.skip.iter().any(|p| p == path) {
            return ImportRead::Skipped;
        }
        match self.texts.get(path) {
            Some(text) => ImportRead::Text(text.clone()),
            None => ImportRead::Missing,
        }
    }

    fn follow(&self, file: &Path) -> Vec<Import> {
        follow(file, &PathBuf::from("fake-home"), &|p| self.read(p))
    }

    fn asked(&self, path: &Path) -> usize {
        self.calls.borrow().iter().filter(|p| *p == path).count()
    }
}

fn paths(imports: &[Import]) -> Vec<PathBuf> {
    imports.iter().map(|i| i.path.clone()).collect()
}

#[test]
fn import_specs_skip_code() {
    assert_eq!(specs("Some prose @a.md here.\n"), ["a.md"]);
    assert_eq!(specs("@a.md\n"), ["a.md"]);
    assert_eq!(specs("\t@a.md\n"), ["a.md"]);
    assert!(specs("Code `@b.md` here.\n").is_empty());
    assert!(specs("Code ``x @b.md ` y`` here.\n").is_empty());
    assert!(specs("```\n@b.md\n```\n").is_empty());
    assert!(specs("````\n@b.md\n````\n").is_empty());
    assert!(specs("~~~\n@b.md\n~~~\n").is_empty());
    assert!(specs("Write to someone@example.invalid today.\n").is_empty());
    assert_eq!(specs("@c.md.\n"), ["c.md"]);
    for end in [",", ";", ":", ")"] {
        assert_eq!(
            specs(&format!("(see @c.md{end} next)\n")),
            ["c.md"],
            "{end}"
        );
    }
    assert_eq!(specs("@sub\\ dir/d.md\n"), ["sub dir/d.md"]);
    assert_eq!(specs("@sub dir/d.md\n"), ["sub"]);

    let text = "First @a.md.\n`@b.md`\n```\n@b.md\n```\n~~~\n@b.md\n~~~\n\
                someone@example.invalid\n@c.md,\n@sub\\ dir/d.md\n";
    assert_eq!(specs(text), ["a.md", "c.md", "sub dir/d.md"]);
}

// Copies the fixture tree to a temporary folder with `{root}` replaced by that folder.
fn tree() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().to_path_buf();
    let from = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/config/imports/tree");
    copy(&from, &root, &root.to_string_lossy());
    (dir, root)
}

fn copy(from: &Path, to: &Path, root: &str) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap().flatten() {
        let target = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy(&entry.path(), &target, root);
            continue;
        }
        let bytes = fs::read(entry.path()).unwrap();
        match String::from_utf8(bytes) {
            Ok(text) => fs::write(&target, text.replace("{root}", root)).unwrap(),
            Err(e) => fs::write(&target, e.into_bytes()).unwrap(),
        }
    }
}

fn disk(path: &Path) -> ImportRead {
    match fs::read_to_string(path) {
        Ok(text) => ImportRead::Text(text),
        Err(_) => ImportRead::Missing,
    }
}

fn depth_one<'a>(imports: &'a [Import], spec: &str) -> &'a Import {
    imports
        .iter()
        .find(|i| i.depth == 1 && i.spec == spec)
        .unwrap_or_else(|| panic!("{spec} not imported: {:?}", paths(imports)))
}

#[test]
fn imports_follow_relative_home_and_absolute() {
    let (_dir, root) = tree();
    let home = root.join("home-folder");

    let user = root.join("config").join("CLAUDE.md");
    let imports = follow(&user, &home, &disk);
    let outside_user = format!("{}/outside/outside-user.md", root.to_string_lossy());
    for (spec, want) in [
        ("user-rel.md", root.join("config").join("user-rel.md")),
        ("~/home-user.md", home.join("home-user.md")),
        (
            outside_user.as_str(),
            root.join("outside").join("outside-user.md"),
        ),
    ] {
        let import = depth_one(&imports, spec);
        assert_eq!(import.path, want, "{spec}");
        assert_eq!(import.from, user, "{spec}");
        assert!(import.found && !import.repeat && !import.skipped, "{spec}");
    }

    let project = root.join("project").join("CLAUDE.md");
    let imports = follow(&project, &home, &disk);
    let abs = format!("{}/project/abs-import.md", root.to_string_lossy());
    for (spec, want) in [
        (
            "rel/hop1.md",
            root.join("project").join("rel").join("hop1.md"),
        ),
        ("~/home-import.md", home.join("home-import.md")),
        (abs.as_str(), root.join("project").join("abs-import.md")),
    ] {
        let import = depth_one(&imports, spec);
        assert_eq!(import.path, want, "{spec}");
        assert_eq!(import.from, project, "{spec}");
        assert!(import.found, "{spec}");
    }
    let hop2 = imports
        .iter()
        .find(|i| i.spec == "hop2.md")
        .unwrap_or_else(|| panic!("hop2 not followed: {:?}", paths(&imports)));
    assert_eq!(hop2.depth, 2);
    assert_eq!(hop2.from, root.join("project").join("rel").join("hop1.md"));
    assert_eq!(hop2.path, root.join("project").join("rel").join("hop2.md"));
}

fn chain(mem: &mut Mem, hops: usize) -> PathBuf {
    let root = mem.file("root.md", "Fake root.\n@h1.md\n");
    for i in 1..=hops + 1 {
        mem.file(
            &format!("h{i}.md"),
            &format!("Fake hop {i}.\n@h{}.md\n", i + 1),
        );
    }
    root
}

#[test]
fn import_depth_and_count_caps() {
    let depth = count(MAX_IMPORT_DEPTH);
    let mut mem = Mem::new();
    let root = chain(&mut mem, depth);
    let imports = mem.follow(&root);
    let want: Vec<PathBuf> = (1..=depth).map(|i| mem.at(&format!("h{i}.md"))).collect();
    assert_eq!(paths(&imports), want);
    let depths: Vec<usize> = imports.iter().map(|i| i.depth).collect();
    assert_eq!(depths, (1..=depth).collect::<Vec<_>>());
    assert!(imports.iter().all(|i| i.found && !i.repeat && !i.skipped));
    let beyond = mem.at(&format!("h{}.md", depth + 1));
    assert_eq!(mem.asked(&beyond), 0, "one hop more was read");

    let max = count(MAX_IMPORTS);
    for n in [max, max + 1] {
        let mut mem = Mem::new();
        let lines: String = (0..n).map(|i| format!("@f{i}.md\n")).collect();
        let root = mem.file("root.md", &lines);
        for i in 0..n {
            mem.file(&format!("f{i}.md"), "");
        }
        let imports = mem.follow(&root);
        let want: Vec<PathBuf> = (0..max).map(|i| mem.at(&format!("f{i}.md"))).collect();
        assert_eq!(paths(&imports), want, "{n} imports");
    }
}

#[test]
fn import_cycles_are_listed_once() {
    let mut mem = Mem::new();
    let a = mem.file("a.md", "Fake A.\n@b.md\n");
    let b = mem.file("b.md", "Fake B.\n@a.md\n");
    let imports = mem.follow(&a);
    assert_eq!(paths(&imports), [b.clone(), a.clone()]);
    assert!(!imports[0].repeat && imports[0].found);
    assert_eq!((imports[0].depth, &imports[0].from), (1, &a));
    assert!(imports[1].repeat, "the second visit is a repeat");
    assert_eq!((imports[1].depth, &imports[1].from), (2, &b));
    assert_eq!(mem.asked(&a), 1);
    assert_eq!(mem.asked(&b), 1);
}

#[test]
fn missing_imports_are_marked() {
    let mut mem = Mem::new();
    let root = mem.file("root.md", "Fake.\n@nowhere.md\n");
    let imports = mem.follow(&root);
    assert_eq!(paths(&imports), [mem.at("nowhere.md")]);
    let import = &imports[0];
    assert_eq!(import.spec, "nowhere.md");
    assert!(!import.found && !import.repeat && !import.skipped);
}

#[test]
fn skipped_imports_are_not_followed() {
    let mut mem = Mem::new();
    let root = mem.file("root.md", "Fake.\n@skip.md\n@kept.md\n");
    let skip = mem.file("skip.md", "Fake skipped.\n@hidden.md\n");
    mem.file("hidden.md", "Fake hidden.\n");
    mem.file("kept.md", "Fake kept.\n");
    mem.skip.push(skip.clone());

    let imports = mem.follow(&root);
    assert_eq!(paths(&imports), [skip.clone(), mem.at("kept.md")]);
    let skipped = &imports[0];
    assert!(skipped.skipped && !skipped.found && !skipped.repeat);
    assert!(imports[1].found && !imports[1].skipped);
    assert_eq!(mem.asked(&mem.at("hidden.md")), 0);
}
