use std::fs;
use std::path::{Path, PathBuf};

use peroun_lib::ResolvedPaths;
use peroun_lib::viewer::access::{Granted, MAX_GRANTS, MAX_OPEN_IDS, ViewerState};
use peroun_lib::viewer::read::{display_path, file_facts};

const REFUSED: &str = "Peroun cannot open this file here";
const GONE: &str = "The file was moved or deleted";

fn base() -> (tempfile::TempDir, PathBuf) {
    let tmp = tempfile::tempdir().unwrap();
    let real = fs::canonicalize(tmp.path()).unwrap();
    (tmp, real)
}

fn s(p: &Path) -> String {
    p.to_str().unwrap().to_string()
}

fn file(path: &Path, text: &str) -> PathBuf {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
    path.to_path_buf()
}

fn root_with_file(base: &Path) -> (PathBuf, PathBuf) {
    let root = base.join("root");
    let a = file(&root.join("a.txt"), "alpha");
    (root, a)
}

fn no_links() -> ResolvedPaths {
    ResolvedPaths::new(8)
}

fn ok<T>(r: Result<T, String>, what: &str) -> T {
    match r {
        Ok(v) => v,
        Err(e) => panic!("{what}: refused with {e:?}"),
    }
}

fn refused<T>(r: Result<T, String>, what: &str) -> String {
    match r {
        Ok(_) => panic!("{what}: admitted"),
        Err(e) => e,
    }
}

fn assert_granted(g: &Granted, path: &Path, root: &Path) {
    assert_eq!(g.path, path);
    assert_eq!(g.root, root);
}

#[test]
fn link_paths_are_admitted() {
    let (_tmp, base) = base();
    let (root, a) = root_with_file(&base);
    let links = no_links();
    links.remember(s(&a), root.clone());
    let state = ViewerState::default();
    let (_id, g) = ok(state.admit(&s(&a), &links, &[]), "link");
    assert_granted(&g, &a, &root);
}

#[test]
fn known_folder_files_are_admitted() {
    let (_tmp, base) = base();
    let (root, a) = root_with_file(&base);
    let deep = file(&root.join("sub").join("deep").join("b.txt"), "beta");
    let state = ViewerState::default();
    let known = [root.clone()];
    let (_id, g) = ok(state.admit(&s(&a), &no_links(), &known), "top");
    assert_granted(&g, &a, &root);
    let (_id, g) = ok(state.admit(&s(&deep), &no_links(), &known), "deep");
    assert_granted(&g, &deep, &root);
}

#[test]
fn picked_files_are_admitted() {
    let (_tmp, base) = base();
    let (root, a) = root_with_file(&base);
    let state = ViewerState::default();
    let (_id, g) = ok(state.admit_picked(&a), "pick");
    assert_granted(&g, &a, &root);
    let (_id, g) = ok(state.admit(&s(&a), &no_links(), &[]), "after pick");
    assert_granted(&g, &a, &root);
}

#[test]
fn paths_outside_every_root_are_refused() {
    let (_tmp, base) = base();
    let (root, a) = root_with_file(&base);
    let outside = file(&base.join("outside.txt"), "out");
    let links = no_links();
    links.remember(s(&a), root.clone());
    let state = ViewerState::default();
    ok(state.admit_picked(&a), "pick");
    let e = refused(state.admit(&s(&outside), &links, &[root]), "outside");
    assert_eq!(e, REFUSED);
}

