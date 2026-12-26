use std::fs;

use peroun_lib::{PathRefusal, ResolvedPaths};

#[test]
fn check_with_root_answers_the_root() {
    let tmp = tempfile::tempdir().unwrap();
    let root = fs::canonicalize(tmp.path()).unwrap().join("fake-repo");
    fs::create_dir_all(root.join("src")).unwrap();
    fs::write(root.join("src/alpha.ts"), "fake").unwrap();
    fs::write(root.join("beta.md"), "fake").unwrap();

    let links = ResolvedPaths::new(8);
    let alpha = root.join("src/alpha.ts");
    links.remember(alpha.to_str().unwrap().to_string(), root.clone());
    let shown = alpha.to_str().unwrap();

    let canonical = fs::canonicalize(&alpha).unwrap();
    assert_eq!(
        links.check_with_root(shown),
        Ok((canonical.clone(), root.clone()))
    );
    assert_eq!(links.check(shown), Ok(canonical));

    let unknown = root.join("beta.md");
    let unknown = unknown.to_str().unwrap();
    assert_eq!(
        links.check_with_root(unknown),
        Err(PathRefusal::NotResolved)
    );
    assert_eq!(links.check(unknown), Err(PathRefusal::NotResolved));
}
