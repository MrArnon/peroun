use std::fs;
use std::path::{Path, PathBuf};

use peroun_config::limits::{MAX_SKILL_DEPTH, MAX_SKILL_FILES};
use peroun_config::scan::{SkillFile, skill_files};

fn count<T: TryInto<usize>>(v: T) -> usize
where
    T::Error: std::fmt::Debug,
{
    v.try_into().unwrap()
}

struct Root {
    _dir: tempfile::TempDir,
    root: PathBuf,
}

impl Root {
    fn new() -> Root {
        let dir = tempfile::tempdir().unwrap();
        let root = fs::canonicalize(dir.path()).unwrap().join("config");
        fs::create_dir_all(&root).unwrap();
        Root { _dir: dir, root }
    }

    fn skill(&self, name: &str) -> PathBuf {
        let dir = self.root.join("skills").join(name);
        put(
            &dir.join("SKILL.md"),
            &format!("---\nname: {name}\ndescription: Fake skill\n---\nFake body.\n"),
        );
        dir
    }
}

fn put(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn names(files: &[SkillFile]) -> Vec<String> {
    files.iter().map(|f| f.name.clone()).collect()
}

#[test]
fn skill_files_are_listed_and_capped() {
    let r = Root::new();
    let demo = r.skill("demo");
    put(
        &demo.join("scripts").join("check.sh"),
        "#!/bin/sh\necho fake\n",
    );
    put(&demo.join("ref").join("a.md"), "Fake reference.\n");
    put(&demo.join(".git").join("config"), "[fake]\n");

    let (files, cut) = skill_files(&demo, &r.root);
    assert_eq!(names(&files), ["ref/a.md", "scripts/check.sh"]);
    assert_eq!(cut, 0);
    assert_eq!(files[0].path, demo.join("ref").join("a.md"));
    assert_eq!(files[1].path, demo.join("scripts").join("check.sh"));
    assert!(files.iter().all(|f| !f.outside), "{:?}", names(&files));

    let max = count(MAX_SKILL_FILES);
    let name_of = |i: usize| format!("f{i:05}.txt");
    let full = r.skill("full");
    for i in 0..max {
        put(&full.join(name_of(i)), "fake\n");
    }
    let (files, cut) = skill_files(&full, &r.root);
    assert_eq!(files.len(), max);
    assert_eq!(cut, 0);

    put(&full.join(name_of(max)), "fake\n");
    let (files, cut) = skill_files(&full, &r.root);
    assert_eq!(files.len(), max);
    assert_eq!(cut, 1);
    let want: Vec<String> = (0..max).map(name_of).collect();
    assert_eq!(names(&files), want, "the first by path are kept");

    let deep = r.skill("deep");
    let depth = count(MAX_SKILL_DEPTH);
    let folders: Vec<String> = (1..=depth + 1).map(|i| format!("d{i}")).collect();
    let at = |n: usize| folders[..n].iter().fold(deep.clone(), |p, f| p.join(f));
    put(&at(depth).join("deep.md"), "fake\n");
    put(&at(depth + 1).join("deeper.md"), "fake\n");
    let (files, _) = skill_files(&deep, &r.root);
    let listed = names(&files);
    let deep_name = format!("{}/deep.md", folders[..depth].join("/"));
    assert_eq!(listed, [deep_name], "{listed:?}");
}

#[test]
fn skill_file_links_out_are_read_only() {
    let r = Root::new();
    let demo = r.skill("demo");
    let outside = r.root.parent().unwrap().join("elsewhere").join("out.sh");
    put(&outside, "echo fake-outside\n");
    let inside = r.root.join("shared").join("in.sh");
    put(&inside, "echo fake-inside\n");
    let link_out = demo.join("out.sh");
    let link_in = demo.join("in.sh");
    if let Err(e) = link_file(&outside, &link_out).and_then(|()| link_file(&inside, &link_in)) {
        eprintln!("skipped: this runner cannot make a file link ({e})");
        return;
    }

    let (files, cut) = skill_files(&demo, &r.root);
    assert_eq!(cut, 0);
    let of = |name: &str| {
        files
            .iter()
            .find(|f| f.name == name)
            .unwrap_or_else(|| panic!("{name} not listed in {:?}", names(&files)))
    };
    assert!(of("out.sh").outside);
    assert!(!of("in.sh").outside);
}

#[cfg(unix)]
fn link_file(target: &Path, link: &Path) -> std::io::Result<()> {
    std::os::unix::fs::symlink(target, link)
}

#[cfg(windows)]
fn link_file(target: &Path, link: &Path) -> std::io::Result<()> {
    std::os::windows::fs::symlink_file(target, link)
}