#[test]
fn dot_dot_and_symlinks_cannot_leave_a_root() {
    let (_tmp, base) = base();
    let (root, _a) = root_with_file(&base);
    fs::create_dir_all(root.join("sub")).unwrap();
    let outside = file(&base.join("outside.txt"), "out");
    let known = [root.clone()];
    let state = ViewerState::default();
    let up = root.join("sub").join("..").join("..").join("outside.txt");
    assert_eq!(
        refused(state.admit(&s(&up), &no_links(), &known), "dot dot"),
        REFUSED
    );
    #[cfg(unix)]
    {
        let link = root.join("link.txt");
        std::os::unix::fs::symlink(&outside, &link).unwrap();
        assert_eq!(
            refused(state.admit(&s(&link), &no_links(), &known), "symlink"),
            REFUSED
        );
    }
    #[cfg(windows)]
    {
        let target = base.join("outdir");
        file(&target.join("x.txt"), "out");
        let junction = root.join("j");
        let made = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(&junction)
            .arg(&target)
            .status()
            .map(|st| st.success())
            .unwrap_or(false);
        if made {
            let through = junction.join("x.txt");
            assert_eq!(
                refused(state.admit(&s(&through), &no_links(), &known), "junction"),
                REFUSED
            );
        }
    }
    let _ = outside;
}

#[test]
fn special_files_are_refused() {
    let (_tmp, base) = base();
    let (root, _a) = root_with_file(&base);
    let sub = root.join("sub");
    fs::create_dir_all(&sub).unwrap();
    let known = [root.clone()];
    let state = ViewerState::default();
    assert_eq!(
        refused(state.admit(&s(&sub), &no_links(), &known), "directory"),
        REFUSED
    );
    #[cfg(unix)]
    {
        let fifo = root.join("pipe");
        let st = std::process::Command::new("mkfifo")
            .arg(&fifo)
            .status()
            .unwrap();
        assert!(st.success());
        assert_eq!(
            refused(state.admit(&s(&fifo), &no_links(), &known), "fifo"),
            REFUSED
        );
    }
    #[cfg(windows)]
    {
        let stream = format!("{}:hidden", s(&root.join("a.txt")));
        let _ = fs::write(&stream, "hidden");
        assert_eq!(
            refused(state.admit(&stream, &no_links(), &known), "stream"),
            REFUSED
        );
    }
}

fn docs_layout(base: &Path) -> (PathBuf, PathBuf) {
    let root = base.join("root");
    let md = file(&root.join("docs").join("a.md"), "# Fake notes");
    file(
        &root.join("docs").join("img").join("b.png"),
        "not really a png",
    );
    file(&root.join("notes").join("c.md"), "# Fake c");
    file(&base.join("secret.txt"), "fake secret");
    (root, md)
}

#[test]
fn relative_resources_stay_in_the_root() {
    let (_tmp, base) = base();
    let (root, md) = docs_layout(&base);
    let state = ViewerState::default();
    let (id, _g) = ok(
        state.admit(&s(&md), &no_links(), std::slice::from_ref(&root)),
        "markdown",
    );
    let (_rid, g) = ok(state.admit_relative(&id, "img/b.png"), "image");
    assert_granted(&g, &root.join("docs").join("img").join("b.png"), &root);
    let (_rid, g) = ok(state.admit_relative(&id, "../notes/c.md"), "sibling");
    assert_granted(&g, &root.join("notes").join("c.md"), &root);
    let absolute = if cfg!(windows) { r"C:\x" } else { "/etc/hosts" };
    for rel in ["../../secret.txt", absolute, "img/b\0.png", "img"] {
        assert_eq!(
            refused(state.admit_relative(&id, rel), rel),
            REFUSED,
            "{rel:?}"
        );
    }
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(base.join("secret.txt"), root.join("docs").join("out.txt"))
            .unwrap();
        assert_eq!(
            refused(state.admit_relative(&id, "out.txt"), "symlink"),
            REFUSED
        );
    }
}

#[test]
fn relative_opens_are_granted_by_path() {
    let (_tmp, base) = base();
    let (root, md) = docs_layout(&base);
    let state = ViewerState::default();
    let (id, _g) = ok(
        state.admit(&s(&md), &no_links(), std::slice::from_ref(&root)),
        "markdown",
    );
    let c = root.join("notes").join("c.md");
    assert_eq!(
        refused(state.admit(&s(&c), &no_links(), &[]), "before"),
        REFUSED
    );
    ok(state.admit_relative(&id, "../notes/c.md"), "relative");
    let (_id, g) = ok(state.admit(&s(&c), &no_links(), &[]), "by path");
    assert_granted(&g, &c, &root);
}

