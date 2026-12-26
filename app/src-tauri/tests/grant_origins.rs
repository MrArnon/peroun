use std::fs;
use std::path::{Path, PathBuf};

use peroun_lib::ResolvedPaths;
use peroun_lib::viewer::access::{Origin, ViewerState};

const REFUSED: &str = "Peroun cannot open this file here";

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

#[test]
fn grant_origins_are_recorded() {
    let (_tmp, base) = base();
    let root = base.join("known");
    let a = file(&root.join("a.md"), "# Fake a");
    file(&root.join("notes").join("b.md"), "# Fake b");
    let picked = file(&base.join("picked").join("c.txt"), "fake c");
    let linked = file(&base.join("linked").join("d.txt"), "fake d");
    let state = ViewerState::default();

    let (known_id, _g) = ok(
        state.admit(&s(&a), &no_links(), std::slice::from_ref(&root)),
        "known",
    );
    assert_eq!(state.origin(&known_id), Some(Origin::Known));

    let (picked_id, _g) = ok(state.admit_picked(&picked), "picked");
    assert_eq!(state.origin(&picked_id), Some(Origin::Picked));

    let (relative_id, _g) = ok(state.admit_relative(&known_id, "notes/b.md"), "relative");
    assert_eq!(state.origin(&relative_id), Some(Origin::Relative));

    let links = no_links();
    links.remember(s(&linked), base.join("linked"));
    let (link_id, _g) = ok(state.admit(&s(&linked), &links, &[]), "link");
    assert_eq!(state.origin(&link_id), Some(Origin::Link));

    let (again, _g) = ok(state.admit(&s(&picked), &no_links(), &[]), "picked by path");
    assert_eq!(state.origin(&again), Some(Origin::Picked));

    assert_eq!(state.origin("0123456789abcdef0123456789abcdef"), None);
    state.close(&known_id);
    assert_eq!(state.origin(&known_id), None);
}

#[test]
fn server_grants_are_read_only_reads() {
    let (_tmp, base) = base();
    let root = base.join("known");
    file(&root.join("a.py"), "fake = 1\n");
    let far = base.join("site").join("pkg");
    let target = file(&far.join("target.py"), "def fake(): pass\n");
    let sibling = file(&far.join("sibling.py"), "fake_sibling = 2\n");
    let state = ViewerState::default();
    let known = [root.clone()];

    assert_eq!(
        refused(state.admit(&s(&target), &no_links(), &known), "before"),
        REFUSED
    );
    assert!(state.grant_read(&target));
    let (server_id, g) = ok(state.admit(&s(&target), &no_links(), &known), "server");
    assert_eq!(g.path, target);
    assert_eq!(g.root, target, "a server grant's root is the file itself");
    assert_eq!(state.origin(&server_id), Some(Origin::Server));

    assert!(!state.grant_read(&far), "a folder");
    assert!(!state.grant_read(&far.join("missing.py")), "a missing path");
    assert_eq!(
        refused(state.admit(&s(&sibling), &no_links(), &known), "sibling"),
        REFUSED
    );
    assert_eq!(
        refused(state.admit_relative(&server_id, "sibling.py"), "relative"),
        REFUSED
    );
    assert_eq!(
        refused(
            state.admit_relative(&server_id, "../pkg/sibling.py"),
            "relative up"
        ),
        REFUSED
    );

    let picked = file(&base.join("picked").join("p.py"), "fake_picked = 3\n");
    ok(state.admit_picked(&picked), "pick");
    let _ = state.grant_read(&picked);
    let (picked_id, _g) = ok(state.admit(&s(&picked), &no_links(), &[]), "picked");
    assert_eq!(state.origin(&picked_id), Some(Origin::Picked));

    let early = file(&base.join("early").join("e.txt"), "fake early");
    let state = ViewerState::default();
    ok(state.admit_picked(&early), "pick before");

    let dir = base.join("many");
    let names: Vec<PathBuf> = (0..600)
        .map(|i| file(&dir.join(format!("s{i}.txt")), "x"))
        .collect();
    for path in &names {
        assert!(state.grant_read(path), "{}", path.display());
    }
    for path in &names[..88] {
        assert_eq!(
            refused(state.admit(&s(path), &no_links(), &[]), "oldest"),
            REFUSED,
            "{}",
            path.display()
        );
    }
    for path in [&names[88], &names[300], &names[599]] {
        let (id, _g) = ok(state.admit(&s(path), &no_links(), &[]), "newest");
        assert_eq!(state.origin(&id), Some(Origin::Server));
    }
    let (id, _g) = ok(state.admit(&s(&early), &no_links(), &[]), "picked kept");
    assert_eq!(state.origin(&id), Some(Origin::Picked));
}