fn is_id(id: &str) -> bool {
    id.len() == 32 && id.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f'))
}

#[test]
fn ids_are_opaque_and_closed() {
    let (_tmp, base) = base();
    let (root, a) = root_with_file(&base);
    let state = ViewerState::default();
    let known = [root.clone()];
    let (one, _g) = ok(state.admit(&s(&a), &no_links(), &known), "first");
    let (two, _g) = ok(state.admit(&s(&a), &no_links(), &known), "second");
    assert!(is_id(&one) && is_id(&two), "{one} {two}");
    assert_ne!(one, two);
    state.close(&one);
    assert!(state.granted_in(&one).is_err());
    assert_granted(&ok(state.granted_in(&two), "kept"), &a, &root);
    state.close("0123456789abcdef0123456789abcdef");

    let (picked, _g) = ok(state.admit_picked(&a), "pick");
    state.close(&picked);
    ok(
        state.admit(&s(&a), &no_links(), &[]),
        "grant outlives its id",
    );
}

#[test]
fn reads_check_the_root_again() {
    let (_tmp, base) = base();
    let (root, a) = root_with_file(&base);
    let state = ViewerState::default();
    let known = [root.clone()];
    let (id, _g) = ok(state.admit(&s(&a), &no_links(), &known), "admit");
    fs::remove_file(&a).unwrap();
    assert_eq!(refused(state.granted_in(&id), "deleted"), GONE);
    #[cfg(unix)]
    {
        file(&a, "alpha again");
        let (id, _g) = ok(state.admit(&s(&a), &no_links(), &known), "admit again");
        let outside = file(&base.join("outside.txt"), "out");
        fs::remove_file(&a).unwrap();
        std::os::unix::fs::symlink(&outside, &a).unwrap();
        assert_eq!(refused(state.granted_in(&id), "swapped"), GONE);
    }
}

#[test]
fn atomic_saves_keep_the_id() {
    let (_tmp, base) = base();
    let (root, a) = root_with_file(&base);
    let state = ViewerState::default();
    let (id, _g) = ok(
        state.admit(&s(&a), &no_links(), std::slice::from_ref(&root)),
        "admit",
    );
    let fresh = file(&root.join(".a.txt.tmp"), "alpha, saved again");
    fs::rename(&fresh, &a).unwrap();
    assert_granted(&ok(state.granted_in(&id), "after save"), &a, &root);
}

#[test]
fn grants_are_bounded() {
    assert_eq!(MAX_GRANTS, 4096);
    assert_eq!(MAX_OPEN_IDS, 256);
    let (_tmp, base) = base();
    let dir = base.join("many");
    fs::create_dir_all(&dir).unwrap();
    let state = ViewerState::default();
    let names: Vec<PathBuf> = (0..=MAX_GRANTS)
        .map(|i| file(&dir.join(format!("f{i}.txt")), "x"))
        .collect();
    for path in &names {
        ok(state.admit_picked(path), "pick");
    }
    let first = refused(state.admit(&s(&names[0]), &no_links(), &[]), "first");
    assert_eq!(first, REFUSED);
    ok(
        state.admit(&s(&names[MAX_GRANTS]), &no_links(), &[]),
        "last",
    );

    let (root, a) = root_with_file(&base);
    let known = [root.clone()];
    let state = ViewerState::default();
    let (used, _g) = ok(state.admit(&s(&a), &no_links(), &known), "used");
    let (idle, _g) = ok(state.admit(&s(&a), &no_links(), &known), "idle");
    for _ in 2..MAX_OPEN_IDS {
        ok(state.admit(&s(&a), &no_links(), &known), "fill");
    }
    ok(state.granted_in(&used), "use before the limit");
    let (last, _g) = ok(state.admit(&s(&a), &no_links(), &known), "257th");
    assert!(
        state.granted_in(&idle).is_err(),
        "least recently used id kept"
    );
    ok(state.granted_in(&used), "used id dropped");
    ok(state.granted_in(&last), "newest id dropped");
}

#[test]
fn paths_have_no_verbatim_prefix() {
    #[cfg(windows)]
    {
        assert_eq!(display_path(Path::new(r"\\?\C:\r\a.txt")), r"C:\r\a.txt");
        assert_eq!(
            display_path(Path::new(r"\\?\UNC\h\s\a.txt")),
            r"\\h\s\a.txt"
        );
    }
    let (_tmp, base) = base();
    let (root, a) = root_with_file(&base);
    let state = ViewerState::default();
    let (id, g) = ok(
        state.admit(&s(&a), &no_links(), std::slice::from_ref(&root)),
        "admit",
    );
    let facts = ok(file_facts(id.clone(), &g, &[root]), "facts");
    assert_eq!(facts.id, id);
    assert!(!facts.path.starts_with(r"\\?\"), "{}", facts.path);
    assert_eq!(facts.path, display_path(&a));
    assert_eq!(facts.name, "a.txt");
}

#[test]
fn relative_is_from_the_root() {
    let tmp = tempfile::tempdir().unwrap();
    let base = fs::canonicalize(tmp.path()).unwrap();
    let root = base.join("root");
    let beta = file(
        &root.join("src").join("beta.ts"),
        "export const fake = 1;\n",
    );
    let state = ViewerState::default();
    let (id, g) = ok(
        state.admit(&s(&beta), &no_links(), std::slice::from_ref(&root)),
        "canonical",
    );
    let facts = ok(file_facts(id, &g, std::slice::from_ref(&root)), "facts");
    assert_eq!(facts.relative.as_deref(), Some("src/beta.ts"));

    let given = tmp.path().join("root");
    #[cfg(unix)]
    let linked = {
        let alias = base.join("alias");
        std::os::unix::fs::symlink(&root, &alias).unwrap();
        Some(alias)
    };
    #[cfg(not(unix))]
    let linked: Option<PathBuf> = None;
    for alias in std::iter::once(given).chain(linked) {
        let through = alias.join("src").join("beta.ts");
        let known = [alias.clone()];
        let (id, g) = ok(
            state.admit(&s(&through), &no_links(), &known),
            "through a link",
        );
        assert_granted(&g, &beta, &root);
        let facts = ok(file_facts(id, &g, &known), "facts");
        assert_eq!(facts.relative.as_deref(), Some("src/beta.ts"), "{alias:?}");
        assert_eq!(facts.path, display_path(&beta));
    }
}

#[test]
fn repo_needs_a_known_root() {
    let (_tmp, base) = base();
    let root = base.join("work");
    fs::create_dir_all(root.join(".git")).unwrap();
    let a = file(&root.join("src").join("a.ts"), "export {};\n");
    let elsewhere = base.join("elsewhere");
    fs::create_dir_all(&elsewhere).unwrap();

    let state = ViewerState::default();
    let (id, g) = ok(state.admit_picked(&a), "pick");
    let facts = ok(file_facts(id, &g, &[elsewhere]), "picked facts");
    assert!(facts.repo.is_none());

    let state = ViewerState::default();
    let known = [root.clone()];
    let (id, g) = ok(state.admit(&s(&a), &no_links(), &known), "known");
    let facts = ok(file_facts(id, &g, &known), "known facts");
    let repo = facts.repo.expect("a repo inside a known folder");
    assert_eq!(repo.cwd, display_path(&root));
    assert_eq!(repo.path, "src/a.ts");
    assert_eq!(facts.relative.as_deref(), Some("src/a.ts"));
}
